//! Behaviour tests for the loopback ordering prototype.
//!
//! Each test is named for the rule it pins and fails if that rule breaks. None
//! of them claims the prototype is a network or a safety proof; they pin exactly
//! the behaviour `crates/uvo-net` documents.

use uvo_execution::RejectionCode;
use uvo_hide::Device;
use uvo_net::{Config, Envelope, EnvelopeBody, NetError, NodeId, Payload, Sim};
use uvo_types::{EntityId, Hash32};

fn alice() -> EntityId {
    EntityId::from_bytes([2u8; 32])
}

fn bob() -> EntityId {
    EntityId::from_bytes([3u8; 32])
}

/// With no faults, every node applies the same batch and reaches the same
/// commitment, and a quorum of `2f + 1` of `3f + 1` signs it.
#[test]
fn honest_nodes_agree_on_one_commitment() {
    let mut sim = Sim::new(Config::honest(4), 7).unwrap();
    assert_eq!(sim.faults(), 1);
    assert_eq!(sim.quorum(), 3);

    let (issue, _object) = sim.issue(alice(), 1_000, 1);
    let commit = sim.run_round(vec![issue]).unwrap();

    assert_eq!(commit.round, 0);
    assert_eq!(commit.commitment, sim.commitment());
    assert_eq!(commit.signers.len(), 4, "every honest node votes");

    // After the commit, every node holds a state with the agreed commitment.
    let reached: Vec<Hash32> = sim
        .evaluate_on_all(&[])
        .into_iter()
        .map(|(_, outcome)| outcome.expect("an empty batch is accepted"))
        .collect();
    assert_eq!(reached, vec![commit.commitment; 4]);
}

/// A Byzantine leader that sends two conflicting batches in one round is
/// detected as a split view, naming the two diverging commitments, and no
/// agreement is reported for the round.
#[test]
fn an_equivocating_leader_is_detected_as_a_split_view() {
    let mut sim = Sim::new(Config::honest(4), 7).unwrap();
    let before = sim.commitment();

    let (to_alice, _) = sim.issue(alice(), 1_000, 1);
    let (to_bob, _) = sim.issue(bob(), 1_000, 1);

    let error = sim
        .run_equivocating_round(vec![to_alice], vec![to_bob])
        .unwrap_err();
    match error {
        NetError::SplitView {
            round,
            first,
            second,
            ..
        } => {
            assert_eq!(round, 0);
            assert_ne!(first, second, "the two commitments must diverge");
        }
        other => panic!("expected a SplitView, got {other:?}"),
    }

    // No agreement is reported: the commitment did not move.
    assert_eq!(sim.commitment(), before);
}

/// Once a commitment is final, an object it spent cannot be spent again on any
/// node: every node refuses a second spend with `DoubleSpend`.
#[test]
fn a_finalized_object_cannot_be_double_spent_across_nodes() {
    let mut sim = Sim::new(Config::honest(4), 7).unwrap();

    let (issue, object) = sim.issue(alice(), 1_000, 1);
    sim.run_round(vec![issue]).unwrap();

    let spend = sim.transfer(object, alice(), bob(), 1_000, 2);
    let commit = sim.run_round(vec![spend]).unwrap();
    assert_eq!(sim.commitment(), commit.commitment);

    // A second spend of the same (now finalized, spent) object.
    let again = sim.transfer(object, alice(), bob(), 1_000, 3);
    let outcomes = sim.evaluate_on_all(&[again]);
    assert_eq!(outcomes.len(), 4);
    for (node, outcome) in outcomes {
        assert_eq!(
            outcome,
            Err(RejectionCode::DoubleSpend),
            "node {node} accepted a double spend"
        );
    }
}

/// A silent leader makes the round change view (leader index `+ 1`) and commit
/// under the next leader.
#[test]
fn a_silent_leader_triggers_a_view_change() {
    let mut sim = Sim::new(
        Config {
            nodes: 4,
            silent: vec![0],
            view_timeout: 1,
        },
        7,
    )
    .unwrap();

    let (issue, _) = sim.issue(alice(), 1_000, 1);
    let commit = sim.run_round(vec![issue]).unwrap();

    assert!(
        commit.view >= 1,
        "the round must have changed view, got {}",
        commit.view
    );
    // Three honest nodes remain, which is exactly the quorum of `2f + 1`.
    assert_eq!(commit.signers.len(), 3);
    assert_eq!(sim.ticks(), 1, "one view timed out");
    let trace = sim.trace().join("\n");
    assert!(trace.contains("leader silent -> view change"), "{trace}");
    assert!(trace.contains("timeout after 1 ticks"), "{trace}");
}

/// A silent node that is not the leader does not stop the honest quorum.
#[test]
fn a_silent_node_does_not_stop_the_honest_quorum() {
    let mut sim = Sim::new(
        Config {
            nodes: 4,
            silent: vec![3],
            view_timeout: 1,
        },
        7,
    )
    .unwrap();

    let (issue, _) = sim.issue(alice(), 1_000, 1);
    let commit = sim.run_round(vec![issue]).unwrap();
    assert_eq!(commit.view, 0, "no view change was needed");
    assert_eq!(
        commit.signers.len(),
        3,
        "the three honest nodes form the quorum"
    );
}

/// The same seed produces the same trace digest; a different seed does not.
#[test]
fn the_simulator_is_deterministic_for_a_seed() {
    let run = |seed: u64| {
        let mut sim = Sim::new(Config::honest(4), seed).unwrap();
        let (issue, object) = sim.issue(alice(), 1_000, 1);
        sim.run_round(vec![issue]).unwrap();
        let spend = sim.transfer(object, alice(), bob(), 1_000, 2);
        sim.run_round(vec![spend]).unwrap();
        sim.trace_digest()
    };

    let first = run(7);
    assert_eq!(
        first,
        run(7),
        "the same seed must yield the same trace digest"
    );
    assert_ne!(first, run(8), "a different seed changes the trace");
    // The digest is frozen: a change to the simulator shows up here.
    assert_eq!(
        first.to_hex(),
        "52b6e8ba6cd7b986ad195a14faa90ddb5ecf66fcd0bf64580a1178d2327a028c"
    );
}

/// An envelope is signed through HIDE, round-trips canonically, and is refused
/// when tampered with or verified under the wrong key.
#[test]
fn an_envelope_is_signed_verified_and_refused_when_tampered() {
    let device = Device::from_seed(&[3u8; 32]).unwrap();
    let key = device.verifying().to_bytes();

    let body = EnvelopeBody {
        sender: NodeId::from_bytes([1u8; 32]),
        round: 0,
        view: 0,
        payload: Payload::Vote {
            commitment: Hash32::from_bytes([9u8; 32]),
        },
    };
    let envelope = Envelope::sign(body, &device);

    // A genuine envelope verifies, and its canonical bytes round-trip.
    envelope.verify(&key).unwrap();
    let bytes = uvo_format::to_canonical(&envelope);
    let decoded: Envelope = uvo_format::from_canonical(&bytes).unwrap();
    assert_eq!(decoded, envelope);

    // Tampering with the signed body is refused.
    let mut tampered = envelope.clone();
    tampered.body.round = 1;
    assert!(matches!(
        tampered.verify(&key),
        Err(NetError::BadSignature { .. })
    ));

    // Verifying under the wrong key is refused.
    assert!(envelope.verify(&[0u8; 32]).is_err());
}
