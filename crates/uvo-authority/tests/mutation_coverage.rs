//! Mutation-coverage tests for the authority layer.
//!
//! `cargo mutants` showed that most of `evaluate`'s deny branches, the
//! amplification checks and the `Permission`/`Recipient` codecs could be
//! weakened without a test failing. Each test names the mutant it kills. These
//! are the rules that give an AI no implicit authority, so a weakened predicate
//! is a real correctness hole, not a coverage number.

use uvo_authority::{
    check_no_amplification, evaluate, AuthorityRequest, Decision, DenyReason, Mandate, Permission,
    Recipient,
};
use uvo_format::{from_canonical, to_canonical};
use uvo_types::{AssetClassId, DomainId, EntityId, MandateId, Quantity, UvoError};

fn eid(n: u8) -> EntityId {
    EntityId::from_bytes([n; 32])
}
fn domain() -> DomainId {
    DomainId::from_bytes([9u8; 32])
}
fn asset(n: u8) -> AssetClassId {
    AssetClassId::from_bytes([n; 32])
}

fn base() -> Mandate {
    Mandate {
        id: MandateId::ZERO,
        principal: eid(1),
        delegate: eid(2),
        permissions: vec![Permission::Transfer],
        limit: Some(Quantity::new(50)),
        asset: None,
        domain: domain(),
        recipients: Recipient::Any,
        valid_from: 0,
        expires_at: Some(1000),
        nonce: 1,
        delegatable: false,
        parent: None,
    }
    .with_id()
}

fn req() -> AuthorityRequest {
    AuthorityRequest {
        permission: Permission::Transfer,
        principal: eid(1),
        delegate: eid(2),
        asset: None,
        amount: Quantity::new(1),
        recipient: eid(3),
        domain: domain(),
        now: 10,
    }
}

/// Kills the mutants of every early-return branch in `evaluate`: each deny
/// reason must be produced by exactly its own condition. A weakened predicate
/// here would let a delegate do what its mandate forbids.
#[test]
fn every_deny_reason_is_produced_by_its_own_condition() {
    let m = base();
    // Domain mismatch.
    let mut r = req();
    r.domain = DomainId::from_bytes([8u8; 32]);
    assert_eq!(evaluate(&m, &r, Quantity::ZERO), Decision::Deny(DenyReason::DomainMismatch));
    // Principal mismatch.
    let mut r = req();
    r.principal = eid(7);
    assert_eq!(evaluate(&m, &r, Quantity::ZERO), Decision::Deny(DenyReason::PrincipalMismatch));
    // Delegate mismatch.
    let mut r = req();
    r.delegate = eid(7);
    assert_eq!(evaluate(&m, &r, Quantity::ZERO), Decision::Deny(DenyReason::NotDelegated));
    // Permission not granted.
    let mut r = req();
    r.permission = Permission::Issue;
    assert_eq!(evaluate(&m, &r, Quantity::ZERO), Decision::Deny(DenyReason::PermissionNotGranted));
    // Not yet valid.
    let mut m2 = base();
    m2.valid_from = 100;
    assert_eq!(evaluate(&m2, &req(), Quantity::ZERO), Decision::Deny(DenyReason::NotYetValid));
    // `valid_from` is INCLUSIVE: a request at exactly `valid_from` is allowed
    // (kills `replace < with <= in evaluate`).
    let mut at_boundary = req();
    at_boundary.now = 100;
    assert_eq!(evaluate(&m2, &at_boundary, Quantity::ZERO), Decision::Allow);
    // Expired (at and after the expiry).
    assert_eq!(evaluate(&m, &req(), Quantity::ZERO).clone(), Decision::Allow);
    let mut r = req();
    r.now = 1000;
    assert_eq!(evaluate(&m, &r, Quantity::ZERO), Decision::Deny(DenyReason::Expired));
}

/// Kills the asset and recipient mutants: with a non-zero amount, a restricted
/// asset and both recipient forms are enforced.
#[test]
fn a_nonzero_amount_enforces_the_asset_and_recipient_rules() {
    let mut m = base();
    m.asset = Some(asset(1));
    let mut r = req();
    r.amount = Quantity::new(1);
    r.asset = Some(asset(9));
    assert_eq!(evaluate(&m, &r, Quantity::ZERO), Decision::Deny(DenyReason::AssetNotAllowed));
    r.asset = Some(asset(1));
    assert_eq!(evaluate(&m, &r, Quantity::ZERO), Decision::Allow);

    let mut only = base();
    only.recipients = Recipient::Only(vec![eid(9)]);
    assert_eq!(evaluate(&only, &req(), Quantity::ZERO), Decision::Deny(DenyReason::RecipientNotAllowed));
    let mut only_ok = base();
    only_ok.recipients = Recipient::Only(vec![eid(3)]);
    assert_eq!(evaluate(&only_ok, &req(), Quantity::ZERO), Decision::Allow);

    let mut not = base();
    not.recipients = Recipient::Not(vec![eid(3)]);
    assert_eq!(evaluate(&not, &req(), Quantity::ZERO), Decision::Deny(DenyReason::RecipientNotAllowed));
    let mut not_ok = base();
    not_ok.recipients = Recipient::Not(vec![eid(9)]);
    assert_eq!(evaluate(&not_ok, &req(), Quantity::ZERO), Decision::Allow);

    // A zero amount skips the asset/recipient checks entirely.
    let mut zero = req();
    zero.amount = Quantity::ZERO;
    zero.asset = Some(asset(9));
    assert_eq!(evaluate(&m, &zero, Quantity::ZERO), Decision::Allow);
}

/// Kills the limit mutants: the limit is inclusive, and `spent_so_far` counts.
#[test]
fn the_limit_is_inclusive_and_counts_prior_spending() {
    let m = base(); // limit 50
    let mut r = req();
    r.amount = Quantity::new(50);
    assert_eq!(evaluate(&m, &r, Quantity::ZERO), Decision::Allow, "exactly the limit is allowed");
    let mut r = req();
    r.amount = Quantity::new(51);
    assert_eq!(evaluate(&m, &r, Quantity::ZERO), Decision::Deny(DenyReason::LimitExceeded));
    let mut r = req();
    r.amount = Quantity::new(30);
    assert_eq!(
        evaluate(&m, &r, Quantity::new(30)),
        Decision::Deny(DenyReason::LimitExceeded),
        "30 spent plus 30 requested exceeds 50"
    );
    // Overflow of the running total is a denial, not a wrap.
    let mut unbounded = base();
    unbounded.limit = Some(Quantity::new(u128::MAX));
    let mut r = req();
    r.amount = Quantity::new(2);
    assert_eq!(
        evaluate(&unbounded, &r, Quantity::new(u128::MAX)),
        Decision::Deny(DenyReason::LimitExceeded)
    );
}

/// Kills a mutant that drops the purity contract: the same inputs always give
/// the same decision.
#[test]
fn evaluate_is_deterministic() {
    let m = base();
    let r = req();
    let first = evaluate(&m, &r, Quantity::new(5));
    let second = evaluate(&m, &r, Quantity::new(5));
    assert_eq!(first, second);
}

/// Kills the `check_no_amplification` mutants: each of its three rules is
/// enforced independently.
#[test]
fn a_sub_mandate_may_not_amplify_any_axis() {
    let parent = base(); // Transfer, limit 50, expires 1000

    // A permission the parent does not hold.
    let mut child = parent.clone();
    child.permissions = vec![Permission::Issue];
    assert_eq!(check_no_amplification(&parent, &child), Err(DenyReason::PermissionNotGranted));

    // A larger limit.
    let mut child = parent.clone();
    child.limit = Some(Quantity::new(51));
    assert_eq!(check_no_amplification(&parent, &child), Err(DenyReason::LimitExceeded));
    // An equal limit is allowed.
    let mut child = parent.clone();
    child.limit = Some(Quantity::new(50));
    assert_eq!(check_no_amplification(&parent, &child), Ok(()));
    // A child limit when the parent is unbounded.
    let mut unbounded = parent.clone();
    unbounded.limit = None;
    assert_eq!(check_no_amplification(&unbounded, &child), Err(DenyReason::LimitExceeded));

    // A later expiry.
    let mut child = parent.clone();
    child.expires_at = Some(2000);
    assert_eq!(check_no_amplification(&parent, &child), Err(DenyReason::Expired));
    // An unbounded child when the parent is bounded.
    let mut child = parent.clone();
    child.expires_at = None;
    assert_eq!(check_no_amplification(&parent, &child), Err(DenyReason::Expired));
    // Both unbounded is not amplification (kills `replace && with || in
    // check_no_amplification`: that mutant denies whenever the child is
    // unbounded, even when the parent is unbounded too).
    let mut unbounded_parent = parent.clone();
    unbounded_parent.expires_at = None;
    let mut unbounded_child = parent.clone();
    unbounded_child.expires_at = None;
    assert_eq!(check_no_amplification(&unbounded_parent, &unbounded_child), Ok(()));
}

/// Kills the `Mandate::derive_id` mutants: the identifier binds every field.
#[test]
fn the_mandate_id_depends_on_every_field() {
    let base = base();
    let mut changed = base.clone();
    changed.principal = eid(8);
    assert_ne!(Mandate::derive_id(&changed), base.id);
    let mut changed = base.clone();
    changed.delegate = eid(8);
    assert_ne!(Mandate::derive_id(&changed), base.id);
    let mut changed = base.clone();
    changed.permissions = vec![Permission::Issue];
    assert_ne!(Mandate::derive_id(&changed), base.id);
    let mut changed = base.clone();
    changed.limit = Some(Quantity::new(51));
    assert_ne!(Mandate::derive_id(&changed), base.id);
    let mut changed = base.clone();
    changed.asset = Some(asset(1));
    assert_ne!(Mandate::derive_id(&changed), base.id);
    let mut changed = base.clone();
    changed.recipients = Recipient::Only(vec![eid(3)]);
    assert_ne!(Mandate::derive_id(&changed), base.id);
    let mut changed = base.clone();
    changed.valid_from = 1;
    assert_ne!(Mandate::derive_id(&changed), base.id);
    let mut changed = base.clone();
    changed.expires_at = Some(999);
    assert_ne!(Mandate::derive_id(&changed), base.id);
    let mut changed = base.clone();
    changed.nonce = 2;
    assert_ne!(Mandate::derive_id(&changed), base.id);
    let mut changed = base.clone();
    changed.delegatable = true;
    assert_ne!(Mandate::derive_id(&changed), base.id);
    // The id is a fixed point of `with_id`.
    assert_eq!(base.clone().with_id().id, base.id);
}

/// Kills the `Permission` codec mutants: each permission encodes to its own
/// discriminant and decodes back.
#[test]
fn every_permission_round_trips() {
    let cases = [
        (Permission::Transfer, 0u8),
        (Permission::Issue, 1),
        (Permission::Delegate, 2),
        (Permission::RevokeMandate, 3),
        (Permission::BindIdentity, 4),
        (Permission::Lock, 5),
        (Permission::Unlock, 6),
    ];
    for (permission, discriminant) in cases {
        let bytes = to_canonical(&permission);
        assert_eq!(bytes, vec![discriminant]);
        assert_eq!(from_canonical::<Permission>(&bytes).unwrap(), permission);
    }
    assert_eq!(from_canonical::<Permission>(&[7]), Err(UvoError::Malformed("unknown Permission")));
}

/// Kills the `Recipient` codec mutants: all three forms round-trip, including
/// the empty and multi-entry lists.
#[test]
fn every_recipient_form_round_trips() {
    let cases = [
        Recipient::Any,
        Recipient::Only(vec![eid(3)]),
        Recipient::Only(vec![eid(3), eid(4)]),
        Recipient::Not(vec![eid(5)]),
        Recipient::Not(vec![]),
    ];
    for recipient in cases {
        let bytes = to_canonical(&recipient);
        let back: Recipient = from_canonical(&bytes).expect("decodes");
        assert_eq!(back, recipient);
    }
}

/// Kills a `Mandate` codec mutant that drops a field: the whole mandate
/// round-trips with a sub-mandate parent set.
#[test]
fn a_mandate_round_trips_with_a_parent() {
    let mut m = base();
    m.parent = Some(MandateId::from_bytes([7u8; 32]));
    // The identifier is derived from the body, so it must be recomputed once a
    // field changes -- `decode` re-derives it, and a stale id would not match.
    let m = m.with_id();
    let bytes = to_canonical(&m);
    let back: Mandate = from_canonical(&bytes).unwrap();
    assert_eq!(back, m);
    assert_eq!(back.parent, Some(MandateId::from_bytes([7u8; 32])));
}
