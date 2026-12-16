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
//!
//! A cross-cutting rule: the CLI runs in **safe mode by default**. The
//! commands that write on-disk state (`genesis --audit-log`) or run the
//! network prototype (`net`) refuse without the global `--unsafe-admin` flag,
//! naming it and what it unlocks; read-only commands (`genesis` without a
//! log, `conformance`, `state`, `simulate`, `escrow`, `audit verify`) are
//! unaffected.

#![forbid(unsafe_code)]

mod audit;
mod conformance;
mod escrow;
mod genesis;
mod simulate;

use clap::{Args, Parser, Subcommand};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "uvo",
    version,
    about = "UVO — Universal Value Object reference CLI"
)]
struct Cli {
    /// Lift the safe-mode gate: administrative actions that write on-disk
    /// state or run the network prototype refuse without this flag.
    #[arg(long, global = true)]
    unsafe_admin: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the Genesis experiment end to end and print the conservation proof.
    Genesis(genesis::GenesisArgs),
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
    /// Verify an append-only audit log written by the CLI.
    Audit(audit::AuditArgs),
    /// Run the deterministic economic simulator (UVO-0018).
    Simulate(simulate::SimulateArgs),
    /// Demonstrate the escrow protocol (UVO-0012) end to end and print its
    /// deterministic digest.
    Escrow(escrow::EscrowArgs),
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

/// The one flag that lifts the safe-mode gate.
const UNSAFE_ADMIN_FLAG: &str = "--unsafe-admin";

/// The refusal a gated (administrative) action gets in safe mode: it names
/// the action and the exact flag that unlocks it.
fn safe_mode_refusal(action: &str) -> String {
    format!("safe mode: {action} is gated; rerun with {UNSAFE_ADMIN_FLAG} to unlock it")
}

fn main() -> ExitCode {
    let Cli {
        unsafe_admin,
        command,
    } = Cli::parse();
    match command {
        Command::Genesis(args) => {
            if let Some(path) = args.audit_log.as_deref() {
                if !unsafe_admin {
                    eprintln!(
                        "{}",
                        safe_mode_refusal(&format!("writing an audit log ({path}) to disk"))
                    );
                    return ExitCode::FAILURE;
                }
            }
            match genesis::run_genesis(args.audit_log.as_deref()) {
                Ok(report) => {
                    print!("{report}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("genesis failed: {error}");
                    ExitCode::FAILURE
                }
            }
        }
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
        Command::Audit(args) => match audit::run_audit(&args) {
            Ok(verdict) => {
                print!("{}", verdict.report);
                if verdict.passed {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(error) => {
                eprintln!("audit failed: {error}");
                ExitCode::FAILURE
            }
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
        Command::Escrow(args) => match escrow::run_escrow(&args) {
            Ok(report) => {
                print!("{report}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("escrow failed: {error}");
                ExitCode::FAILURE
            }
        },
        Command::Net(args) => {
            if !unsafe_admin {
                eprintln!(
                    "{}",
                    safe_mode_refusal("running the network prototype (`net`)")
                );
                ExitCode::FAILURE
            } else if !args.simulate {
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
                match std::fs::read(&file)
                    .map_err(|error| error.to_string())
                    .and_then(|bytes| {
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
