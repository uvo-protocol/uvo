//! Behaviour tests for `uvo-escrow`: each test drives a real escrow through
//! [`uvo_execution::apply`] and fails if the rule it names breaks.

use uvo_escrow::{Escrow, EscrowError, EscrowStatus, Params};
use uvo_execution::{apply, AuthReport, RejectionCode};
use uvo_state::{IdentitySnapshot, State};
use uvo_transaction::{Output, SignerRef, Transaction, TxBody};
use uvo_types::{
    AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, ObjectId, Quantity, TxId,
};
use uvo_value::{derive_object_id, AssetClass, ObjectState};

const DOMAIN_BYTE: u8 = 9;

fn eid(n: u8) -> EntityId {
    EntityId::from_bytes([n; 32])
}
fn did(n: u8) -> DeviceId {
    DeviceId::from_bytes([100 + n; 32])
}
fn domain() -> DomainId {
    DomainId::from_bytes([DOMAIN_BYTE; 32])
}
fn chain() -> ChainId {
    ChainId::from_bytes([1u8; 32])
}
fn asset() -> AssetClassId {
    AssetClass::new("TEST", 0, Some(eid(1)), domain()).id
}
fn signer(n: u8) -> SignerRef {
    SignerRef {
        identity: eid(n),
        device: did(n),
    }
}

/// A test world: a state with registered identities, the issued class `TEST`,
/// and helpers to issue and to submit transactions through the engine.
struct Ctx {
    state: State,
    nonce: u64,
}

impl Ctx {
    fn new() -> Ctx {
        let mut state = State::new(domain());
        for n in 1..=6u8 {
            state.identities.insert(
                eid(n),
                IdentitySnapshot {
                    root: Hash32::from_bytes([n; 32]),
                    devices: vec![did(n)],
                    epoch: 0,
                },
            );
        }
        state.register_asset(AssetClass::new("TEST", 0, Some(eid(1)), domain()));
        Ctx { state, nonce: 100 }
    }

    /// Issue `amount` to identity `to` (issuer is `eid(1)`) and return the
    /// created object's id.
    fn issue(&mut self, to: u8, amount: u128) -> ObjectId {
        let tx = Transaction {
            domain: domain(),
            chain: chain(),
            timestamp: 0,
            nonce: self.next_nonce(),
            body: TxBody::Issue {
                asset: asset(),
                to: eid(to),
                amount: Quantity::new(amount),
            },
            signers: vec![signer(1)],
        };
        let id = self.submit_one(&tx);
        derive_object_id(asset(), Quantity::new(amount), eid(to), id, 0)
    }

    fn next_nonce(&mut self) -> u64 {
        self.nonce += 1;
        self.nonce
    }

    /// Apply one transaction, asserting the engine accepts it.
    fn submit_one(&mut self, tx: &Transaction) -> TxId {
        let report = auth_for(&tx.signers);
        let next = apply(&self.state, tx, &report).expect("the leg must be accepted");
        self.state = next;
        tx.id()
    }

    /// Apply an ordered list of transactions, asserting each is accepted.
    fn submit(&mut self, txs: &[Transaction]) -> Vec<TxId> {
        txs.iter().map(|tx| self.submit_one(tx)).collect()
    }

    /// Build a fresh transaction not part of any plan (used for the negative
    /// spend cases), with an explicit nonce.
    fn raw(&mut self, body: TxBody, signers: Vec<SignerRef>) -> Transaction {
        Transaction {
            domain: domain(),
            chain: chain(),
            timestamp: 10,
            nonce: self.next_nonce(),
            body,
            signers,
        }
    }

    fn params(&self, object: ObjectId, nonce: u64, opens_at: u64, deadline: u64) -> Params {
        Params {
            payer: eid(2),
            payee: eid(3),
            arbiter: eid(4),
            payer_device: did(2),
            payee_device: did(3),
            arbiter_device: did(4),
            object,
            chain: chain(),
            nonce,
            opens_at,
            deadline,
        }
    }
}

fn auth_for(signers: &[SignerRef]) -> AuthReport {
    let mut report = AuthReport::new();
    for signer in signers {
        report.mark_verified(signer.identity, signer.device);
    }
    report
}

/// Open an escrow over a fresh 1000-object owned by the payer and apply it.
fn open_escrow(ctx: &mut Ctx) -> (Escrow, ObjectId) {
    let object = ctx.issue(2, 1000);
    let plan = Escrow::open(&ctx.state, ctx.params(object, 1, 0, 100)).expect("open succeeds");
    ctx.submit(plan.transactions());
    (plan.escrow().clone(), object)
}

#[test]
fn the_arbiter_releases_to_the_payee_before_the_deadline() {
    let mut ctx = Ctx::new();
    let (escrow, object) = open_escrow(&mut ctx);
    assert_eq!(escrow.status(&ctx.state), EscrowStatus::Open);

    let plan = escrow
        .release(&ctx.state, eid(4), 50)
        .expect("the arbiter may release before the deadline");
    assert_eq!(plan.transition(), uvo_escrow::Transition::Release);
    ctx.submit(plan.transactions());

    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(1000));
    assert_eq!(ctx.state.balance_of(eid(2), asset()), Quantity::ZERO);
    assert_eq!(
        ctx.state.objects.get(&object).expect("object exists").state,
        ObjectState::Spent
    );
    assert_eq!(escrow.status(&ctx.state), EscrowStatus::Closed);
}

#[test]
fn the_arbiter_refunds_the_payer_before_the_deadline() {
    let mut ctx = Ctx::new();
    let (escrow, object) = open_escrow(&mut ctx);

    let plan = escrow
        .refund(&ctx.state, eid(4), 50)
        .expect("the arbiter may refund before the deadline");
    assert_eq!(plan.transition(), uvo_escrow::Transition::Refund);
    ctx.submit(plan.transactions());

    let held = ctx.state.objects.get(&object).expect("object exists");
    assert_eq!(held.state, ObjectState::Unspent);
    assert_eq!(held.owner, eid(2));
    assert!(held.lock.is_none(), "the hold is released on a refund");
    assert_eq!(ctx.state.balance_of(eid(2), asset()), Quantity::new(1000));
    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::ZERO);
    assert_eq!(escrow.status(&ctx.state), EscrowStatus::Closed);
}

#[test]
fn after_the_deadline_only_the_payee_can_claim() {
    let mut ctx = Ctx::new();
    let (escrow, _object) = open_escrow(&mut ctx);

    // Before the deadline the payee may not claim.
    assert!(matches!(
        escrow.claim(&ctx.state, 50).unwrap_err(),
        EscrowError::NotYetExpired { .. }
    ));

    // At and after the deadline the arbiter may not release.
    assert!(matches!(
        escrow.release(&ctx.state, eid(4), 100).unwrap_err(),
        EscrowError::EscrowExpired { .. }
    ));

    // Only the payee may claim, and it does.
    let plan = escrow
        .claim(&ctx.state, 100)
        .expect("the payee may claim at the deadline");
    assert_eq!(plan.transition(), uvo_escrow::Transition::Claim);
    ctx.submit(plan.transactions());

    assert_eq!(ctx.state.balance_of(eid(3), asset()), Quantity::new(1000));
    assert_eq!(ctx.state.balance_of(eid(2), asset()), Quantity::ZERO);
}

#[test]
fn a_closed_escrow_can_never_reopen() {
    let mut ctx = Ctx::new();
    let (escrow, object) = open_escrow(&mut ctx);

    // A refund closes the escrow but leaves the object with the payer, so a
    // re-open reaches the escrow-identity guard rather than an object check.
    let plan = escrow.refund(&ctx.state, eid(4), 50).expect("refund");
    ctx.submit(plan.transactions());
    assert_eq!(escrow.status(&ctx.state), EscrowStatus::Closed);

    // Every transition on the closed escrow is refused.
    assert!(matches!(
        escrow.release(&ctx.state, eid(4), 50).unwrap_err(),
        EscrowError::EscrowClosed(_)
    ));
    assert!(matches!(
        escrow.refund(&ctx.state, eid(4), 50).unwrap_err(),
        EscrowError::EscrowClosed(_)
    ));
    assert!(matches!(
        escrow.claim(&ctx.state, 200).unwrap_err(),
        EscrowError::EscrowClosed(_)
    ));
    assert!(matches!(
        escrow.expire(&ctx.state, 200).unwrap_err(),
        EscrowError::EscrowClosed(_)
    ));

    // Reopening the same escrow is refused: its identity is already bound.
    assert!(matches!(
        Escrow::open(&ctx.state, ctx.params(object, 1, 0, 100)).unwrap_err(),
        EscrowError::EscrowClosed(_)
    ));

    // A released escrow's object is spent, so a reopening attempt is refused on
    // the object rather than on the identity.
    let other = ctx.issue(2, 500);
    let released = Escrow::open(&ctx.state, ctx.params(other, 7, 0, 100)).expect("open");
    ctx.submit(released.transactions());
    ctx.submit(
        released
            .escrow()
            .release(&ctx.state, eid(4), 50)
            .expect("release")
            .transactions(),
    );
    assert!(matches!(
        Escrow::open(&ctx.state, ctx.params(other, 7, 0, 100)).unwrap_err(),
        EscrowError::ObjectUnavailable(_)
    ));
}

#[test]
fn the_held_object_cannot_be_spent_by_either_party() {
    let mut ctx = Ctx::new();
    let (_escrow, object) = open_escrow(&mut ctx);

    // The payer tries to spend its own held object.
    let by_payer = ctx.raw(
        TxBody::Transfer {
            inputs: vec![object],
            outputs: vec![Output {
                to: eid(5),
                amount: Quantity::new(1000),
            }],
            memo: None,
        },
        vec![signer(2)],
    );
    let report = auth_for(&by_payer.signers);
    assert_eq!(
        apply(&ctx.state, &by_payer, &report).unwrap_err().code,
        RejectionCode::ObjectLocked
    );

    // The payee tries to spend it too.
    let by_payee = ctx.raw(
        TxBody::Transfer {
            inputs: vec![object],
            outputs: vec![Output {
                to: eid(3),
                amount: Quantity::new(1000),
            }],
            memo: None,
        },
        vec![signer(3)],
    );
    let report = auth_for(&by_payee.signers);
    assert_eq!(
        apply(&ctx.state, &by_payee, &report).unwrap_err().code,
        RejectionCode::ObjectLocked
    );

    // A second escrow over the same object is refused: it is already held.
    assert!(matches!(
        Escrow::open(&ctx.state, ctx.params(object, 2, 0, 100)).unwrap_err(),
        EscrowError::EscrowHeld(_)
    ));
}

#[test]
fn a_plan_whose_leg_would_be_refused_is_not_produced() {
    let mut ctx = Ctx::new();
    let (escrow, object) = open_escrow(&mut ctx);

    // The payer revokes the release mandate: the transfer leg of a release
    // would now be refused with NoAuthority.
    let revoke = ctx.raw(
        TxBody::RevokeMandate {
            mandate: escrow.mandate(),
            reason: Some("test".to_owned()),
        },
        vec![signer(2)],
    );
    ctx.submit_one(&revoke);

    // No release plan is produced (INV-06 atomicity): the second leg would be
    // refused, so the whole plan is refused rather than emitted partially.
    match escrow.release(&ctx.state, eid(4), 50).unwrap_err() {
        EscrowError::PlanRefused { code, .. } => {
            assert_eq!(code, RejectionCode::NoAuthority)
        }
        other => panic!("expected PlanRefused, got {other:?}"),
    }

    // Nothing was applied: the escrow is still open and the object unspent.
    assert_eq!(escrow.status(&ctx.state), EscrowStatus::Open);
    assert_eq!(
        ctx.state.objects.get(&object).expect("object exists").state,
        ObjectState::Unspent
    );
}

#[test]
fn the_protocol_is_deterministic() {
    // Two independent runs over identical inputs produce identical states and
    // identical transaction ids.
    let mut a = Ctx::new();
    let object_a = a.issue(2, 1000);
    let open_a = Escrow::open(&a.state, a.params(object_a, 1, 0, 100)).expect("open");

    let mut b = Ctx::new();
    let object_b = b.issue(2, 1000);
    let open_b = Escrow::open(&b.state, b.params(object_b, 1, 0, 100)).expect("open");

    assert_eq!(open_a.escrow().id(), open_b.escrow().id());
    assert_eq!(a.state.commitment(), b.state.commitment());

    let ids_a: Vec<_> = open_a.transactions().iter().map(|tx| tx.id()).collect();
    let ids_b: Vec<_> = open_b.transactions().iter().map(|tx| tx.id()).collect();
    assert_eq!(ids_a, ids_b);

    a.submit(open_a.transactions());
    b.submit(open_b.transactions());
    assert_eq!(a.state.commitment(), b.state.commitment());

    let escrow_a = open_a.escrow().clone();
    let escrow_b = open_b.escrow().clone();
    let rel_a: Vec<_> = escrow_a
        .release(&a.state, eid(4), 50)
        .expect("release")
        .transactions()
        .iter()
        .map(|tx| tx.id())
        .collect();
    let rel_b: Vec<_> = escrow_b
        .release(&b.state, eid(4), 50)
        .expect("release")
        .transactions()
        .iter()
        .map(|tx| tx.id())
        .collect();
    assert_eq!(rel_a, rel_b);
}

// The tests below pin behaviour the suite above reached through the protocol but
// never READ: an identifier's rendering, the parameters an escrow reports, the
// message of each error, the boundary of the expiry comparison, the pairwise
// distinctness rule, the status guards and the two `Plan` accessors. Each one
// was added because a mutant in that line survived the suite above.

#[test]
fn an_escrow_id_renders_as_its_lower_case_hex() {
    let mut ctx = Ctx::new();
    let (escrow, _object) = open_escrow(&mut ctx);
    let id = escrow.id();

    let expected: String = id.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        id.to_hex(),
        expected,
        "to_hex is exactly the lower-case hex"
    );
    assert_eq!(id.to_hex().len(), 64, "a hash renders as 64 hex characters");
    assert_eq!(id.to_string(), expected, "Display is the hex form");
    assert_eq!(
        format!("{id:?}"),
        format!("EscrowId({})", &expected[..16]),
        "Debug is the abbreviated hex form"
    );
}

#[test]
fn the_escrow_reports_the_parameters_it_opened_with() {
    let mut ctx = Ctx::new();
    let object = ctx.issue(2, 1000);
    // A non-zero opening tick, so a getter that returns a constant cannot pass.
    let plan = Escrow::open(&ctx.state, ctx.params(object, 1, 5, 100)).expect("open");
    let escrow = plan.escrow();

    assert_eq!(escrow.object(), object);
    assert_eq!(escrow.payer(), eid(2));
    assert_eq!(escrow.payee(), eid(3));
    assert_eq!(escrow.arbiter(), eid(4));
    assert_eq!(
        escrow.opened_at(),
        5,
        "the opening tick is the one asked for"
    );
    assert_eq!(escrow.deadline(), 100, "the deadline is the one asked for");
}

#[test]
fn escrow_error_messages_are_stable() {
    assert_eq!(
        EscrowError::PartiesNotDistinct.to_string(),
        "the payer, payee and arbiter must be distinct identities"
    );
    assert_eq!(
        EscrowError::ZeroAmount.to_string(),
        "an escrow must hold a positive amount"
    );
    let object = ObjectId::from_bytes([7u8; 32]);
    assert_eq!(
        EscrowError::EscrowHeld(object).to_string(),
        format!("object {object} is already held by an active escrow")
    );
    assert_eq!(
        EscrowError::NotArbiter(eid(4)).to_string(),
        format!("{} is not the arbiter of this escrow", eid(4))
    );
}

#[test]
fn expire_is_allowed_at_the_deadline_and_refused_before_it() {
    let mut ctx = Ctx::new();
    let (escrow, object) = open_escrow(&mut ctx);

    // One tick before the deadline the escrow has not expired yet.
    match escrow.expire(&ctx.state, 99).unwrap_err() {
        EscrowError::NotYetExpired { deadline, at } => {
            assert_eq!((deadline, at), (100, 99), "the refusal names the boundary");
        }
        other => panic!("expected NotYetExpired, got {other:?}"),
    }

    // At the deadline it expires, permissionless, and the object goes home.
    let plan = escrow
        .expire(&ctx.state, 100)
        .expect("an unclaimed escrow expires at its deadline");
    assert_eq!(plan.transition(), uvo_escrow::Transition::Expire);
    ctx.submit(plan.transactions());

    let returned = ctx.state.objects.get(&object).expect("object exists");
    assert_eq!(
        returned.owner,
        eid(2),
        "an expiry returns the object to the payer"
    );
    assert_eq!(returned.state, ObjectState::Unspent);
    assert!(returned.lock.is_none(), "the hold is released on an expiry");
    assert_eq!(escrow.status(&ctx.state), EscrowStatus::Closed);
}

#[test]
fn the_three_parties_must_be_pairwise_distinct() {
    let mut ctx = Ctx::new();
    let object = ctx.issue(2, 1000);

    // Each case makes exactly ONE pair coincide, so a check that compares only
    // some of the three pairs is caught.
    let mut payer_is_payee = ctx.params(object, 1, 0, 100);
    payer_is_payee.payee = eid(2);
    payer_is_payee.payee_device = did(2);
    assert!(matches!(
        Escrow::open(&ctx.state, payer_is_payee).unwrap_err(),
        EscrowError::PartiesNotDistinct
    ));

    let mut payer_is_arbiter = ctx.params(object, 1, 0, 100);
    payer_is_arbiter.arbiter = eid(2);
    payer_is_arbiter.arbiter_device = did(2);
    assert!(matches!(
        Escrow::open(&ctx.state, payer_is_arbiter).unwrap_err(),
        EscrowError::PartiesNotDistinct
    ));

    let mut payee_is_arbiter = ctx.params(object, 1, 0, 100);
    payee_is_arbiter.arbiter = eid(3);
    payee_is_arbiter.arbiter_device = did(3);
    assert!(matches!(
        Escrow::open(&ctx.state, payee_is_arbiter).unwrap_err(),
        EscrowError::PartiesNotDistinct
    ));
}

#[test]
fn the_status_is_read_from_the_state_and_never_assumed() {
    let mut ctx = Ctx::new();
    let (escrow, object) = open_escrow(&mut ctx);
    assert_eq!(escrow.status(&ctx.state), EscrowStatus::Open);

    // The object changes hands under the escrow.
    let mut probe = ctx.state.clone();
    probe.objects.get_mut(&object).expect("object exists").owner = eid(5);
    assert_eq!(escrow.status(&probe), EscrowStatus::Closed);

    // The object is no longer unspent.
    let mut probe = ctx.state.clone();
    probe.objects.get_mut(&object).expect("object exists").state = ObjectState::Spent;
    assert_eq!(escrow.status(&probe), EscrowStatus::Closed);

    // The object lost its hold even though the escrow still names one.
    let mut probe = ctx.state.clone();
    probe.objects.get_mut(&object).expect("object exists").lock = None;
    assert_eq!(escrow.status(&probe), EscrowStatus::Closed);

    // The lock entry is gone from the state although the object still names it.
    let mut probe = ctx.state.clone();
    probe.locks.remove(&escrow.lock());
    assert_eq!(escrow.status(&probe), EscrowStatus::Closed);
}

#[test]
fn submit_returns_every_leg_and_verify_refuses_a_drifted_state() {
    let mut ctx = Ctx::new();
    let (escrow, _object) = open_escrow(&mut ctx);

    let plan = escrow.release(&ctx.state, eid(4), 50).expect("release");
    assert_eq!(
        plan.transactions().len(),
        2,
        "a release unlocks, then transfers"
    );
    let legs = plan.submit(&ctx.state).expect("the plan re-verifies");
    let ids: Vec<_> = legs.iter().map(|tx| tx.id()).collect();
    let planned: Vec<_> = plan.transactions().iter().map(|tx| tx.id()).collect();
    assert_eq!(ids, planned, "submit returns every leg, in order");

    // An open plan verifies against the state it was built for, and stops
    // verifying once that state has moved on.
    let mut other = Ctx::new();
    let object = other.issue(2, 1000);
    let open = Escrow::open(&other.state, other.params(object, 1, 0, 100)).expect("open");
    assert!(open.verify(&other.state).is_ok());
    other.submit(open.transactions());
    assert!(
        open.verify(&other.state).is_err(),
        "a plan is not valid against the state it already produced"
    );
}
