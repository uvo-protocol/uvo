//! The UVO reference CLI.
//!
//! Two things matter here:
//!
//! * `uvo genesis` runs the end-to-end experiment with **real HIDE identities**
//!   and real hybrid signatures — issue, transfer, a revoked device refused, a
//!   bounded mandate, a double-spend refused, recovery, and the conservation
//!   proof `660 + 300 + 40 = 1000`.
//! * `uvo conformance run --file <path>` is the adapter the differential
//!   harness drives. It reads a vector file and prints a JSON verdict, so an
//!   independent implementation can be checked against the same frozen bytes.

#![forbid(unsafe_code)]

mod conformance;
mod genesis;

use clap::{Parser, Subcommand};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "uvo", version, about = "UVO — Universal Value Object reference CLI")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the Genesis experiment end to end and print the conservation proof.
    Genesis,
    /// Conformance runners used by the differential harness.
    Conformance {
        #[command(subcommand)]
        what: ConformanceCommand,
    },
    /// State helpers.
    State {
        #[command(subcommand)]
        what: StateCommand,
    },
}

#[derive(Subcommand)]
enum ConformanceCommand {
    /// Run one vector file and print a JSON verdict.
    Run {
        /// Path to the vector file (encoding, rejections or scenario).
        #[arg(long)]
        file: String,
    },
    /// Run every vector file in a directory tree.
    Verify {
        /// Directory to scan.
        #[arg(long)]
        dir: String,
    },
}

#[derive(Subcommand)]
enum StateCommand {
    /// Print the commitment of a state snapshot file.
    Commitment {
        /// Path to a canonical state snapshot.
        #[arg(long)]
        file: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Genesis => match genesis::run_genesis() {
            Ok(report) => {
                print!("{report}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("genesis failed: {error}");
                ExitCode::FAILURE
            }
        },
        Command::Conformance { what } => match what {
            ConformanceCommand::Run { file } => match conformance::run_file(&file) {
                Ok(report) => {
                    println!("{report}");
                    if report.contains("\"passed\":false") {
                        ExitCode::FAILURE
                    } else {
                        ExitCode::SUCCESS
                    }
                }
                Err(error) => {
                    eprintln!("conformance run failed: {error}");
                    ExitCode::FAILURE
                }
            },
            ConformanceCommand::Verify { dir } => match conformance::verify_dir(&dir) {
                Ok(report) => {
                    println!("{report}");
                    if report.contains("\"passed\":false") {
                        ExitCode::FAILURE
                    } else {
                        ExitCode::SUCCESS
                    }
                }
                Err(error) => {
                    eprintln!("conformance verify failed: {error}");
                    ExitCode::FAILURE
                }
            },
        },
        Command::State { what } => match what {
            StateCommand::Commitment { file } => {
                match std::fs::read(&file).map_err(|error| error.to_string()).and_then(|bytes| {
                    uvo_state::State::from_bytes(&bytes).map_err(|error| error.to_string())
                }) {
                    Ok(state) => {
                        println!("{}", state.commitment().to_hex());
                        ExitCode::SUCCESS
                    }
                    Err(error) => {
                        eprintln!("cannot read state: {error}");
                        ExitCode::FAILURE
                    }
                }
            }
        },
    }
}
