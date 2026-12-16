//! Behaviour tests for the UVO-0015 cross-domain finality prototype.
//!
//! Each test is named for the rule it pins and fails when that rule breaks.
//! The prototype is in-process and single-machine; these tests pin exactly the
//! behaviour `crates/uvo-net/src/cross_domain.rs` documents, including the
//! byte-for-byte reproduction of the UVO-0015 §4 worked example.

use uvo_execution::{apply, AuthReport};
use uvo_net::{
    CrossDomainRefusal, Destination, FinalityProof, FinalityRule, GuardScope, SourceView,
};
use uvo_state::{IdentitySnapshot, State};
use uvo_transaction::{Leg, Output, SignerRef, Transaction, TxBody};
use uvo_types::{
    AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, ObjectId, Quantity, TxId,
};
use uvo_value::{derive_object_id, AssetClass, ObjectState};

fn domain_a() -> DomainId {
    DomainId::from_bytes([0x10; 32])
}

fn domain_b() -> DomainId {
    DomainId::from_bytes([0x20; 32])
}

fn domain_d() -> DomainId {
    DomainId::from_bytes([0x30; 32])
}

fn chain_a() -> ChainId {
    ChainId::from_bytes([0x11; 32])
}

fn issuer() -> EntityId {
    EntityId::from_bytes([1u8; 32])
}

fn alice() -> EntityId {
    EntityId::from_bytes([2u8; 32])
}

fn bob() -> EntityId {
    EntityId::from_bytes([3u8; 32])
}

fn device_of(n: u8) -> DeviceId {
    DeviceId::from_bytes([n.wrapping_add(200); 32])
}

fn snapshot(n: u8) -> IdentitySnapshot {
    let id = EntityId::from_bytes([n; 32]);
    IdentitySnapshot {
        root: uvo_crypto::tagged_hash(b"UVO/1.0 cross-domain test root", &[id.as_bytes()]),
        devices: vec![device_of(n)],
        epoch: 0,
    }
}

/// Apply one scenario transaction, marking every declared signer verified (the
/// engine's split: the caller decides signature validity; the scenario's
/// transactions are valid by construction).
fn apply_ok(state: &mut State, tx: &Transaction) {
    let mut auth = AuthReport::new();
    for signer in &tx.signers {
        auth.mark_verified(signer.identity, signer.device);
    }
    *state = apply(state, tx, &auth).expect("the scenario transaction must be valid");
}

/// A source domain (A) with a committed history:
///
/// 1. ISSUE 1000 to alice (creates `first`)
/// 2. ISSUE 500 to alice (creates `second`)
/// 3. TRANSFER `first` to bob — the consuming transaction of `first`
/// 4. TRANSFER `second` to bob — the consuming transaction of `second`
/// 5. ISSUE 7 to bob (creates `fresh`, which stays unspent)
///
/// so `first` and `second` are final (spent) at positions 3 and 4, and `fresh`
/// is committed but not final.
struct Source {
    state: State,
    log: Vec<Transaction>,
    first: ObjectId,
    fresh: ObjectId,
    consume_first: TxId,
    consume_second: TxId,
    /// The committed head after the ISSUE of `first`, before any consumption —
    /// a genuine earlier (stale) head for the anchor test.
    stale_head: Hash32,
}

fn source_scenario() -> Source {
    let domain = domain_a();
    let mut state = State::new(domain);
    state.identities.insert(issuer(), snapshot(1));
    state.identities.insert(alice(), snapshot(2));
    state.identities.insert(bob(), snapshot(3));
    let class = AssetClass::new("UVO", 0, Some(issuer()), domain);
    let asset = class.id;
    state.register_asset(class);

    let mut log = Vec::new();

    let first_issue = issue_tx(asset, 1_000, alice(), 1);
    let first = derive_object_id(asset, Quantity::new(1_000), alice(), first_issue.id(), 0);
    apply_ok(&mut state, &first_issue);
    log.push(first_issue);
    let stale_head = state.commitment();

    let second_issue = issue_tx(asset, 500, alice(), 2);
    let second = derive_object_id(asset, Quantity::new(500), alice(), second_issue.id(), 0);
    apply_ok(&mut state, &second_issue);
    log.push(second_issue);

    let consume_first_tx = transfer_tx(first, 1_000, 3);
    let consume_first = consume_first_tx.id();
    apply_ok(&mut state, &consume_first_tx);
    log.push(consume_first_tx);

    let consume_second_tx = transfer_tx(second, 500, 4);
    let consume_second = consume_second_tx.id();
    apply_ok(&mut state, &consume_second_tx);
    log.push(consume_second_tx);

    let fresh_issue = issue_tx(asset, 7, bob(), 5);
    let fresh = derive_object_id(asset, Quantity::new(7), bob(), fresh_issue.id(), 0);
    apply_ok(&mut state, &fresh_issue);
    log.push(fresh_issue);

    Source {
        state,
        log,
        first,
        fresh,
        consume_first,
        consume_second,
        stale_head,
    }
}

/// An ISSUE of `amount` of `asset` to `to`, signed by the issuer.
fn issue_tx(asset: AssetClassId, amount: u128, to: EntityId, nonce: u64) -> Transaction {
    Transaction {
        domain: domain_a(),
        chain: chain_a(),
        timestamp: nonce,
        nonce,
        body: TxBody::Issue {
            asset,
            to,
            amount: Quantity::new(amount),
        },
        signers: vec![SignerRef {
            identity: issuer(),
            device: device_of(1),
        }],
    }
}

/// A TRANSFER of the whole `input` object to bob, signed by alice.
fn transfer_tx(input: ObjectId, amount: u128, nonce: u64) -> Transaction {
    Transaction {
        domain: domain_a(),
        chain: chain_a(),
        timestamp: nonce,
        nonce,
        body: TxBody::Transfer {
            inputs: vec![input],
            outputs: vec![Output {
                to: bob(),
                amount: Quantity::new(amount),
            }],
            memo: None,
        },
        signers: vec![SignerRef {
            identity: alice(),
            device: device_of(2),
        }],
    }
}

/// The importing side's view of the source's committed head.
fn view(source: &Source) -> SourceView<'_> {
    SourceView {
        chain: chain_a(),
        rule: FinalityRule::LocalRegistry,
        head: source.state.commitment(),
        state: &source.state,
        log: &source.log,
    }
}

/// The UVO-0015 §4 worked example — the concrete five-field proof — is
/// reproduced byte-for-byte: the canonical encoding equals the specification's
/// hex, the proof id equals the specification's SHA-256, and the bytes
/// round-trip.
#[test]
fn the_spec_worked_example_is_reproduced_byte_for_byte() {
    let proof = FinalityProof {
        source_domain: DomainId::from_bytes([0x10; 32]),
        source_chain: ChainId::from_bytes([0x11; 32]),
        source_object: ObjectId::from_bytes([0xaa; 32]),
        consuming_tx: TxId::from_hex(
            "211e0b6e479a584c280a20eda1dc4b49fdf013cf196874852221e2263e80cbbd",
        )
        .unwrap(),
        seq: 1_000,
    };

    let expected = concat!(
        "a5015820101010101010101010101010101010101010101010101010101010101010101002",
        "582011111111111111111111111111111111111111111111111111111111111111110358",
        "20aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa045820211e0b",
        "6e479a584c280a20eda1dc4b49fdf013cf196874852221e2263e80cbbd051903e8"
    );
    let bytes = proof.to_bytes();
    assert_eq!(
        uvo_format::hex_encode(&bytes),
        expected,
        "the §4 worked example must be reproduced byte-for-byte"
    );
    assert_eq!(
        proof.proof_id().to_hex(),
        "376e4b2f8e5440344f3d250233216f4fccb050540535475db84fafdfe0c434d9",
        "the §4 proof id must reproduce"
    );
    assert_eq!(FinalityProof::from_bytes(&bytes).unwrap(), proof);
}

/// A proof emitted for a consumed object verifies against the source's
/// committed head and the import credits once and guards the source object.
#[test]
fn a_valid_import_is_accepted_and_writes_the_guard() {
    let source = source_scenario();
    let view = view(&source);
    let proof = view.prove(source.first).unwrap();

    assert_eq!(proof.source_domain, domain_a());
    assert_eq!(proof.source_chain, chain_a());
    assert_eq!(proof.source_object, source.first);
    assert_eq!(proof.consuming_tx, source.consume_first);
    assert_eq!(proof.seq, 3, "the consuming tx is at position 3");

    let mut guard = GuardScope::new();
    let mut destination = Destination::new(domain_b(), &mut guard);
    let credit = destination.import(&proof, &view).unwrap();

    assert_eq!(credit.destination, domain_b());
    assert_eq!(credit.source_domain, domain_a());
    assert_eq!(credit.source_object, source.first);
    assert_eq!(credit.consuming_tx, source.consume_first);
    assert_eq!(credit.seq, 3);
    assert_eq!(credit.proof_id, proof.proof_id());
    assert!(
        guard.is_guarded(&source.first),
        "the guard holds the source object id"
    );
    assert_eq!(guard.len(), 1);
    // The negative halves of every accessor: a scope with nothing in it is
    // empty with len 0, an object nobody guarded is reported as neither
    // guarded nor known, and the credited entry reads back field for field
    // through `get` (the same values the returned credit carries).
    assert!(GuardScope::new().is_empty());
    assert_eq!(GuardScope::new().len(), 0);
    assert!(!guard.is_guarded(&source.fresh));
    assert!(guard.get(&source.fresh).is_none());
    let recorded = guard
        .get(&source.first)
        .expect("the credited entry is readable");
    assert_eq!(recorded.source_object, source.first);
    assert_eq!(recorded.consuming_tx, source.consume_first);
    assert_eq!(recorded.seq, 3);
    assert!(!guard.is_empty());
}

/// The largest historical loss class: a second claim naming the same source
/// object is refused by the guard, with a refusal that names the source object
/// id, and nothing is credited.
#[test]
fn a_second_claim_naming_the_same_source_object_is_refused() {
    let source = source_scenario();
    let view = view(&source);
    let proof = view.prove(source.first).unwrap();

    let mut guard = GuardScope::new();
    {
        let mut destination = Destination::new(domain_b(), &mut guard);
        destination.import(&proof, &view).unwrap();
        let refusal = destination.import(&proof, &view).unwrap_err();
        match refusal {
            CrossDomainRefusal::Duplicate { object, previous } => {
                assert_eq!(
                    object, source.first,
                    "the refusal names the source object id"
                );
                assert_eq!(previous.destination, domain_b());
                assert_eq!(previous.consuming_tx, source.consume_first);
            }
            other => panic!("expected a Duplicate refusal, got {other:?}"),
        }
    }
    assert_eq!(guard.len(), 1, "the second claim credited nothing");
}

/// A second claim naming the object on ANOTHER destination finds the key
/// present in the shared scope and is refused — the object is consumed once,
/// globally, not once per domain (XR-6, R-5).
#[test]
fn a_second_destination_is_refused_by_the_shared_guard() {
    let source = source_scenario();
    let view = view(&source);
    let proof = view.prove(source.first).unwrap();

    let mut guard = GuardScope::new();
    {
        let mut first_destination = Destination::new(domain_b(), &mut guard);
        first_destination.import(&proof, &view).unwrap();
    }
    let mut third_destination = Destination::new(domain_d(), &mut guard);
    let refusal = third_destination.import(&proof, &view).unwrap_err();
    match refusal {
        CrossDomainRefusal::Duplicate { object, previous } => {
            assert_eq!(object, source.first);
            assert_eq!(
                previous.destination,
                domain_b(),
                "the refusal names the destination that credited first"
            );
        }
        other => panic!("expected a Duplicate refusal, got {other:?}"),
    }
    assert_eq!(guard.len(), 1);
}

/// A proof minted for another source domain is refused (R-4, XR-10): the
/// domain is inside the committed bytes.
#[test]
fn a_proof_for_another_domain_is_refused() {
    let source = source_scenario();
    let view = view(&source);
    let mut proof = view.prove(source.first).unwrap();
    proof.source_domain = domain_b();

    let mut guard = GuardScope::new();
    let mut destination = Destination::new(domain_b(), &mut guard);
    match destination.import(&proof, &view).unwrap_err() {
        CrossDomainRefusal::WrongDomain { proof, committed } => {
            assert_eq!(proof, domain_b());
            assert_eq!(committed, domain_a());
        }
        other => panic!("expected a WrongDomain refusal, got {other:?}"),
    }
    assert!(guard.is_empty(), "no credit on a refused proof");
}

/// A proof minted for another source chain is refused (R-4, XR-10).
#[test]
fn a_proof_for_another_chain_is_refused() {
    let source = source_scenario();
    let view = view(&source);
    let mut proof = view.prove(source.first).unwrap();
    proof.source_chain = ChainId::from_bytes([0x99; 32]);

    let mut guard = GuardScope::new();
    let mut destination = Destination::new(domain_b(), &mut guard);
    match destination.import(&proof, &view).unwrap_err() {
        CrossDomainRefusal::WrongChain { proof, published } => {
            assert_eq!(proof, ChainId::from_bytes([0x99; 32]));
            assert_eq!(published, chain_a());
        }
        other => panic!("expected a WrongChain refusal, got {other:?}"),
    }
    assert!(guard.is_empty());
}

/// A head that does not recompute from the committed state is refused (XR-3):
/// here the anchor is the source's genuinely earlier head, which its committed
/// state no longer matches.
#[test]
fn a_stale_head_is_refused() {
    let source = source_scenario();
    let proof = view(&source).prove(source.first).unwrap();
    let stale = SourceView {
        head: source.stale_head,
        ..view(&source)
    };

    match stale.verify(&proof).unwrap_err() {
        CrossDomainRefusal::HeadMismatch {
            claimed,
            recomputed,
        } => {
            assert_eq!(claimed, source.stale_head);
            assert_eq!(recomputed, source.state.commitment());
        }
        other => panic!("expected a HeadMismatch refusal, got {other:?}"),
    }
}

/// A proof naming an object the source never committed is refused (R-2).
#[test]
fn a_proof_naming_an_object_the_source_never_committed_is_refused() {
    let source = source_scenario();
    let view = view(&source);
    let mut proof = view.prove(source.first).unwrap();
    proof.source_object = ObjectId::from_bytes([0xee; 32]);

    match view.verify(&proof).unwrap_err() {
        CrossDomainRefusal::UnknownObject { object } => {
            assert_eq!(object, ObjectId::from_bytes([0xee; 32]));
        }
        other => panic!("expected an UnknownObject refusal, got {other:?}"),
    }
}

/// A proof for an object that is still unspent on the source is refused
/// (R-3): its "finality" would be a reversal waiting to happen. The source
/// cannot even emit such a proof.
#[test]
fn a_proof_for_an_unspent_object_is_refused() {
    let source = source_scenario();
    let view = view(&source);
    assert_eq!(
        source.state.objects.get(&source.fresh).unwrap().state,
        ObjectState::Unspent
    );

    // The source refuses to emit a proof for an object that is not final.
    match view.prove(source.fresh).unwrap_err() {
        CrossDomainRefusal::NotFinal { object } => assert_eq!(object, source.fresh),
        other => panic!("expected a NotFinal refusal from prove, got {other:?}"),
    }

    // And a hand-minted proof for it is refused by the verifier.
    let proof = FinalityProof {
        source_domain: domain_a(),
        source_chain: chain_a(),
        source_object: source.fresh,
        consuming_tx: source.consume_first,
        seq: 3,
    };
    match view.verify(&proof).unwrap_err() {
        CrossDomainRefusal::NotFinal { object } => assert_eq!(object, source.fresh),
        other => panic!("expected a NotFinal refusal from verify, got {other:?}"),
    }
}

/// A proof whose consuming transaction is not in the committed history is
/// refused (R-2, R-3): a reorged, withheld or fabricated consumption.
#[test]
fn a_proof_over_an_uncommitted_consumption_is_refused() {
    let source = source_scenario();
    let view = view(&source);
    let mut proof = view.prove(source.first).unwrap();
    proof.consuming_tx = TxId::from_bytes([0xcc; 32]);

    match view.verify(&proof).unwrap_err() {
        CrossDomainRefusal::UncommittedConsumption { consuming_tx } => {
            assert_eq!(consuming_tx, TxId::from_bytes([0xcc; 32]));
        }
        other => panic!("expected an UncommittedConsumption refusal, got {other:?}"),
    }
}

/// A proof whose named transaction is committed but does not consume the named
/// object is falsified and refused (UVO-0015 §4).
#[test]
fn a_proof_whose_transaction_does_not_consume_the_object_is_refused() {
    let source = source_scenario();
    let view = view(&source);
    let mut proof = view.prove(source.first).unwrap();
    proof.consuming_tx = source.consume_second;
    proof.seq = 4;

    match view.verify(&proof).unwrap_err() {
        CrossDomainRefusal::DoesNotConsume {
            object,
            consuming_tx,
        } => {
            assert_eq!(object, source.first);
            assert_eq!(consuming_tx, source.consume_second);
        }
        other => panic!("expected a DoesNotConsume refusal, got {other:?}"),
    }
}

/// A proof carrying a position that is not the consuming transaction's
/// position is refused (XR-2).
#[test]
fn a_proof_with_a_wrong_position_is_refused() {
    let source = source_scenario();
    let view = view(&source);
    let mut proof = view.prove(source.first).unwrap();
    proof.seq = 9;

    match view.verify(&proof).unwrap_err() {
        CrossDomainRefusal::SequenceMismatch { proof, position } => {
            assert_eq!(proof, 9);
            assert_eq!(position, 3);
        }
        other => panic!("expected a SequenceMismatch refusal, got {other:?}"),
    }
}

/// An object that declares another domain cannot be final on this source
/// (INV-20): the verifier refuses it.
#[test]
fn a_foreign_object_in_the_source_state_is_refused() {
    let mut source = source_scenario();
    source.state.objects.get_mut(&source.first).unwrap().domain = domain_d();
    let view = view(&source);
    let proof = FinalityProof {
        source_domain: domain_a(),
        source_chain: chain_a(),
        source_object: source.first,
        consuming_tx: source.consume_first,
        seq: 3,
    };

    match view.verify(&proof).unwrap_err() {
        CrossDomainRefusal::ForeignObject {
            object,
            object_domain,
            source_domain,
        } => {
            assert_eq!(object, source.first);
            assert_eq!(object_domain, domain_d());
            assert_eq!(source_domain, domain_a());
        }
        other => panic!("expected a ForeignObject refusal, got {other:?}"),
    }
}

/// A presented log that is not the committed head's applied history is
/// refused: every later check would otherwise be about a history the head does
/// not stand for.
#[test]
fn a_log_that_is_not_the_committed_history_is_refused() {
    let source = source_scenario();
    let proof = view(&source).prove(source.first).unwrap();
    let truncated = SourceView {
        log: &source.log[..2],
        ..view(&source)
    };

    match truncated.verify(&proof).unwrap_err() {
        CrossDomainRefusal::HistoryMismatch { applied, recorded } => {
            assert_eq!(applied, 5);
            assert_eq!(recorded, 2);
        }
        other => panic!("expected a HistoryMismatch refusal, got {other:?}"),
    }
}

/// A source whose presented history does not contain any transaction that
/// consumes the spent object refuses to emit a proof for it: there is no
/// consumption to name, so no verifying proof exists.
#[test]
fn a_source_that_cannot_name_the_consuming_transaction_refuses_to_prove() {
    let source = source_scenario();
    let truncated = SourceView {
        log: &source.log[..2],
        ..view(&source)
    };

    match truncated.prove(source.first).unwrap_err() {
        CrossDomainRefusal::NoConsumption { object } => assert_eq!(object, source.first),
        other => panic!("expected a NoConsumption refusal, got {other:?}"),
    }
}

/// The same inputs produce byte-identical proof bytes and the same verdict:
/// prove, verify and import are pure functions of the committed head.
#[test]
fn the_prototype_is_deterministic_for_the_same_inputs() {
    let first = source_scenario();
    let second = source_scenario();

    let proof_a = view(&first).prove(first.first).unwrap();
    let proof_b = view(&second).prove(second.first).unwrap();
    assert_eq!(proof_a.to_bytes(), proof_b.to_bytes(), "same bytes");
    assert_eq!(proof_a.proof_id(), proof_b.proof_id());
    assert_eq!(proof_a, proof_b);

    let mut guard_a = GuardScope::new();
    let mut guard_b = GuardScope::new();
    let verdict_a = Destination::new(domain_b(), &mut guard_a).import(&proof_a, &view(&first));
    let verdict_b = Destination::new(domain_b(), &mut guard_b).import(&proof_b, &view(&second));
    assert_eq!(verdict_a, verdict_b, "same verdict");

    // And a second import in each world refuses identically.
    let repeat_a = {
        let mut destination_a = Destination::new(domain_b(), &mut guard_a);
        destination_a.import(&proof_a, &view(&first)).unwrap_err()
    };
    let repeat_b = {
        let mut destination_b = Destination::new(domain_b(), &mut guard_b);
        destination_b.import(&proof_b, &view(&second)).unwrap_err()
    };
    assert_eq!(repeat_a, repeat_b, "same duplicate refusal");
    match repeat_a {
        CrossDomainRefusal::Duplicate { object, .. } => assert_eq!(object, first.first),
        other => panic!("expected a Duplicate refusal, got {other:?}"),
    }
}

/// A presented log of the RIGHT length but naming a transaction the state
/// never applied is refused: the length check alone cannot see it, so the
/// per-entry rule (every id unique AND applied) is the check that refuses.
/// Under the `|| -> &&` mutant a swapped-in stranger would pass the loop and
/// the length comparison would agree, so this is the case that separates them.
#[test]
fn a_same_length_log_naming_a_stranger_transaction_is_refused() {
    let source = source_scenario();
    let proof = view(&source).prove(source.first).unwrap();
    let mut swapped = source.log.clone();
    // Same length; one position now names a transaction that was never
    // applied. The proof's own consuming transaction is left untouched, so
    // every OTHER check would pass and only the history rule can refuse.
    swapped[3] = transfer_tx(source.fresh, 7, 99);
    let swapped_view = SourceView {
        log: &swapped,
        ..view(&source)
    };
    match swapped_view.verify(&proof).unwrap_err() {
        CrossDomainRefusal::HistoryMismatch { applied, recorded } => {
            assert_eq!(applied, 5);
            assert_eq!(recorded, 5);
        }
        other => panic!("expected a HistoryMismatch refusal, got {other:?}"),
    }
}

/// An EXCHANGE consumes the inputs of BOTH legs: an object spent by either leg
/// alone is a finality-provable consumption, and the proof for it is accepted.
/// The mirror must read both legs; under an `|| -> &&` (or the deleted arm) an
/// object in one leg only would be reported as consumed by no transaction.
#[test]
fn an_exchange_leg_consumes_its_own_inputs() {
    let domain = domain_a();
    let mut state = State::new(domain);
    state.identities.insert(issuer(), snapshot(1));
    state.identities.insert(alice(), snapshot(2));
    state.identities.insert(bob(), snapshot(3));
    let class = AssetClass::new("UVO", 0, Some(issuer()), domain);
    let asset = class.id;
    state.register_asset(class);

    let mut log = Vec::new();

    let alice_issue = issue_tx(asset, 10, alice(), 1);
    let alice_object = derive_object_id(asset, Quantity::new(10), alice(), alice_issue.id(), 0);
    apply_ok(&mut state, &alice_issue);
    log.push(alice_issue);

    let bob_issue = issue_tx(asset, 20, bob(), 2);
    let bob_object = derive_object_id(asset, Quantity::new(20), bob(), bob_issue.id(), 0);
    apply_ok(&mut state, &bob_issue);
    log.push(bob_issue);

    let stale_head = state.commitment();

    // One exchange: alice's object is consumed by leg A only, bob's by leg B
    // only, and each leg conserves its own amount.
    let exchange = Transaction {
        domain,
        chain: chain_a(),
        timestamp: 3,
        nonce: 3,
        body: TxBody::Exchange {
            leg_a: Leg {
                inputs: vec![alice_object],
                outputs: vec![Output {
                    to: bob(),
                    amount: Quantity::new(10),
                }],
            },
            leg_b: Leg {
                inputs: vec![bob_object],
                outputs: vec![Output {
                    to: alice(),
                    amount: Quantity::new(20),
                }],
            },
        },
        signers: vec![
            SignerRef {
                identity: alice(),
                device: device_of(2),
            },
            SignerRef {
                identity: bob(),
                device: device_of(3),
            },
        ],
    };
    let exchange_id = exchange.id();
    apply_ok(&mut state, &exchange);
    log.push(exchange);

    let source = Source {
        state,
        log,
        first: alice_object,
        fresh: bob_object,
        consume_first: exchange_id,
        consume_second: exchange_id,
        stale_head,
    };

    // Each object is provable through the leg that consumed it.
    for object in [alice_object, bob_object] {
        let view = view(&source);
        let proof = view
            .prove(object)
            .expect("an exchange-consumed object is finality-provable");
        assert_eq!(proof.consuming_tx, exchange_id);
        assert_eq!(proof.seq, 3, "the exchange is at position 3");
        let mut guard = GuardScope::new();
        let mut destination = Destination::new(domain_b(), &mut guard);
        destination
            .import(&proof, &view)
            .expect("the exchange proof is accepted");
        assert!(guard.is_guarded(&object));
    }
}

/// A CONSUME spends the objects it names (into the null holder): a proof for
/// one is emitted and accepted. Under the deleted `Burn | Consume | Redeem`
/// arm a consumed object would look like one no committed transaction
/// consumes, and no proof could be emitted for it.
#[test]
fn a_consume_instruction_consumes_its_objects() {
    let domain = domain_a();
    let mut state = State::new(domain);
    state.identities.insert(issuer(), snapshot(1));
    state.identities.insert(alice(), snapshot(2));
    let class = AssetClass::new("UVO", 0, Some(issuer()), domain);
    let asset = class.id;
    state.register_asset(class);

    let mut log = Vec::new();

    let issue = issue_tx(asset, 10, alice(), 1);
    let object = derive_object_id(asset, Quantity::new(10), alice(), issue.id(), 0);
    apply_ok(&mut state, &issue);
    log.push(issue);

    let stale_head = state.commitment();

    let consume = Transaction {
        domain,
        chain: chain_a(),
        timestamp: 2,
        nonce: 2,
        body: TxBody::Consume {
            objects: vec![object],
        },
        signers: vec![SignerRef {
            identity: alice(),
            device: device_of(2),
        }],
    };
    let consume_id = consume.id();
    apply_ok(&mut state, &consume);
    log.push(consume);

    let source = Source {
        state,
        log,
        first: object,
        fresh: object,
        consume_first: consume_id,
        consume_second: consume_id,
        stale_head,
    };

    let view = view(&source);
    let proof = view
        .prove(object)
        .expect("a consumed object is finality-provable");
    assert_eq!(proof.consuming_tx, consume_id);
    assert_eq!(proof.seq, 2);
    let mut guard = GuardScope::new();
    let mut destination = Destination::new(domain_b(), &mut guard);
    destination
        .import(&proof, &view)
        .expect("the consume proof is accepted");
    assert!(guard.is_guarded(&object));
}
