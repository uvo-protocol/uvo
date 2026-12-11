//! The UVO reference CLI.
//!
//! Two things matter here:
//!
//! * `uvo genesis` runs the end-to-end experiment with **real HIDE identities**
//!   and real hybrid signatures — issue, transfer, a revoked device refused, a
//!   bounded mandate, a double-spend refused, recovery, and the conservation
//!   proof `660 + 300 + 40 = 1000`.
//! * `uvo conformance run [--file <path>]` runs the frozen vectors and prints a
//!   JSON verdict: one file with `--file <file>`, every vector under a directory
//!   with `--file <dir>`, or the whole `conformance/` corpus with no argument. It
//!   is also the adapter the differential harness drives, so an independent
//!   implementation can be checked against the same frozen bytes.

#![forbid(unsafe_code)]

mod conformance;
mod genesis;
mod simulate;

use clap::{Args, Parser, Subcommand};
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
    /// Run the deterministic economic simulator (UVO-0018).
    Simulate(simulate::SimulateArgs),
    /// Run the loopback-only multi-writer ordering prototype (UVO-0008).
    ///
    /// NOT a network: an in-process, deterministic simulator of a quorum round
    /// with a view change and equivocation detection. Nothing is deployed.
    Net(NetArgs),
}

/// Arguments of the `net` subcommand.
#[derive(Args)]
struct NetArgs {
    /// Run the deterministic in-process simulation (the only mode today).
    #[arg(long)]
    simulate: bool,
    /// The number of validator nodes.
    #[arg(long, default_value_t = 4)]
    nodes: usize,
    /// The PRNG seed.
    #[arg(long, default_value_t = 7)]
    seed: u64,
}

#[derive(Subcommand)]
enum ConformanceCommand {
    /// Run vector files and print a JSON verdict.
    Run {
        /// A vector file, or a directory of them. Defaults to the whole frozen
        /// corpus, `conformance/`, so `uvo conformance run` works from the root.
        #[arg(long)]
        file: Option<String>,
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
            ConformanceCommand::Run { file } => {
                let outcome = match &file {
                    Some(path) => conformance::run_path(path),
                    None => conformance::run_default(),
                };
                match outcome {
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
                }
            }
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
        Command::Simulate(args) => match simulate::run_simulate(&args) {
            Ok(report) => {
                print!("{report}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("simulate failed: {error}");
                ExitCode::FAILURE
            }
        },
        Command::Net(args) => {
            if !args.simulate {
                eprintln!("net: only --simulate is available in this prototype");
                ExitCode::FAILURE
            } else {
                match uvo_net::Sim::demo(args.seed, args.nodes) {
                    Ok(report) => {
                        println!("net-prototype: nodes={} seed={}", args.nodes, args.seed);
                        println!("committed = {}", report.commitment.to_hex());
                        println!("trace_digest = {}", report.trace_digest.to_hex());
                        ExitCode::SUCCESS
                    }
                    Err(error) => {
                        eprintln!("net failed: {error}");
                        ExitCode::FAILURE
                    }
                }
            }
        }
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
