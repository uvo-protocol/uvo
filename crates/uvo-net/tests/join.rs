//! Joining a world over real sockets: one-hop discovery, then synchronisation.
//!
//! Every member identity here is **explicit key material** (`Member::from_seed`
//! over four unrelated seeds), never one shared plan seed, so the recovering
//! peer provably cannot derive the other identities: whatever it learns about
//! them must have come over the wire. The round's own supply of identities is
//! what `run_member_with` takes, and the plan seed is left to pacing and the
//! batch recipe.
//!
//! What is pinned: a peer that starts with only its own key, one bootstrap
//! address and the bootstrap's pinned identity learns the whole world from a
//! signature-verified directory, replays the fetched round log, recomputes the
//! same state commitment the live members agreed on, and is refused when the
//! bootstrap's identity, its membership or the declared head do not check out.

use std::sync::Mutex;
use std::thread;

use uvo_net::{
    join, plan_rounds, run_member_with, serve_join_in_thread, world_of, JoinError, Member, WirePlan,
};

/// Four members with unrelated, explicit identities.
fn members() -> Vec<Member> {
    (1..=4u8)
        .map(|index| Member::from_seed([index.wrapping_mul(37); 32]))
        .collect()
}

/// Run the four-member protocol to completion over test-bound listeners and
/// return the report plus the addresses and the rounds the run applied.
///
/// The plans' deadlines are generous (ten seconds) on purpose: the deadline is
/// a **liveness bound only** — no assertion here depends on it — and a
/// saturated machine (the mutation gate runs these suites beside other cargo
/// jobs) must not be able to turn pacing into a failed member run. It costs no
/// wall time since a clean run does not wait its deadline out.
///
/// A run that FAILS does wait: a protocol that can no longer certify a round
/// gives up only after the view cap, sixteen views of ten seconds for four
/// members, so about 160 s. Every test here builds its own world, and with two
/// test threads five such waits passed the mutation gate's 300 s bound, so a
/// mutant that silences the wire (`replace broadcast with ()`, `replace send_to
/// with ()`) was recorded as a timeout instead of being caught (measured
/// 2026-12-31 with `RUST_TEST_THREADS=2`: both at 300 s; CI run 52865322954 on
/// its two-core runners: six timeouts in `wire.rs`). So the worlds run one at a
/// time, and the first failure is kept: every later test fails at once on it
/// instead of waiting the same deadlines out again. Clean runs lose nothing
/// measurable to the queue (a clean world takes well under a second).
fn run_world(plan: &WirePlan, members: &[Member]) -> (Vec<uvo_net::MemberOutcome>, Vec<String>) {
    static FIRST_FAILURE: Mutex<Option<String>> = Mutex::new(None);
    let mut first_failure = FIRST_FAILURE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(reason) = first_failure.as_ref() {
        panic!("an earlier world in this test binary already failed ({reason}); not waiting the deadlines out again");
    }
    let mut listeners = Vec::new();
    let mut addrs = Vec::new();
    for _ in 0..plan.nodes {
        let listener = uvo_transport::Listener::bind("127.0.0.1:0").expect("bind");
        addrs.push(listener.local_addr().expect("addr"));
        listeners.push(listener);
    }
    let handles: Vec<_> = listeners
        .into_iter()
        .enumerate()
        .map(|(index, listener)| {
            let members = members.to_vec();
            let addrs = addrs.clone();
            let plan = plan.clone();
            thread::spawn(move || run_member_with(&plan, index, &members, &addrs, listener))
        })
        .collect();
    // The first member that did not run ends the test AT ONCE, without joining
    // the others: a member that died before it dialled leaves its peers blocked
    // in `accept`, which has no deadline, so waiting for them is waiting for
    // ever (measured on CI run 52883253777: `replace + with - in run_node`,
    // which makes member 0 panic in its connect loop, went from caught to a
    // 300 s timeout when an earlier revision of this function joined every
    // member before judging the run).
    let mut outcomes = Vec::new();
    for (index, handle) in handles.into_iter().enumerate() {
        let failure = match handle.join() {
            Ok(Ok(outcome)) => {
                outcomes.push(outcome);
                continue;
            }
            Ok(Err(error)) => format!("member {index} did not run: {error:?}"),
            Err(_) => format!("member {index}'s thread panicked"),
        };
        *first_failure = Some(failure.clone());
        drop(first_failure);
        panic!("a member runs: {failure}");
    }
    (outcomes, addrs)
}

/// The happy path: discover, then synchronise to the same state.
#[test]
fn a_peer_with_only_a_bootstrap_address_learns_the_world_and_rebuilds_the_state() {
    let plan = WirePlan::honest(7, 4, 2, 10_000);
    let members = members();
    let (outcomes, addrs) = run_world(&plan, &members);
    let live: Vec<uvo_types::Hash32> = outcomes.iter().map(|outcome| outcome.state).collect();
    assert!(
        live.windows(2).all(|pair| pair[0] == pair[1]),
        "the live members must agree before the join is meaningful: {live:?}"
    );

    // The bootstrap serves join on its own listener; the world it publishes
    // names every member's protocol address.
    let service_listener = uvo_transport::Listener::bind("127.0.0.1:0").expect("bind");
    let bootstrap_addr = service_listener.local_addr().expect("addr");
    let rounds = plan_rounds(&plan);
    let head = live[0];
    let server = serve_join_in_thread(
        service_listener,
        members.clone(),
        addrs.clone(),
        0,
        head,
        1 + plan.transfers as u64,
        rounds,
        1,
        5_000,
        vec![[11u8; 32]],
    );

    // The recovering peer: its own key material, the bootstrap's address and
    // its pinned identity. Nothing else.
    let me = &members[3];
    let joined = join(
        &plan,
        me,
        &bootstrap_addr,
        members[0].auth_id,
        [12u8; 32],
        5_000,
    )
    .expect("the join succeeds");

    assert_eq!(server.join().expect("the service thread"), Ok(1));

    // Discovery: the world is the members' world, in order, addresses included.
    let roots: Vec<uvo_transport::auth::NodeId> = joined.world.roots();
    let expected: Vec<uvo_transport::auth::NodeId> =
        members.iter().map(|member| member.auth_id).collect();
    assert_eq!(roots, expected, "every member was learned from the wire");
    for (member, addr) in joined.world.members.iter().zip(addrs.iter()) {
        assert_eq!(
            &member.addr, addr,
            "the address of each member came over the wire"
        );
    }

    // Synchronisation: the joiner's own replay recomputed the live head.
    assert_eq!(joined.declared_head, head);
    assert_eq!(
        joined.state, head,
        "the replayed log must recompute the head the members agreed on"
    );
    assert_eq!(joined.height, 1 + plan.transfers as u64);
}

/// A joiner that pins the wrong bootstrap identity is refused before it
/// exchanges anything with the world it just met.
#[test]
fn a_joiner_that_pinned_the_wrong_identity_is_refused() {
    let plan = WirePlan::honest(7, 4, 0, 10_000);
    let members = members();
    let (outcomes, addrs) = run_world(&plan, &members);

    let service_listener = uvo_transport::Listener::bind("127.0.0.1:0").expect("bind");
    let bootstrap_addr = service_listener.local_addr().expect("addr");
    let server = serve_join_in_thread(
        service_listener,
        members.clone(),
        addrs,
        0,
        outcomes[0].state,
        1,
        plan_rounds(&plan),
        1,
        3_000,
        vec![[21u8; 32]],
    );

    // Member 3 pins member 1's identity as the bootstrap: the handshake still
    // succeeds (both are members), and the pin is what refuses.
    let me = &members[3];
    let error = join(
        &plan,
        me,
        &bootstrap_addr,
        members[1].auth_id,
        [22u8; 32],
        3_000,
    )
    .expect_err("a wrong pin must be refused");
    assert!(
        matches!(error, JoinError::Refused(reason) if reason.contains("pinned bootstrap")),
        "the refusal must name the pin: {error:?}"
    );
    let _ = server.join();
}

/// A peer from outside the world is refused by the bootstrap before any
/// directory is served.
#[test]
fn a_peer_outside_the_world_is_refused_by_the_bootstrap() {
    let plan = WirePlan::honest(7, 4, 0, 10_000);
    let members = members();
    let (outcomes, addrs) = run_world(&plan, &members);

    let service_listener = uvo_transport::Listener::bind("127.0.0.1:0").expect("bind");
    let bootstrap_addr = service_listener.local_addr().expect("addr");
    let server = serve_join_in_thread(
        service_listener,
        members.clone(),
        addrs,
        0,
        outcomes[0].state,
        1,
        plan_rounds(&plan),
        1,
        3_000,
        vec![[31u8; 32]],
    );

    let stranger = Member::from_seed([0xEE; 32]);
    let error = join(
        &plan,
        &stranger,
        &bootstrap_addr,
        members[0].auth_id,
        [32u8; 32],
        3_000,
    )
    .expect_err("a stranger must be refused");
    assert!(
        matches!(error, JoinError::Link(_) | JoinError::Refusal(_)),
        "the stranger's exchange must fail at the wire: {error:?}"
    );
    let served = server.join().expect("the service thread");
    assert_eq!(
        served,
        Err(JoinError::Refused("the peer is not a member of this world")),
        "the bootstrap must refuse a non-member by name"
    );
}

/// A declared head that the log does not recompute is refused: the joiner never
/// accepts a head on trust.
#[test]
fn a_declared_head_the_log_does_not_recompute_is_refused() {
    let plan = WirePlan::honest(7, 4, 1, 10_000);
    let members = members();
    let (_, addrs) = run_world(&plan, &members);

    let service_listener = uvo_transport::Listener::bind("127.0.0.1:0").expect("bind");
    let bootstrap_addr = service_listener.local_addr().expect("addr");
    let server = serve_join_in_thread(
        service_listener,
        members.clone(),
        addrs,
        0,
        uvo_types::Hash32::ZERO,
        1,
        plan_rounds(&plan),
        1,
        3_000,
        vec![[41u8; 32]],
    );

    let me = &members[3];
    let error = join(
        &plan,
        me,
        &bootstrap_addr,
        members[0].auth_id,
        [42u8; 32],
        3_000,
    )
    .expect_err("a head the log does not recompute must be refused");
    assert!(
        matches!(error, JoinError::Refused(reason) if reason.contains("recompute")),
        "the refusal must name the head check: {error:?}"
    );
    assert_eq!(server.join().expect("the service thread"), Ok(1));
}

/// A log that repeats an applied round is refused by the synchronisation core
/// (NR-15: the applied set is never bypassed), not silently applied.
#[test]
fn a_log_that_replays_an_applied_round_is_refused() {
    let plan = WirePlan::honest(7, 4, 1, 10_000);
    let members = members();
    let (_, addrs) = run_world(&plan, &members);

    let mut rounds = plan_rounds(&plan);
    // The same round twice: the second application must hit the applied set.
    let repeated = rounds[0].clone();
    rounds.push(repeated);

    let service_listener = uvo_transport::Listener::bind("127.0.0.1:0").expect("bind");
    let bootstrap_addr = service_listener.local_addr().expect("addr");
    let server = serve_join_in_thread(
        service_listener,
        members.clone(),
        addrs,
        0,
        uvo_types::Hash32::ZERO,
        2,
        rounds,
        1,
        3_000,
        vec![[51u8; 32]],
    );

    let me = &members[3];
    let error = join(
        &plan,
        me,
        &bootstrap_addr,
        members[0].auth_id,
        [52u8; 32],
        3_000,
    )
    .expect_err("a replaying log must be refused");
    assert!(
        matches!(error, JoinError::Refusal(_)),
        "the refusal must be the typed transport row: {error:?}"
    );
    assert_eq!(server.join().expect("the service thread"), Ok(1));
}

/// `world_of` names each member with the address it was handed, so a caller
/// cannot silently publish a world misaligned with its member list.
#[test]
fn world_of_keeps_the_member_order() {
    let members = members();
    let addrs: Vec<String> = (0..4).map(|i| format!("127.0.0.1:7{i}00")).collect();
    let world = world_of(&members, &addrs);
    assert_eq!(world.members.len(), 4);
    for (member, (source, addr)) in world.members.iter().zip(members.iter().zip(addrs.iter())) {
        assert_eq!(member.auth_root, source.auth_id);
        assert_eq!(member.device_key, source.key);
        assert_eq!(&member.addr, addr);
    }
    assert!(world.member(&members[2].auth_id).is_some());
    assert!(world
        .member(&Member::from_seed([0xAB; 32]).auth_id)
        .is_none());
}
