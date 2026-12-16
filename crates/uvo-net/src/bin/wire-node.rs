//! One UVO network member as its own operating-system process.
//!
//! The process binds its own loopback listener, prints the address it got on
//! the first line of stdout (`LISTEN <addr>`), then reads the full member
//! address list from stdin — one address per line, closing stdin when done —
//! and runs the wire driver for its index. On success it prints exactly one
//! line:
//!
//! ```text
//! REPORT <state commitment> <tip digest> <committed digest>,<committed digest>,...
//! ```
//!
//! and exits 0. Every failure is a line on stderr and exit 1. Nothing about
//! this process is a deployment: it is the same driver the in-process tests
//! run, with the threads replaced by processes.

use std::io::{BufRead, Write};

use uvo_net::{run_member, WirePlan};
use uvo_transport::Listener;

/// The exit code for a refused run.
const FAILED: i32 = 1;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|value| value == name)
        .and_then(|at| args.get(at + 1))
        .cloned()
}

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let index: usize = match arg(&args, "--index").and_then(|value| value.parse().ok()) {
        Some(index) => index,
        None => return refuse("--index is required and must be a number"),
    };
    let nodes: usize = match arg(&args, "--nodes").and_then(|value| value.parse().ok()) {
        Some(nodes) => nodes,
        None => return refuse("--nodes is required and must be a number"),
    };
    let seed: u64 = arg(&args, "--seed")
        .and_then(|value| value.parse().ok())
        .unwrap_or(7);
    let transfers: usize = arg(&args, "--transfers")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let deadline_ms: u64 = arg(&args, "--deadline")
        .and_then(|value| value.parse().ok())
        .unwrap_or(4_000);
    let silent = args.iter().any(|value| value == "--silent");

    // Bind before saying a word: the operating system picks the port and the
    // parent learns it from the LISTEN line.
    let listener = match Listener::bind("127.0.0.1:0") {
        Ok(listener) => listener,
        Err(error) => return refuse(&format!("bind failed: {error}")),
    };
    let addr = match listener.local_addr() {
        Ok(addr) => addr,
        Err(error) => return refuse(&format!("local address failed: {error}")),
    };
    println!("LISTEN {addr}");
    if std::io::stdout().flush().is_err() {
        return refuse("stdout closed");
    }

    let mut addrs: Vec<String> = Vec::new();
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        match line {
            Ok(line) => addrs.push(line.trim().to_owned()),
            Err(error) => return refuse(&format!("stdin failed: {error}")),
        }
    }
    if addrs.len() != nodes {
        return refuse("the member list is incomplete");
    }

    let mut plan = WirePlan::honest(seed, nodes, transfers, deadline_ms);
    if silent {
        plan.silent = vec![index];
    }
    match run_member(&plan, index, &addrs, listener) {
        Ok(outcome) => {
            let committed: Vec<String> = outcome
                .committed
                .iter()
                .map(|digest| digest.to_hex())
                .collect();
            println!(
                "REPORT {} {} {}",
                outcome.state.to_hex(),
                outcome.tip.to_hex(),
                committed.join(",")
            );
            std::process::ExitCode::SUCCESS
        }
        Err(error) => refuse(&format!("the run failed: {error}")),
    }
}

/// Print one failure line and hand back the failure code.
fn refuse(reason: &str) -> std::process::ExitCode {
    eprintln!("ERROR {reason}");
    std::process::ExitCode::from(FAILED as u8)
}
