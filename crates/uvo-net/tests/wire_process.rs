//! The wire driver across PROCESS boundaries: four `wire-node` processes.
//!
//! The in-process tests run the driver on threads. This one runs each member as
//! its own operating-system process: every child binds its own listener, prints
//! its address, receives the member list on stdin and reports its final state on
//! stdout. What is pinned: all four processes — separate address spaces, real
//! sockets between them — agree on the state, the tip and the commit log, and
//! the outcome equals the in-process run of the same plan.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_wire-node");

struct Member {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: ChildStdout,
    addr: String,
}

/// Start one member process and read its LISTEN line.
fn start(index: usize, nodes: usize, seed: u64, transfers: usize) -> Member {
    let mut child = Command::new(BIN)
        .args([
            "--index",
            &index.to_string(),
            "--nodes",
            &nodes.to_string(),
            "--seed",
            &seed.to_string(),
            "--transfers",
            &transfers.to_string(),
            "--deadline",
            "4000",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the member process starts");
    let stdin = child.stdin.take().expect("a stdin pipe");
    let stdout = child.stdout.take().expect("a stdout pipe");
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).expect("the LISTEN line");
    let addr = line
        .trim()
        .strip_prefix("LISTEN ")
        .unwrap_or_else(|| panic!("expected a LISTEN line, got {line:?}"))
        .to_owned();
    Member {
        child,
        stdin: Some(stdin),
        stdout: reader.into_inner(),
        addr,
    }
}

/// Four processes, one plan: one state, one tip, one commit log.
#[test]
fn four_processes_agree_on_state_tip_and_commit_log() {
    let nodes = 4usize;
    let seed = 21u64;
    let transfers = 2usize;

    let mut members: Vec<Member> = (0..nodes)
        .map(|i| start(i, nodes, seed, transfers))
        .collect();
    let addrs: Vec<String> = members.iter().map(|member| member.addr.clone()).collect();
    for member in &mut members {
        let mut stdin = member.stdin.take().expect("a stdin pipe");
        for addr in &addrs {
            writeln!(stdin, "{addr}").expect("a member list line");
        }
        // Dropping the pipe is the end of the list: the child runs from here.
        stdin.flush().expect("flush");
    }

    let mut reports: Vec<(String, String, String)> = Vec::new();
    for mut member in members {
        let mut reader = BufReader::new(member.stdout);
        let mut line = String::new();
        reader.read_line(&mut line).expect("a REPORT line");
        let status = member.child.wait().expect("the member exits");
        assert!(
            status.success(),
            "member at {} exited with {status:?} after {line:?}",
            member.addr
        );
        let fields: Vec<&str> = line.trim().split(' ').collect();
        assert_eq!(fields.len(), 4, "a REPORT line has four fields: {line:?}");
        assert_eq!(fields[0], "REPORT");
        reports.push((
            fields[1].to_owned(),
            fields[2].to_owned(),
            fields[3].to_owned(),
        ));
    }

    let (state, tip, committed) = reports[0].clone();
    assert!(!state.is_empty() && !tip.is_empty());
    assert_eq!(committed.split(',').count(), 2, "two blocks committed");
    for report in &reports[1..] {
        assert_eq!(report.0, state, "every process reached the same state");
        assert_eq!(report.1, tip, "every process agreed on the tip");
        assert_eq!(
            report.2, committed,
            "every process agreed on the commit log"
        );
    }

    // The same plan in one process (the in-process driver) must land on the
    // same state: threads and processes are two carriers of one protocol.
    let plan = uvo_net::WirePlan::honest(seed, nodes, transfers, 4_000);
    let in_process = uvo_net::run_plan(&plan).expect("the in-process plan runs");
    assert_eq!(in_process.commitments()[0].to_hex(), state);
    let tips: Vec<String> = in_process
        .tips
        .iter()
        .map(|(_, tip)| tip.to_hex())
        .collect();
    assert_eq!(tips[0], tip);
}
