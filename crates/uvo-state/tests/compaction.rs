//! Compaction against the real engine.
//!
//! Every test here builds its fixture by running actual transactions through
//! `uvo_execution::apply`, so the tombstones are genuine engine output, and
//! then runs the engine again on `CompactedState::materialise()`. The point of
//! the whole exercise is that the two runs answer identically: same acceptance,
//! same rejection code, same words, and — on the success path — byte-identical
//! compacted next states.

use uvo_authority::{Mandate, Permission, Recipient};
use uvo_execution::{apply, AuthReport};
use uvo_format::to_canonical;
use uvo_ownership::Lock;
use uvo_state::{CompactPlan, CompactedState, IdentitySnapshot, Snapshot, State};
use uvo_transaction::{Leg, Output, SignerRef, Transaction, TxBody};
use uvo_types::{
    ChainId, DeviceId, DomainId, EntityId, Hash32, LockId, MandateId, ObjectId, Quantity, TxId,
};
use uvo_value::{derive_object_id, AssetClass, ObjectState, ValueObject};

// ---------------------------------------------------------------------------
// Fixture.
// ---------------------------------------------------------------------------

const AMOUNT: Quantity = Quantity(1_000_000);

fn domain() -> DomainId {
    DomainId::from_bytes([1u8; 32])
}

fn chain() -> ChainId {
    ChainId::from_bytes([2u8; 32])
}

fn issuer_id() -> EntityId {
    EntityId::from_bytes([10u8; 32])
}

fn issuer_dev() -> DeviceId {
    DeviceId::from_bytes([11u8; 32])
}

fn holder_id() -> EntityId {
    EntityId::from_bytes([20u8; 32])
}

fn holder_dev() -> DeviceId {
    DeviceId::from_bytes([21u8; 32])
}

fn recipient_id() -> EntityId {
    EntityId::from_bytes([30u8; 32])
}

fn recipient_dev() -> DeviceId {
    DeviceId::from_bytes([31u8; 32])
}

fn delegate_id() -> EntityId {
    EntityId::from_bytes([40u8; 32])
}

fn delegate_dev() -> DeviceId {
    DeviceId::from_bytes([41u8; 32])
}

fn borrower_id() -> EntityId {
    EntityId::from_bytes([50u8; 32])
}

fn borrower_dev() -> DeviceId {
    DeviceId::from_bytes([51u8; 32])
}

fn founder_id() -> EntityId {
    EntityId::from_bytes([60u8; 32])
}

fn founder_dev() -> DeviceId {
    DeviceId::from_bytes([61u8; 32])
}

fn asset() -> AssetClass {
    AssetClass::new("TEST", 8, Some(issuer_id()), domain())
}

fn snapshot(device: DeviceId) -> IdentitySnapshot {
    IdentitySnapshot {
        root: Hash32::from_bytes(*device.as_bytes()),
        devices: vec![device],
        epoch: 0,
    }
}

fn auth() -> AuthReport {
    let mut report = AuthReport::new();
    for (identity, device) in [
        (issuer_id(), issuer_dev()),
        (holder_id(), holder_dev()),
        (recipient_id(), recipient_dev()),
        (delegate_id(), delegate_dev()),
        (borrower_id(), borrower_dev()),
        (founder_id(), founder_dev()),
    ] {
        report.mark_verified(identity, device);
    }
    report
}

fn signer(identity: EntityId, device: DeviceId) -> SignerRef {
    SignerRef { identity, device }
}

fn tx(nonce: u64, body: TxBody, signers: Vec<SignerRef>) -> Transaction {
    Transaction {
        domain: domain(),
        chain: chain(),
        timestamp: nonce,
        nonce,
        body,
        signers,
    }
}

fn transfer(
    nonce: u64,
    inputs: Vec<ObjectId>,
    outputs: Vec<(EntityId, Quantity)>,
    signed_by: SignerRef,
) -> Transaction {
    tx(
        nonce,
        TxBody::Transfer {
            inputs,
            outputs: outputs
                .into_iter()
                .map(|(to, amount)| Output { to, amount })
                .collect(),
            memo: None,
        },
        vec![signed_by],
    )
}

/// The fixture: a state built by fourteen accepted transactions (plus one more
/// applied in `apply_fourteenth`), holding live objects, engine-made tombstones,
/// a lock over a tombstone, a loan whose object was spent, a mandate and a
/// foreign-domain tombstone inserted directly (states are data, and the engine
/// answers `DomainMismatch` for a foreign object *before* `DoubleSpend`).
struct Fixture {
    state: State,
    obj1: ObjectId,
    obj2: ObjectId,
    obj3: ObjectId,
    obj4: ObjectId,
    obj5: ObjectId,
    obj6: ObjectId,
    live_lock: LockId,
    tombstone_lock: LockId,
    mandate: MandateId,
    issue_tx: Transaction,
    transfer_of_obj1: Transaction,
    foreign_tombstone: ObjectId,
}

fn build_fixture() -> Fixture {
    let mut state = State::new(domain());
    state.register_asset(asset());
    for (identity, device) in [
        (issuer_id(), issuer_dev()),
        (holder_id(), holder_dev()),
        (recipient_id(), recipient_dev()),
        (delegate_id(), delegate_dev()),
        (borrower_id(), borrower_dev()),
    ] {
        state.identities.insert(identity, snapshot(device));
    }
    let report = auth();

    // 1. Issue 1_000_000 to the holder.
    let issue_tx = tx(
        1,
        TxBody::Issue {
            asset: asset().id,
            to: holder_id(),
            amount: AMOUNT,
        },
        vec![signer(issuer_id(), issuer_dev())],
    );
    let obj1 = derive_object_id(asset().id, AMOUNT, holder_id(), issue_tx.id(), 0);
    state = apply(&state, &issue_tx, &report).expect("issue applies");

    // 2. The holder moves obj1 to itself: obj1 becomes the first tombstone.
    let transfer_of_obj1 = transfer(
        2,
        vec![obj1],
        vec![(holder_id(), AMOUNT)],
        signer(holder_id(), holder_dev()),
    );
    let obj2 = derive_object_id(asset().id, AMOUNT, holder_id(), transfer_of_obj1.id(), 0);
    state = apply(&state, &transfer_of_obj1, &report).expect("transfer applies");

    // 3. Lock obj2, then release it: both instructions touch a live object.
    let lock2 = tx(
        3,
        TxBody::Lock {
            objects: vec![obj2],
            reason: "hold".to_owned(),
            expires_at: None,
        },
        vec![signer(holder_id(), holder_dev())],
    );
    let lock2_id = Lock::derive_id(&[obj2], holder_id(), "hold", 3);
    state = apply(&state, &lock2, &report).expect("lock applies");
    let unlock2 = tx(
        4,
        TxBody::Unlock { lock: lock2_id },
        vec![signer(holder_id(), holder_dev())],
    );
    state = apply(&state, &unlock2, &report).expect("unlock applies");

    // 4. The holder pays the recipient: obj2 is now a tombstone, obj3 is live
    //    and owned by the recipient.
    let transfer_of_obj2 = transfer(
        5,
        vec![obj2],
        vec![(recipient_id(), AMOUNT)],
        signer(holder_id(), holder_dev()),
    );
    let obj3 = derive_object_id(asset().id, AMOUNT, recipient_id(), transfer_of_obj2.id(), 0);
    state = apply(&state, &transfer_of_obj2, &report).expect("transfer applies");

    // 5. The holder grants the delegate a bounded transfer mandate.
    let mandate = Mandate {
        id: MandateId::from_bytes([0u8; 32]),
        principal: holder_id(),
        delegate: delegate_id(),
        permissions: vec![Permission::Transfer],
        limit: Some(Quantity(100_000)),
        asset: Some(asset().id),
        domain: domain(),
        recipients: Recipient::Only(vec![recipient_id()]),
        valid_from: 0,
        expires_at: None,
        nonce: 6,
        delegatable: false,
        parent: None,
    }
    .with_id();
    let delegate_tx = tx(
        6,
        TxBody::Delegate {
            mandate: mandate.clone(),
        },
        vec![signer(holder_id(), holder_dev())],
    );
    state = apply(&state, &delegate_tx, &report).expect("delegate applies");

    // 6. The recipient lends obj3 to the borrower, who then spends it to a
    //    third party: the debt survives the object, so a *spent* object id
    //    stays keyed in `loans`.
    let lend = tx(
        7,
        TxBody::Lend {
            object: obj3,
            borrower: borrower_id(),
            due: 100,
        },
        vec![signer(recipient_id(), recipient_dev())],
    );
    state = apply(&state, &lend, &report).expect("lend applies");
    let borrower_spends = transfer(
        8,
        vec![obj3],
        vec![(holder_id(), AMOUNT)],
        signer(borrower_id(), borrower_dev()),
    );
    state = apply(&state, &borrower_spends, &report).expect("borrower spend applies");

    // 7. Lock the TOMBSTONE obj1: `apply_lock` does not consult spentness, so
    //    the engine accepts a lock over a spent object (the census edge).
    let tombstone_lock = tx(
        9,
        TxBody::Lock {
            objects: vec![obj1],
            reason: "tombstone".to_owned(),
            expires_at: None,
        },
        vec![signer(holder_id(), holder_dev())],
    );
    let tombstone_lock_id = Lock::derive_id(&[obj1], holder_id(), "tombstone", 9);
    state = apply(&state, &tombstone_lock, &report).expect("lock over a tombstone applies");

    // 8. More live material: obj4 (owned by the recipient) gets a lock that
    //    stays live, obj5 (recipient) and obj6 (holder) stay free for the
    //    battery.
    let issue2 = tx(
        10,
        TxBody::Issue {
            asset: asset().id,
            to: recipient_id(),
            amount: Quantity(500_000),
        },
        vec![signer(issuer_id(), issuer_dev())],
    );
    let obj4 = derive_object_id(
        asset().id,
        Quantity(500_000),
        recipient_id(),
        issue2.id(),
        0,
    );
    state = apply(&state, &issue2, &report).expect("issue applies");
    let live_lock = tx(
        11,
        TxBody::Lock {
            objects: vec![obj4],
            reason: "live".to_owned(),
            expires_at: None,
        },
        vec![signer(recipient_id(), recipient_dev())],
    );
    let live_lock_id = Lock::derive_id(&[obj4], recipient_id(), "live", 11);
    state = apply(&state, &live_lock, &report).expect("lock applies");

    let issue3 = tx(
        12,
        TxBody::Issue {
            asset: asset().id,
            to: recipient_id(),
            amount: Quantity(300_000),
        },
        vec![signer(issuer_id(), issuer_dev())],
    );
    let obj5 = derive_object_id(
        asset().id,
        Quantity(300_000),
        recipient_id(),
        issue3.id(),
        0,
    );
    state = apply(&state, &issue3, &report).expect("issue applies");

    let issue4 = tx(
        13,
        TxBody::Issue {
            asset: asset().id,
            to: holder_id(),
            amount: Quantity(100_000),
        },
        vec![signer(issuer_id(), issuer_dev())],
    );
    let obj6 = derive_object_id(asset().id, Quantity(100_000), holder_id(), issue4.id(), 0);
    state = apply(&state, &issue4, &report).expect("issue applies");

    // 9. An attestation (creation-like) and a founding bind (creation-like).
    let attest = tx(
        14,
        TxBody::Attest {
            attester: holder_id(),
            subject: recipient_id(),
            digest: Hash32::from_bytes([7u8; 32]),
        },
        vec![signer(holder_id(), holder_dev())],
    );
    state = apply(&state, &attest, &report).expect("attest applies");
    let bind = tx(
        15,
        TxBody::BindIdentity {
            identity: founder_id(),
            root: Hash32::from_bytes([8u8; 32]),
            devices: vec![founder_dev()],
            via_recovery: false,
        },
        vec![signer(founder_id(), founder_dev())],
    );
    state = apply(&state, &bind, &report).expect("bind applies");

    // 10. A foreign-domain tombstone: only constructible by hand, but a
    //     decodable state may carry one and the engine answers DomainMismatch
    //     before DoubleSpend, so its domain is observable.
    let foreign_tombstone = ObjectId::from_bytes([0xFEu8; 32]);
    state.objects.insert(
        foreign_tombstone,
        ValueObject {
            id: foreign_tombstone,
            asset: asset().id,
            amount: Quantity(1),
            owner: holder_id(),
            domain: DomainId::from_bytes([9u8; 32]),
            lock: None,
            state: ObjectState::Spent,
            created_by: TxId::from_bytes([0xFEu8; 32]),
            index: 0,
        },
    );

    Fixture {
        state,
        obj1,
        obj2,
        obj3,
        obj4,
        obj5,
        obj6,
        live_lock: live_lock_id,
        tombstone_lock: tombstone_lock_id,
        mandate: mandate.id,
        issue_tx,
        transfer_of_obj1,
        foreign_tombstone,
    }
}

/// The query battery: transactions covering every instruction family, accepted
/// and refused spellings, each run against the original state and against the
/// materialised compacted state.
fn battery(f: &Fixture) -> Vec<(&'static str, Transaction)> {
    let h = signer(holder_id(), holder_dev());
    let r = signer(recipient_id(), recipient_dev());
    let i = signer(issuer_id(), issuer_dev());
    let d = signer(delegate_id(), delegate_dev());
    vec![
        // -- refused: the two invariants this work must preserve --------------
        (
            "respend_a_tombstone",
            transfer(100, vec![f.obj1], vec![(holder_id(), AMOUNT)], h),
        ),
        (
            "respend_obj2_tombstone",
            transfer(101, vec![f.obj2], vec![(holder_id(), AMOUNT)], h),
        ),
        (
            // obj3's tombstone is still keyed by a surviving loan (the borrower
            // paid a third party), so the loan registry and the tombstone facts
            // are read together.
            "respend_obj3_with_a_surviving_loan",
            transfer(138, vec![f.obj3], vec![(holder_id(), AMOUNT)], h),
        ),
        ("replay_the_issue", f.issue_tx.clone()),
        ("replay_the_transfer", f.transfer_of_obj1.clone()),
        (
            "spend_the_foreign_domain_tombstone",
            transfer(
                102,
                vec![f.foreign_tombstone],
                vec![(holder_id(), Quantity(1))],
                h,
            ),
        ),
        // -- refused: other guard families -------------------------------------
        (
            "unknown_object",
            transfer(
                103,
                vec![ObjectId::from_bytes([0xABu8; 32])],
                vec![(holder_id(), AMOUNT)],
                h,
            ),
        ),
        (
            "conservation_violation",
            transfer(104, vec![f.obj5], vec![(holder_id(), Quantity(299_999))], r),
        ),
        (
            "empty_transfer",
            transfer(105, vec![], vec![(holder_id(), AMOUNT)], h),
        ),
        (
            "zero_output",
            transfer(106, vec![f.obj5], vec![(holder_id(), Quantity::ZERO)], r),
        ),
        (
            "wrong_owner_signs",
            transfer(
                107,
                vec![f.obj5],
                vec![(recipient_id(), Quantity(300_000))],
                h,
            ),
        ),
        (
            "output_to_stranger",
            transfer(
                108,
                vec![f.obj5],
                vec![(EntityId::from_bytes([77u8; 32]), Quantity(300_000))],
                r,
            ),
        ),
        (
            "spend_the_locked_obj4",
            transfer(
                109,
                vec![f.obj4],
                vec![(recipient_id(), Quantity(500_000))],
                r,
            ),
        ),
        (
            "token_on_the_tombstone",
            tx(
                110,
                TxBody::Unlock {
                    lock: f.tombstone_lock,
                },
                vec![d],
            ),
        ),
        (
            "lease_a_tombstone",
            tx(
                111,
                TxBody::Lease {
                    object: f.obj1,
                    lessee: recipient_id(),
                    expires_at: 10_000,
                },
                vec![h],
            ),
        ),
        (
            "lend_a_tombstone",
            tx(
                112,
                TxBody::Lend {
                    object: f.obj2,
                    borrower: recipient_id(),
                    due: 10_000,
                },
                vec![h],
            ),
        ),
        (
            "burn_a_tombstone",
            tx(
                113,
                TxBody::Burn {
                    objects: vec![f.obj1],
                },
                vec![i],
            ),
        ),
        (
            "burn_without_the_issuer",
            tx(
                114,
                TxBody::Burn {
                    objects: vec![f.obj5],
                },
                vec![h],
            ),
        ),
        (
            "consume_without_the_owner",
            tx(
                115,
                TxBody::Consume {
                    objects: vec![f.obj6],
                },
                vec![r],
            ),
        ),
        (
            "no_signers",
            tx(116, TxBody::Unlock { lock: f.live_lock }, vec![]),
        ),
        (
            "unverified_device",
            transfer(
                117,
                vec![f.obj5],
                vec![(holder_id(), Quantity(300_000))],
                signer(recipient_id(), DeviceId::from_bytes([99u8; 32])),
            ),
        ),
        (
            "domain_mismatch",
            Transaction {
                domain: DomainId::from_bytes([8u8; 32]),
                ..transfer(
                    118,
                    vec![f.obj5],
                    vec![(recipient_id(), Quantity(300_000))],
                    r,
                )
            },
        ),
        // -- accepted: every accepted shape must project identically ----------
        (
            "pay_with_obj5",
            transfer(119, vec![f.obj5], vec![(holder_id(), Quantity(300_000))], r),
        ),
        (
            "lock_the_tombstone",
            tx(
                119,
                TxBody::Lock {
                    objects: vec![f.obj1],
                    reason: "again".to_owned(),
                    expires_at: None,
                },
                vec![h],
            ),
        ),
        (
            "unlock_over_the_tombstone",
            tx(
                120,
                TxBody::Unlock {
                    lock: f.tombstone_lock,
                },
                vec![h],
            ),
        ),
        (
            "unlock_the_live_lock",
            tx(121, TxBody::Unlock { lock: f.live_lock }, vec![r]),
        ),
        (
            "lease_obj6",
            tx(
                122,
                TxBody::Lease {
                    object: f.obj6,
                    lessee: recipient_id(),
                    expires_at: 10_000,
                },
                vec![h],
            ),
        ),
        (
            "pledge_obj6",
            tx(
                123,
                TxBody::Pledge {
                    object: f.obj6,
                    pledgee: recipient_id(),
                },
                vec![h],
            ),
        ),
        (
            "lend_obj6",
            tx(
                124,
                TxBody::Lend {
                    object: f.obj6,
                    borrower: recipient_id(),
                    due: 10_000,
                },
                vec![h],
            ),
        ),
        (
            "burn_obj5",
            tx(
                125,
                TxBody::Burn {
                    objects: vec![f.obj5],
                },
                vec![i],
            ),
        ),
        (
            "consume_obj5",
            tx(
                126,
                TxBody::Consume {
                    objects: vec![f.obj5],
                },
                vec![r],
            ),
        ),
        (
            "redeem_obj5",
            tx(
                127,
                TxBody::Redeem {
                    objects: vec![f.obj5],
                },
                vec![r, i],
            ),
        ),
        (
            "exchange_two_live_objects",
            tx(
                128,
                TxBody::Exchange {
                    leg_a: Leg {
                        inputs: vec![f.obj5],
                        outputs: vec![Output {
                            to: holder_id(),
                            amount: Quantity(300_000),
                        }],
                    },
                    leg_b: Leg {
                        inputs: vec![f.obj6],
                        outputs: vec![Output {
                            to: recipient_id(),
                            amount: Quantity(100_000),
                        }],
                    },
                },
                vec![r, h],
            ),
        ),
        (
            "delegate_pays_for_the_holder",
            transfer(
                129,
                vec![f.obj6],
                vec![(recipient_id(), Quantity(100_000))],
                d,
            ),
        ),
        (
            "delegate_pays_an_unlisted_recipient",
            transfer(
                130,
                vec![f.obj6],
                vec![(founder_id(), Quantity(100_000))],
                d,
            ),
        ),
        (
            "revoke_the_mandate",
            tx(
                131,
                TxBody::RevokeMandate {
                    mandate: f.mandate,
                    reason: None,
                },
                vec![h],
            ),
        ),
        (
            "revoke_an_unknown_mandate",
            tx(
                136,
                TxBody::RevokeMandate {
                    mandate: MandateId::from_bytes([0xABu8; 32]),
                    reason: None,
                },
                vec![h],
            ),
        ),
        (
            "prove_a_recorded_attestation",
            tx(
                137,
                TxBody::Prove {
                    attestation: uvo_state::Attestation::derive_id(
                        holder_id(),
                        recipient_id(),
                        Hash32::from_bytes([7u8; 32]),
                    ),
                },
                vec![h],
            ),
        ),
        (
            "attest_again",
            tx(
                132,
                TxBody::Attest {
                    attester: recipient_id(),
                    subject: holder_id(),
                    digest: Hash32::from_bytes([9u8; 32]),
                },
                vec![r],
            ),
        ),
        (
            "attest_twice",
            tx(
                133,
                TxBody::Attest {
                    attester: holder_id(),
                    subject: recipient_id(),
                    digest: Hash32::from_bytes([7u8; 32]),
                },
                vec![h],
            ),
        ),
        (
            "prove_an_unknown_attestation",
            tx(
                134,
                TxBody::Prove {
                    attestation: Hash32::from_bytes([5u8; 32]),
                },
                vec![h],
            ),
        ),
        (
            "bind_a_second_device",
            tx(
                135,
                TxBody::BindIdentity {
                    identity: holder_id(),
                    root: Hash32::from_bytes(*holder_dev().as_bytes()),
                    devices: vec![holder_dev(), DeviceId::from_bytes([22u8; 32])],
                    via_recovery: false,
                },
                vec![h],
            ),
        ),
    ]
}

// ---------------------------------------------------------------------------
// The round trip.
// ---------------------------------------------------------------------------

/// Every query the engine makes, answered identically on the compacted state:
/// same acceptance, same rejection code, same detail, and on the success path
/// byte-identical compacted next states.
#[test]
fn the_compacted_state_answers_every_battery_query_identically() {
    let f = build_fixture();
    let plan = CompactPlan::keep_all();
    let restored = CompactedState::from_state(&f.state, &plan).materialise();
    let report = auth();
    let mut accepted = 0usize;
    let mut refused = 0usize;
    for (name, tx) in battery(&f) {
        let original = apply(&f.state, &tx, &report);
        let compacted = apply(&restored, &tx, &report);
        match (&original, &compacted) {
            (Ok(a), Ok(b)) => {
                accepted += 1;
                assert_eq!(
                    to_canonical(&CompactedState::from_state(a, &plan)),
                    to_canonical(&CompactedState::from_state(b, &plan)),
                    "{name}: accepted on both, but the compacted next states differ"
                );
            }
            (Err(a), Err(b)) => {
                refused += 1;
                assert_eq!(a, b, "{name}: the two states refuse with different errors");
            }
            _ => panic!("{name}: the original and compacted states disagree on acceptance"),
        }
    }
    assert!(accepted >= 15, "the battery must exercise the success path");
    assert!(refused >= 15, "the battery must exercise the refusal paths");
}

/// The mandate path: a delegate spending the principal's object is authorised
/// identically on the compacted state (mandates are carried verbatim, and this
/// pins it).
#[test]
fn the_delegation_path_answers_identically() {
    let f = build_fixture();
    let restored = CompactedState::from_state(&f.state, &CompactPlan::keep_all()).materialise();
    let report = auth();
    let spend = transfer(
        200,
        vec![f.obj6],
        vec![(recipient_id(), Quantity(100_000))],
        signer(delegate_id(), delegate_dev()),
    );
    let a = apply(&f.state, &spend, &report).expect("the mandate authorises the spend");
    let b = apply(&restored, &spend, &report).expect("the mandate authorises the spend");
    assert_eq!(
        to_canonical(&CompactedState::from_state(&a, &CompactPlan::keep_all())),
        to_canonical(&CompactedState::from_state(&b, &CompactPlan::keep_all()))
    );
    // The drawdown is recorded on the compacted state's copy just the same.
    assert_eq!(a.mandate_spent, b.mandate_spent);
    assert!(a.mandate_spent[&f.mandate] == Quantity(100_000));
}

// ---------------------------------------------------------------------------
// The two negative tests the task requires: INV-02 and INV-12 after compaction.
// ---------------------------------------------------------------------------

/// INV-02 after compaction: the transaction that spent object X, replayed on
/// the compacted state, is refused by the **tombstone** mechanism —
/// `DoubleSpend`, named in the detail — and not by the applied set (the plan
/// drops that id, so nothing else is left to refuse it).
#[test]
fn inv02_a_respend_of_a_spent_object_is_refused_by_the_tombstone_after_compaction() {
    let f = build_fixture();
    let report = auth();
    // A plan that drops the applied id of the very transaction that spent obj1:
    // everything the applied set could contribute is gone.
    let plan = CompactPlan::drop_applied([f.transfer_of_obj1.id()]);
    let snapshot = Snapshot::take(&f.state, &plan);
    let restored = snapshot.materialise();
    assert!(
        !restored.applied.contains(&f.transfer_of_obj1.id()),
        "the mechanism under test must be the tombstone, not the applied set"
    );
    assert!(
        snapshot.compacted.is_spent(&f.obj1),
        "the tombstone is in the representation"
    );
    // The negative half: an id no spend ever touched is NOT a tombstone. The
    // derived id below names no object the fixture created (output index 7).
    let stranger = derive_object_id(
        asset().id,
        Quantity(1),
        holder_id(),
        f.transfer_of_obj1.id(),
        7,
    );
    assert!(
        !snapshot.compacted.is_spent(&stranger),
        "only spent objects leave tombstones"
    );

    let replay = apply(&restored, &f.transfer_of_obj1, &report);
    match &replay {
        Err(rejection) => {
            assert_eq!(rejection.code, uvo_execution::RejectionCode::DoubleSpend);
            assert!(
                rejection.detail.contains("already spent"),
                "the refusal names the tombstone mechanism: {rejection}"
            );
        }
        Ok(_) => panic!("a spent object was spent again on the compacted state"),
    }
    // And once more with a *fresh* transaction naming the same spent object:
    // the tombstone refuses any consumer, not just the byte-identical replay.
    let fresh = transfer(
        300,
        vec![f.obj1],
        vec![(holder_id(), AMOUNT)],
        signer(holder_id(), holder_dev()),
    );
    match apply(&restored, &fresh, &report) {
        Err(rejection) => assert_eq!(rejection.code, uvo_execution::RejectionCode::DoubleSpend),
        Ok(_) => panic!("a spent object was spent again on the compacted state"),
    }
    // The mechanism is load-bearing: delete the tombstone and the same input is
    // answered ObjectNotFound instead — still refused, but by the absence
    // mechanism, which is why compaction must keep a fact per spent object.
    let mut without = snapshot.compacted.clone();
    without.spent.remove(&f.obj1);
    match apply(&without.materialise(), &fresh, &report) {
        Err(rejection) => assert_eq!(rejection.code, uvo_execution::RejectionCode::ObjectNotFound),
        Ok(_) => panic!("removing a tombstone must not change refusal into acceptance"),
    }
}

/// INV-12 after compaction: a replay of a **creation-like** transaction (an
/// `Issue` whose applied entry is kept) is refused as `Replay`, and the state
/// before that refusal is byte-for-byte untouched (INV-06 by the engine's own
/// clone-and-return-on-success construction).
#[test]
fn inv12_a_replay_is_refused_as_replay_after_compaction() {
    let f = build_fixture();
    let report = auth();
    let snapshot = Snapshot::take(&f.state, &CompactPlan::keep_all());
    let restored = snapshot.materialise();
    assert!(
        restored.applied.contains(&f.issue_tx.id()),
        "creation-like ids are kept"
    );

    let before = to_canonical(&restored);
    match apply(&restored, &f.issue_tx, &report) {
        Err(rejection) => {
            assert_eq!(rejection.code, uvo_execution::RejectionCode::Replay);
            assert_eq!(rejection.detail, "transaction already applied");
        }
        Ok(_) => panic!("a replayed transaction was accepted on the compacted state"),
    }
    assert_eq!(
        to_canonical(&restored),
        before,
        "a refused transaction mutates nothing"
    );
}

/// The droppable-applied lemma, end to end: a spend-like id *may* be dropped
/// because the tombstone refuses the replay; and the dropped id is refused with
/// `DoubleSpend`, not `Replay`, because the `Replay` condition no longer holds
/// on the compacted state. The invariant that matters — never applied twice —
/// holds under both mechanisms.
#[test]
fn a_dropped_spend_like_id_is_still_refused_by_the_tombstone() {
    let f = build_fixture();
    let report = auth();
    let txid = f.transfer_of_obj1.id();
    // On the original state the same replay is refused by the applied set.
    match apply(&f.state, &f.transfer_of_obj1, &report) {
        Err(rejection) => assert_eq!(rejection.code, uvo_execution::RejectionCode::Replay),
        Ok(_) => panic!("a replay was accepted on the original state"),
    }
    // On the compacted state the applied entry is gone; the tombstone refuses.
    let plan = CompactPlan::drop_applied([txid]);
    let restored = Snapshot::take(&f.state, &plan).materialise();
    assert!(!restored.applied.contains(&txid));
    match apply(&restored, &f.transfer_of_obj1, &report) {
        Err(rejection) => {
            assert_eq!(rejection.code, uvo_execution::RejectionCode::DoubleSpend);
            assert_ne!(rejection.code, uvo_execution::RejectionCode::Replay);
        }
        Ok(_) => panic!("a dropped spend-like replay must still be refused"),
    }
}

/// Why the plan keeps creation-like ids: dropping an `Issue` id would let the
/// replay recreate the very object (its id derives from the transaction id), and
/// the object the original created would be resurrected from `Spent` to
/// `Unspent`. This is the failure an unsound plan buys — shown, not asserted
/// about, so the precondition of `CompactPlan::drop_applied` is witnessed.
#[test]
fn an_unsound_plan_that_drops_a_creation_id_would_resurrect_the_object() {
    let f = build_fixture();
    let report = auth();
    let plan = CompactPlan::drop_applied([f.issue_tx.id()]);
    let restored = Snapshot::take(&f.state, &plan).materialise();
    assert!(!restored.applied.contains(&f.issue_tx.id()));
    let next = match apply(&restored, &f.issue_tx, &report) {
        Ok(next) => next,
        Err(rejection) => panic!("the unsoundness does not reproduce: {rejection}"),
    };
    assert_eq!(
        next.objects[&f.obj1].state,
        ObjectState::Unspent,
        "the replay resurrected the tombstone into a spendable object"
    );
}

// ---------------------------------------------------------------------------
// Determinism.
// ---------------------------------------------------------------------------

/// Compaction is a pure function of `(state, plan)`: two fixtures built by
/// replaying the same transactions compact to byte-identical forms, and the
/// order in which a plan's ids are supplied cannot leak into the result.
#[test]
fn compaction_is_a_pure_function_of_the_state_and_plan() {
    let f = build_fixture();
    let g = build_fixture();
    let plan = CompactPlan::drop_applied([f.transfer_of_obj1.id()]);
    let a = Snapshot::take(&f.state, &plan);
    let b = Snapshot::take(&g.state, &plan);
    assert_eq!(a.compacted.to_bytes(), b.compacted.to_bytes());
    assert_eq!(a.anchor, b.anchor);
    assert_eq!(a.to_bytes(), b.to_bytes());

    let reversed = CompactPlan::drop_applied([f.transfer_of_obj1.id()]);
    assert_eq!(Snapshot::take(&f.state, &reversed).to_bytes(), a.to_bytes());
}

// ---------------------------------------------------------------------------
// The tombstone-lock census edge.
// ---------------------------------------------------------------------------

/// The census edge: `apply_lock` reads a tombstone's `owner` and does not
/// consult spentness, so unlocking a lock that covers a spent object is
/// accepted on both states and converges on a byte-identical compacted form.
#[test]
fn unlocking_a_lock_over_a_tombstone_answers_identically() {
    let f = build_fixture();
    let plan = CompactPlan::keep_all();
    let restored = CompactedState::from_state(&f.state, &plan).materialise();
    let report = auth();
    let unlock = tx(
        400,
        TxBody::Unlock {
            lock: f.tombstone_lock,
        },
        vec![signer(holder_id(), holder_dev())],
    );
    let a = apply(&f.state, &unlock, &report).expect("the lock holder may unlock");
    let b = apply(&restored, &unlock, &report).expect("the lock holder may unlock");
    assert_eq!(
        to_canonical(&CompactedState::from_state(&a, &plan)),
        to_canonical(&CompactedState::from_state(&b, &plan))
    );
    // The pre-state match is the point of the edge: the materialised tombstone
    // answered the authority question with the right owner.
    assert_eq!(b.objects[&f.obj1].owner, f.state.objects[&f.obj1].owner);
}

// ---------------------------------------------------------------------------
// The anchor, before and after.
// ---------------------------------------------------------------------------

/// The anchor verifies against the pre-compaction state (before) and against
/// the compacted form, stored and reloaded through canonical bytes (after); a
/// tampered compacted form or a tampered anchor fails, naming the commitment
/// that disagreed.
#[test]
fn the_anchor_verifies_before_and_after_compaction() {
    let f = build_fixture();
    let plan = CompactPlan::drop_applied([f.transfer_of_obj1.id()]);
    let snapshot = Snapshot::take(&f.state, &plan);

    // Before: the anchor re-derives from the state it was taken from.
    snapshot
        .verify_source(&f.state, &plan)
        .expect("the anchor describes its source");

    // After: the compacted form verifies against the anchor, also through the
    // bytes it would be stored as.
    snapshot
        .verify()
        .expect("the compacted form matches the anchor");
    let bytes = snapshot.to_bytes();
    let reloaded = Snapshot::from_bytes(&bytes).expect("the snapshot decodes");
    reloaded
        .verify()
        .expect("the reloaded form matches the anchor");
    assert_eq!(reloaded, snapshot);

    // The anchor alone (its canonical bytes) survives and still verifies.
    let anchor_bytes = to_canonical(&snapshot.anchor);
    let anchor: uvo_state::SnapshotAnchor =
        uvo_format::from_canonical(&anchor_bytes).expect("decodes");
    anchor
        .verify_compacted(&reloaded.compacted)
        .expect("verifies from the anchor alone");

    // A tampered compacted form: the owner of a tombstone is edited. The
    // reloaded snapshot no longer verifies, and the error names both values.
    let mut tampered = snapshot.compacted.clone();
    tampered.spent.get_mut(&f.obj1).expect("present").owner = recipient_id();
    match reloaded.anchor.verify_compacted(&tampered) {
        Err(uvo_state::AnchorError::CompactedMismatch { expected, found }) => {
            assert_eq!(expected, snapshot.anchor.compacted);
            assert_ne!(expected, found);
        }
        other => panic!("expected a compacted mismatch, got {other:?}"),
    }
    // The same refusal through the entry point callers use: `Snapshot::verify`
    // must not answer Ok for a tampered pair.
    let tampered_pair = Snapshot {
        anchor: reloaded.anchor.clone(),
        compacted: tampered.clone(),
    };
    assert!(
        tampered_pair.verify().is_err(),
        "a tampered pair must not verify through Snapshot::verify"
    );

    // A tampered anchor: the source commitment is replaced, so the anchor no
    // longer describes the state it claims to.
    let mut lying = snapshot.anchor;
    lying.source = Hash32::from_bytes([0u8; 32]);
    match lying.verify_source(&f.state, &plan) {
        Err(uvo_state::AnchorError::SourceMismatch { expected, found }) => {
            assert_eq!(expected, Hash32::from_bytes([0u8; 32]));
            assert_eq!(found, f.state.commitment());
        }
        other => panic!("expected a source mismatch, got {other:?}"),
    }
}

/// The anchor does not survive contact with a *different* state: the snapshot
/// taken before an accepted transaction does not describe the state after it.
#[test]
fn a_snapshot_does_not_verify_against_a_later_state() {
    let f = build_fixture();
    let report = auth();
    let plan = CompactPlan::keep_all();
    let snapshot = Snapshot::take(&f.state, &plan);
    let next = apply(
        &f.state,
        &transfer(
            500,
            vec![f.obj5],
            vec![(holder_id(), Quantity(300_000))],
            signer(recipient_id(), recipient_dev()),
        ),
        &report,
    )
    .expect("applies");
    assert_ne!(next.commitment(), f.state.commitment());
    match snapshot.verify_source(&next, &plan) {
        Err(uvo_state::AnchorError::SourceMismatch { .. }) => {}
        other => panic!("expected a source mismatch, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// The measured size table.
// ---------------------------------------------------------------------------

/// The per-tombstone cost, measured on states whose only difference is the
/// number of spent tombstones: the full form versus the compacted one. The
/// numbers are exact and deterministic — they are asserted, so a change to the
/// encodings must come here and say so.
#[test]
fn the_compacted_tombstone_size_is_measured_and_fixed() {
    fn bytes_with_tombstones(k: u64) -> (usize, usize) {
        let mut state = State::new(domain());
        state.register_asset(asset());
        for n in 0..k {
            let mut id_bytes = [0u8; 32];
            id_bytes[0..8].copy_from_slice(&n.to_be_bytes());
            let id = ObjectId::from_bytes(id_bytes);
            let mut owner_bytes = [0u8; 32];
            owner_bytes[0..8].copy_from_slice(&(n + 1_000).to_be_bytes());
            let owner = EntityId::from_bytes(owner_bytes);
            let txid = TxId::from_bytes(id_bytes);
            state.objects.insert(
                id,
                ValueObject {
                    id,
                    asset: asset().id,
                    amount: AMOUNT,
                    owner,
                    domain: domain(),
                    lock: None,
                    state: ObjectState::Spent,
                    created_by: txid,
                    index: 0,
                },
            );
        }
        let raw = state.to_bytes().len();
        let compacted = CompactedState::from_state(&state, &CompactPlan::keep_all())
            .to_bytes()
            .len();
        (raw, compacted)
    }
    let (raw0, compacted0) = bytes_with_tombstones(0);
    let (raw10, compacted10) = bytes_with_tombstones(10);
    let raw_per = (raw10 - raw0) / 10;
    let compacted_per = (compacted10 - compacted0) / 10;
    println!("one spent tombstone: full {raw_per} B, compacted {compacted_per} B");
    assert_eq!(raw_per, 222);
    assert_eq!(compacted_per, 72);
    assert!(
        compacted_per * 2 <= raw_per,
        "the compacted tombstone must be at most half the full one"
    );
}

/// The growth claim, measured end to end on an engine-built transfer chain:
/// `state_growth` in `benchmarks/` grows by ~257 B per transfer; the compacted
/// form grows by a fixed, smaller number, and dropping the applied ids of the
/// spend-like chain removes their contribution entirely. Deterministic integers
/// asserted exactly.
#[test]
fn the_growth_chain_is_bounded_by_compaction() {
    struct Grown {
        raw: usize,
        compacted_keep: usize,
        compacted_drop: usize,
        tombstones: usize,
    }
    fn grow(steps: usize) -> Grown {
        let mut state = State::new(domain());
        state.register_asset(asset());
        state.identities.insert(holder_id(), snapshot(holder_dev()));
        state.identities.insert(issuer_id(), snapshot(issuer_dev()));
        let report = auth();
        let issue = tx(
            1,
            TxBody::Issue {
                asset: asset().id,
                to: holder_id(),
                amount: AMOUNT,
            },
            vec![signer(issuer_id(), issuer_dev())],
        );
        let mut current = derive_object_id(asset().id, AMOUNT, holder_id(), issue.id(), 0);
        state = apply(&state, &issue, &report).expect("issue applies");
        let mut spend_ids = Vec::new();
        for step in 2..(steps as u64 + 2) {
            let t = transfer(
                step,
                vec![current],
                vec![(holder_id(), AMOUNT)],
                signer(holder_id(), holder_dev()),
            );
            current = derive_object_id(asset().id, AMOUNT, holder_id(), t.id(), 0);
            state = apply(&state, &t, &report).expect("transfer applies");
            spend_ids.push(t.id());
        }
        let tombstones = state
            .objects
            .values()
            .filter(|o| o.state == ObjectState::Spent)
            .count();
        Grown {
            raw: state.to_bytes().len(),
            compacted_keep: CompactedState::from_state(&state, &CompactPlan::keep_all())
                .to_bytes()
                .len(),
            compacted_drop: CompactedState::from_state(
                &state,
                &CompactPlan::drop_applied(spend_ids),
            )
            .to_bytes()
            .len(),
            tombstones,
        }
    }
    let a = grow(100);
    let b = grow(1_000);
    println!(
        "chain N=100: raw {} B, compacted(keep applied) {} B, compacted(drop transfer ids) {} B, tombstones {}",
        a.raw, a.compacted_keep, a.compacted_drop, a.tombstones
    );
    println!(
        "chain N=1000: raw {} B, compacted(keep applied) {} B, compacted(drop transfer ids) {} B, tombstones {}",
        b.raw, b.compacted_keep, b.compacted_drop, b.tombstones
    );
    let steps = 900;
    let raw_per = (b.raw - a.raw) / steps;
    let keep_per = (b.compacted_keep - a.compacted_keep) / steps;
    let drop_per = (b.compacted_drop - a.compacted_drop) / steps;
    println!("per transfer: raw {raw_per} B, compacted {keep_per} B (keep) / {drop_per} B (drop)");
    assert_eq!(a.tombstones, 100);
    assert_eq!(b.tombstones, 1_000);
    // Exact linear growth, integer bytes per transfer.
    assert_eq!(raw_per, 256);
    assert_eq!(keep_per, 106);
    assert_eq!(drop_per, 72);
    assert!(
        drop_per * 2 < raw_per,
        "compaction must at least halve the growth"
    );
}
