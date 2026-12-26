//! The wire driver, end to end: real sockets, real threads, real signatures.
//!
//! Every test here runs [`uvo_net::run_plan`], which binds a loopback listener
//! per node, dials real TCP connections, authenticates every link with the NR-5
//! challenge–response and then runs the HotStuff driver over them. What is
//! pinned: four nodes reach one state and one commit log; a silent leader costs
//! a view and nothing else; and without a quorum the run refuses instead of
//! committing — the partition property, over a socket rather than in a model.

use uvo_net::{run_plan, WireError, WirePlan};

/// A clean run does not wait out its per-view deadline.
///
/// The carrier winds its reader threads down by closing each socket: a flag on
/// its own could not interrupt a reader blocked in a read, so the teardown
/// would sit there until the socket deadline expired (measured before the fix:
/// the whole run cost one deadline of wall time, 4.35 s at a 4 s deadline).
/// With a 30 s deadline a regression here is unmistakable.
#[test]
fn a_clean_run_does_not_wait_out_its_deadline() {
    let plan = WirePlan::honest(7, 4, 2, 30_000);
    let started = std::time::Instant::now();
    let report = run_plan(&plan).expect("the honest plan runs");
    let elapsed = started.elapsed();
    assert_eq!(report.committed_logs()[0].len(), 2);
    assert!(
        elapsed < std::time::Duration::from_secs(15),
        "a clean run with a 30 s deadline took {elapsed:?}: the teardown is waiting a deadline out"
    );
}

/// Four members, three rounds (one issue, two transfers), no silent member:
/// every node ends at the same state commitment, the same tip and the same
/// committed log, and the report's digest is frozen.
#[test]
fn four_nodes_reach_one_state_and_one_commit_log_over_sockets() {
    let plan = WirePlan::honest(7, 4, 2, 4_000);
    let report = run_plan(&plan).expect("the honest plan runs");

    let commitments = report.commitments();
    assert_eq!(commitments.len(), 4);
    assert!(
        commitments.windows(2).all(|pair| pair[0] == pair[1]),
        "every node reached the same state: {commitments:?}"
    );

    let tips: Vec<_> = report.tips.iter().map(|(_, tip)| *tip).collect();
    assert!(
        tips.windows(2).all(|pair| pair[0] == pair[1]),
        "every node agreed on the tip: {tips:?}"
    );

    let logs = report.committed_logs();
    assert!(
        logs.windows(2).all(|pair| pair[0] == pair[1]),
        "every node agreed on the commit log: {logs:?}"
    );
    // Three blocks were certified; the 3-chain rule commits the genesis and the
    // first block, leaving the last two heights uncertified-by-chain (exactly
    // the lag the model documents).
    assert_eq!(logs[0].len(), 2, "two blocks committed: {logs:?}");

    // Frozen after three consecutive runs produced this exact digest: the
    // outcome is a function of the plan, not of the machine's clock.
    assert_eq!(
        report.digest().to_hex(),
        "ef7706e13a932db740df241d6e186b8af999c69c4204493d9e841c0ff4d21ac7"
    );
}

/// The round-0 leader is silent: it authenticates and closes. The other three
/// change view, still reach one state, and the silent member is left behind
/// with nothing committed.
///
/// The deadline is generous on purpose, exactly as in the CLI's `net --tcp`
/// test: it is a liveness bound only (NR-19) and cannot change what is agreed.
/// A deadline miss costs a VIEW, never the verdict: the driver rotates leaders
/// for up to four full rotations (4n views) before it refuses a round, so a
/// saturated machine merely buys extra views. One rotation was not enough -- on
/// the 2026-12-18 CI run, beside ~40 other test binaries, three views expired
/// while the same plan passes in ~3 s idle, and the n-view cap turned that
/// load into "a round ran out of views"; the cap was widened to four rotations
/// in the change that records this. The silent leader still costs one full
/// deadline of wall time, which is why this is a bound and not a schedule.
#[test]
fn a_silent_leader_costs_a_view_and_the_honest_members_still_agree() {
    let mut plan = WirePlan::honest(11, 4, 2, 10_000);
    plan.silent = vec![0];
    let report = run_plan(&plan).expect("the plan survives one silent member");

    let live: Vec<_> = report.commitments()[1..].to_vec();
    assert!(
        live.windows(2).all(|pair| pair[0] == pair[1]),
        "the three non-silent members agreed: {live:?}"
    );
    assert_ne!(
        report.commitments()[0],
        report.commitments()[1],
        "the silent member never applied a block"
    );
    assert!(
        report.committed[0].1.is_empty(),
        "the silent member committed nothing"
    );
    let others = report.committed_logs();
    assert_eq!(
        others[1].len(),
        2,
        "the honest members committed: {others:?}"
    );
    assert_eq!(others[1], others[2]);
    assert_eq!(others[2], others[3]);
}

/// Two of four members are silent: the certificate can never reach the quorum,
/// so the run refuses rather than committing anything.
#[test]
fn without_a_quorum_the_run_refuses_instead_of_committing() {
    let mut plan = WirePlan::honest(13, 4, 0, 300);
    plan.silent = vec![1, 2];
    let error = run_plan(&plan).expect_err("no quorum, no certificate");
    match error {
        WireError::Protocol(reason) => {
            assert!(
                reason.contains("views"),
                "the refusal names the exhausted views: {reason}"
            );
        }
        other => panic!("expected a protocol refusal, got {other:?}"),
    }
}

/// A plan below four members is refused before any socket is used, with the
/// crate's own typed error.
#[test]
fn a_plan_below_four_members_is_refused() {
    let plan = WirePlan::honest(1, 3, 0, 200);
    let error = run_plan(&plan).expect_err("three members are not a BFT set");
    assert!(
        matches!(
            error,
            WireError::Net(uvo_net::NetError::TooFewNodes { nodes: 3 })
        ),
        "expected TooFewNodes, got {error:?}"
    );
}
