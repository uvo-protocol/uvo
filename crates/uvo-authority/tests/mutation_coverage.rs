//! Mutation-coverage tests for the authority layer.
//!
//! `cargo mutants` showed that most of `evaluate`'s deny branches, the
//! amplification checks and the `Permission`/`Recipient` codecs could be
//! weakened without a test failing. Each test names the mutant it kills. These
//! are the rules that give an AI no implicit authority, so a weakened predicate
//! is a real correctness hole, not a coverage number.

use uvo_authority::{
    check_no_amplification, evaluate, verify_delegation_chain, verify_delegation_chain_bounded,
    verify_delegation_chain_unsigned, verify_delegation_chain_unsigned_bounded, AuthorityRequest,
    ChainDeny, Decision, DenyReason, Mandate, Permission, Recipient, SignedMandate,
    MAX_MANDATE_CHAIN_DEPTH,
};
use uvo_crypto::Signature;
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
    assert_eq!(
        evaluate(&m, &r, Quantity::ZERO),
        Decision::Deny(DenyReason::DomainMismatch)
    );
    // Principal mismatch.
    let mut r = req();
    r.principal = eid(7);
    assert_eq!(
        evaluate(&m, &r, Quantity::ZERO),
        Decision::Deny(DenyReason::PrincipalMismatch)
    );
    // Delegate mismatch.
    let mut r = req();
    r.delegate = eid(7);
    assert_eq!(
        evaluate(&m, &r, Quantity::ZERO),
        Decision::Deny(DenyReason::NotDelegated)
    );
    // Permission not granted.
    let mut r = req();
    r.permission = Permission::Issue;
    assert_eq!(
        evaluate(&m, &r, Quantity::ZERO),
        Decision::Deny(DenyReason::PermissionNotGranted)
    );
    // Not yet valid.
    let mut m2 = base();
    m2.valid_from = 100;
    assert_eq!(
        evaluate(&m2, &req(), Quantity::ZERO),
        Decision::Deny(DenyReason::NotYetValid)
    );
    // `valid_from` is INCLUSIVE: a request at exactly `valid_from` is allowed
    // (kills `replace < with <= in evaluate`).
    let mut at_boundary = req();
    at_boundary.now = 100;
    assert_eq!(evaluate(&m2, &at_boundary, Quantity::ZERO), Decision::Allow);
    // Expired (at and after the expiry).
    assert_eq!(
        evaluate(&m, &req(), Quantity::ZERO).clone(),
        Decision::Allow
    );
    let mut r = req();
    r.now = 1000;
    assert_eq!(
        evaluate(&m, &r, Quantity::ZERO),
        Decision::Deny(DenyReason::Expired)
    );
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
    assert_eq!(
        evaluate(&m, &r, Quantity::ZERO),
        Decision::Deny(DenyReason::AssetNotAllowed)
    );
    r.asset = Some(asset(1));
    assert_eq!(evaluate(&m, &r, Quantity::ZERO), Decision::Allow);

    let mut only = base();
    only.recipients = Recipient::Only(vec![eid(9)]);
    assert_eq!(
        evaluate(&only, &req(), Quantity::ZERO),
        Decision::Deny(DenyReason::RecipientNotAllowed)
    );
    let mut only_ok = base();
    only_ok.recipients = Recipient::Only(vec![eid(3)]);
    assert_eq!(evaluate(&only_ok, &req(), Quantity::ZERO), Decision::Allow);

    let mut not = base();
    not.recipients = Recipient::Not(vec![eid(3)]);
    assert_eq!(
        evaluate(&not, &req(), Quantity::ZERO),
        Decision::Deny(DenyReason::RecipientNotAllowed)
    );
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
    assert_eq!(
        evaluate(&m, &r, Quantity::ZERO),
        Decision::Allow,
        "exactly the limit is allowed"
    );
    let mut r = req();
    r.amount = Quantity::new(51);
    assert_eq!(
        evaluate(&m, &r, Quantity::ZERO),
        Decision::Deny(DenyReason::LimitExceeded)
    );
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
    assert_eq!(
        check_no_amplification(&parent, &child),
        Err(DenyReason::PermissionNotGranted)
    );

    // A larger limit.
    let mut child = parent.clone();
    child.limit = Some(Quantity::new(51));
    assert_eq!(
        check_no_amplification(&parent, &child),
        Err(DenyReason::LimitExceeded)
    );
    // An equal limit is allowed.
    let mut child = parent.clone();
    child.limit = Some(Quantity::new(50));
    assert_eq!(check_no_amplification(&parent, &child), Ok(()));
    // A child limit when the parent is unbounded.
    let mut unbounded = parent.clone();
    unbounded.limit = None;
    assert_eq!(
        check_no_amplification(&unbounded, &child),
        Err(DenyReason::LimitExceeded)
    );

    // A later expiry.
    let mut child = parent.clone();
    child.expires_at = Some(2000);
    assert_eq!(
        check_no_amplification(&parent, &child),
        Err(DenyReason::Expired)
    );
    // An unbounded child when the parent is bounded.
    let mut child = parent.clone();
    child.expires_at = None;
    assert_eq!(
        check_no_amplification(&parent, &child),
        Err(DenyReason::Expired)
    );
    // Both unbounded is not amplification (kills `replace && with || in
    // check_no_amplification`: that mutant denies whenever the child is
    // unbounded, even when the parent is unbounded too).
    let mut unbounded_parent = parent.clone();
    unbounded_parent.expires_at = None;
    let mut unbounded_child = parent.clone();
    unbounded_child.expires_at = None;
    assert_eq!(
        check_no_amplification(&unbounded_parent, &unbounded_child),
        Ok(())
    );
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
    assert_eq!(
        from_canonical::<Permission>(&[7]),
        Err(UvoError::Malformed("unknown Permission"))
    );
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

// ---------------------------------------------------------------------------
// Full delegation-chain enumeration (INV-17 across a chain of any length).
//
// These pin every branch of `verify_delegation_chain[_bounded]`: the walk must
// check existence, signature, validity and no-amplification at EVERY hop -- not
// only the claimed mandate against its direct parent -- and must bound itself.
// ---------------------------------------------------------------------------

/// A dummy signature: the chain check pins *presence*, not the crypto
/// (signature verification lives in `uvo-hide` and is a separate layer).
fn sig() -> Signature {
    Signature {
        algorithm: 1,
        bytes: vec![1, 2, 3, 4],
    }
}

fn signed(m: Mandate) -> SignedMandate {
    SignedMandate {
        mandate: m,
        signature: Some(sig()),
    }
}

/// Build `n` signed mandates forming a **valid** chain, root first. Hop `i` has
/// principal `eid(i+1)`, delegate `eid(i+2)`, a strictly decreasing limit and a
/// strictly decreasing expiry, and its `parent` is hop `i-1`, so the chain is
/// well-linked and non-amplifying by construction. `tweak` may modify the
/// mandate at `tweak_index` before its id (and the next hop's parent link) are
/// derived, so a single-hop fault keeps the rest of the chain consistent.
fn build_chain(
    n: usize,
    tweak_index: Option<usize>,
    tweak: impl Fn(&mut Mandate),
) -> Vec<SignedMandate> {
    let mut out: Vec<SignedMandate> = Vec::new();
    let mut parent_id: Option<MandateId> = None;
    for i in 0..n {
        let mut m = Mandate {
            id: MandateId::ZERO,
            principal: eid((i as u8) + 1),
            delegate: eid((i as u8) + 2),
            permissions: vec![Permission::Transfer],
            limit: Some(Quantity::new(1000 - i as u128)),
            asset: None,
            domain: domain(),
            recipients: Recipient::Any,
            valid_from: 0,
            expires_at: Some(10_000 - i as u64),
            nonce: (i as u64) + 1,
            delegatable: true,
            parent: parent_id,
        };
        if tweak_index == Some(i) {
            tweak(&mut m);
        }
        let m = m.with_id();
        parent_id = Some(m.id);
        out.push(signed(m));
    }
    out
}

fn build(n: usize) -> Vec<SignedMandate> {
    build_chain(n, None, |_| {})
}

/// A signed mandate that no chain links to, used to prove the lookup ignores
/// entries that are not the named parent.
fn decoy() -> SignedMandate {
    signed(
        Mandate {
            id: MandateId::from_bytes([0xEE; 32]),
            principal: eid(50),
            delegate: eid(51),
            permissions: vec![Permission::Issue],
            limit: Some(Quantity::new(1)),
            asset: None,
            domain: domain(),
            recipients: Recipient::Any,
            valid_from: 0,
            expires_at: Some(1),
            nonce: 99,
            delegatable: false,
            parent: None,
        }
        .with_id(),
    )
}

/// Kills the loop-boundary, parent-lookup and arm mutants: a chain of any
/// length (1 to 4 hops) passes, returns the claimed-first ordering, and an
/// unrelated mandate in the pool is ignored.
#[test]
fn a_valid_chain_of_any_length_passes() {
    for n in 1..=4usize {
        let chain = build(n);
        let claimed = chain.last().unwrap().clone();
        // A decoy at the front must not be mistaken for a parent (kills
        // `find(|s| s.mandate.id == parent_id)` -> `!=`).
        let mut pool = vec![decoy()];
        pool.extend(chain.iter().cloned());
        let result = verify_delegation_chain(&claimed, &pool, 10).expect("a valid chain passes");
        // Claimed first, root principal last, one entry per hop.
        assert_eq!(result.len(), n);
        for (idx, id) in result.iter().enumerate() {
            assert_eq!(*id, chain[n - 1 - idx].mandate.id);
        }
        assert_eq!(result.last(), Some(&chain[0].mandate.id));
    }
}

/// Kills the amplification mutants and proves the check runs at EVERY hop: an
/// amplification on the direct link is refused, AND an amplification on a
/// deeper link (which a "direct parent only" check would miss) is refused too.
#[test]
fn amplification_at_any_hop_is_refused() {
    // Direct link: the claimed mandate's limit exceeds its parent's.
    let chain = build_chain(3, Some(2), |m| m.limit = Some(Quantity::new(5000)));
    let claimed = chain[2].clone();
    assert_eq!(
        verify_delegation_chain(&claimed, &chain, 10),
        Err(ChainDeny::Amplification(DenyReason::LimitExceeded))
    );

    // Deeper link: the middle mandate's limit exceeds the root's, while the
    // claimed mandate is still within the middle mandate's (larger) limit, so
    // the direct link passes and only the deeper hop catches it.
    let chain = build_chain(3, Some(1), |m| m.limit = Some(Quantity::new(5000)));
    let claimed = chain[2].clone();
    assert_eq!(
        verify_delegation_chain(&claimed, &chain, 10),
        Err(ChainDeny::Amplification(DenyReason::LimitExceeded))
    );

    // A permission the parent does not hold, at the direct link.
    let chain = build_chain(2, Some(1), |m| m.permissions = vec![Permission::Issue]);
    let claimed = chain[1].clone();
    assert_eq!(
        verify_delegation_chain(&claimed, &chain, 10),
        Err(ChainDeny::Amplification(DenyReason::PermissionNotGranted))
    );

    // An expiry that outlives the parent, at the direct link.
    let chain = build_chain(2, Some(1), |m| m.expires_at = None);
    let claimed = chain[1].clone();
    assert_eq!(
        verify_delegation_chain(&claimed, &chain, 10),
        Err(ChainDeny::Amplification(DenyReason::Expired))
    );
}

/// Kills the missing-ancestor mutant: a `parent` link that the pool cannot
/// resolve is refused rather than silently treated as a root.
#[test]
fn an_unknown_hop_is_refused() {
    let chain = build(3);
    let claimed = chain[2].clone();
    // The root and the middle hop are both absent.
    assert_eq!(
        verify_delegation_chain(&claimed, &[], 10),
        Err(ChainDeny::MissingAncestor)
    );
    // The middle hop is present but the root is absent.
    assert_eq!(
        verify_delegation_chain(&claimed, &chain[1..2], 10),
        Err(ChainDeny::MissingAncestor)
    );
}

/// Kills the signedness mutants and proves the check runs at EVERY hop: an
/// unsigned link that is not the claimed mandate (here, the root) is refused.
#[test]
fn an_unsigned_link_is_refused() {
    let base = build(3);
    // Unsigned middle hop.
    let mut pool = base.clone();
    let claimed = base[2].clone();
    pool[1].signature = None;
    assert_eq!(
        verify_delegation_chain(&claimed, &pool, 10),
        Err(ChainDeny::UnsignedLink)
    );
    // Unsigned root.
    let mut pool = base.clone();
    pool[0].signature = None;
    assert_eq!(
        verify_delegation_chain(&claimed, &pool, 10),
        Err(ChainDeny::UnsignedLink)
    );
    // Unsigned claimed mandate.
    let mut claimed_unsigned = claimed.clone();
    claimed_unsigned.signature = None;
    assert_eq!(
        verify_delegation_chain(&claimed_unsigned, &base, 10),
        Err(ChainDeny::UnsignedLink)
    );
}

/// Kills the expiry mutants (the `>=` boundary included) and shows a middle
/// hop that outlives its parent is refused.
#[test]
fn an_expired_hop_is_refused() {
    // At exactly the expiry of the (single) mandate: `now >= expires_at`.
    let chain = build(1);
    let claimed = chain[0].clone();
    assert_eq!(
        verify_delegation_chain(&claimed, &chain, 10_000),
        Err(ChainDeny::Expired)
    );
    // Past the expiry.
    assert_eq!(
        verify_delegation_chain(&claimed, &chain, 10_001),
        Err(ChainDeny::Expired)
    );
    // Valid just before the expiry.
    assert_eq!(
        verify_delegation_chain(&claimed, &chain, 9_999).map(|c| c.len()),
        Ok(1)
    );

    // A middle hop set to expire while the claimed mandate is still bounded
    // later: in a telescoping chain the child outliving the parent IS the
    // expansion, so it is refused as an amplification of expiry.
    let chain = build_chain(3, Some(1), |m| m.expires_at = Some(5));
    let claimed = chain[2].clone();
    assert_eq!(
        verify_delegation_chain(&claimed, &chain, 10),
        Err(ChainDeny::Amplification(DenyReason::Expired))
    );
}

/// Kills the `valid_from` mutants and proves the per-hop validity check reaches
/// a hop other than the claimed one: a middle hop not yet valid is refused, and
/// the boundary `now == valid_from` is inclusive.
#[test]
fn a_not_yet_valid_middle_hop_is_refused() {
    let chain = build_chain(3, Some(1), |m| m.valid_from = 50);
    let claimed = chain[2].clone();
    assert_eq!(
        verify_delegation_chain(&claimed, &chain, 49),
        Err(ChainDeny::NotYetValid)
    );
    // Exactly at `valid_from` the hop is valid: `now < valid_from` is strict.
    assert_eq!(
        verify_delegation_chain(&claimed, &chain, 50).map(|c| c.len()),
        Ok(3)
    );
    // Well past it, still valid.
    assert_eq!(
        verify_delegation_chain(&claimed, &chain, 100).map(|c| c.len()),
        Ok(3)
    );
}

/// Kills the `!=` linkage mutant: a sub-mandate whose principal is not its
/// parent's delegate is refused.
#[test]
fn a_broken_linkage_is_refused() {
    // Break the direct link: the claimed mandate's principal is not the
    // parent's delegate.
    let chain = build_chain(2, Some(1), |m| m.principal = eid(200));
    let claimed = chain[1].clone();
    assert_eq!(
        verify_delegation_chain(&claimed, &chain, 10),
        Err(ChainDeny::BrokenLinkage)
    );
}

/// Kills the depth-bound mutants: a chain of exactly `max_depth` hops passes,
/// one more is refused, and the default cap is `MAX_MANDATE_CHAIN_DEPTH`.
#[test]
fn the_depth_cap_is_enforced() {
    let c2 = build(2);
    assert_eq!(
        verify_delegation_chain_bounded(&c2[1], &c2, 10, 2).map(|c| c.len()),
        Ok(2)
    );
    let c3 = build(3);
    assert_eq!(
        verify_delegation_chain_bounded(&c3[2], &c3, 10, 2),
        Err(ChainDeny::DepthExceeded)
    );
    let c1 = build(1);
    assert_eq!(
        verify_delegation_chain_bounded(&c1[0], &c1, 10, 1).map(|c| c.len()),
        Ok(1)
    );
    assert_eq!(
        verify_delegation_chain_bounded(&c1[0], &c1, 10, 0),
        Err(ChainDeny::DepthExceeded)
    );

    // The default entry point uses the constant: exactly the cap passes, one
    // more fails.
    let at_cap = build(MAX_MANDATE_CHAIN_DEPTH);
    assert_eq!(
        verify_delegation_chain(at_cap.last().unwrap(), &at_cap, 10).map(|c| c.len()),
        Ok(MAX_MANDATE_CHAIN_DEPTH)
    );
    let over_cap = build(MAX_MANDATE_CHAIN_DEPTH + 1);
    assert_eq!(
        verify_delegation_chain(over_cap.last().unwrap(), &over_cap, 10),
        Err(ChainDeny::DepthExceeded)
    );
}

/// Kills the cycle mutant: a chain whose `parent` links loop back is refused.
#[test]
fn a_cycle_is_refused() {
    // Manual ids so the two mandates can name each other without a fixed-point
    // derivation; all other fields are equal so the amplification check passes
    // and the walk reaches the revisited mandate.
    let a = Mandate {
        id: MandateId::from_bytes([1u8; 32]),
        principal: eid(1),
        delegate: eid(2),
        permissions: vec![Permission::Transfer],
        limit: Some(Quantity::new(10)),
        asset: None,
        domain: domain(),
        recipients: Recipient::Any,
        valid_from: 0,
        expires_at: Some(1000),
        nonce: 1,
        delegatable: true,
        parent: Some(MandateId::from_bytes([2u8; 32])),
    };
    let mut b = a.clone();
    b.id = MandateId::from_bytes([2u8; 32]);
    b.parent = Some(MandateId::from_bytes([1u8; 32]));
    // Make the A -> B link well-formed: A's principal is B's delegate.
    b.delegate = a.principal;
    let pool = vec![signed(a.clone()), signed(b)];
    assert_eq!(
        verify_delegation_chain(&signed(a), &pool, 10),
        Err(ChainDeny::Cycle)
    );
}

// ---------------------------------------------------------------------------
// The unsigned walk the engine uses (`verify_delegation_chain_unsigned`). State
// holds mandate *bodies*, not signed links, so the engine reverifies the chain
// from the bodies alone -- and must check every hop exactly as the signed walk
// does, not merely the direct parent.
// ---------------------------------------------------------------------------

/// The *bodies* of `build_chain`, without signatures.
fn unsigned_chain(
    n: usize,
    tweak_index: Option<usize>,
    tweak: impl Fn(&mut Mandate),
) -> Vec<Mandate> {
    build_chain(n, tweak_index, tweak)
        .into_iter()
        .map(|signed| signed.mandate)
        .collect()
}

/// Kills the loop-boundary, lookup, amplification and depth mutants of the
/// unsigned walk: a valid chain of any length passes, an amplification at a
/// DEEPER hop (which a "direct parent only" check would miss) is refused, an
/// absent ancestor is refused rather than treated as a root, and the depth cap
/// is enforced.
#[test]
fn the_unsigned_walk_checks_every_hop() {
    let good = unsigned_chain(3, None, |_| {});
    let good_pool: Vec<&Mandate> = good.iter().collect();
    let ids =
        verify_delegation_chain_unsigned(&good[2], &good_pool, 10).expect("a valid chain passes");
    assert_eq!(ids.len(), 3);
    assert_eq!(ids[0], good[2].id);
    assert_eq!(ids[2], good[0].id);

    // The middle mandate out-limits the root: the direct link passes and only
    // the deeper hop catches it.
    let bad = unsigned_chain(3, Some(1), |m| m.limit = Some(Quantity::new(999_999)));
    let bad_pool: Vec<&Mandate> = bad.iter().collect();
    assert_eq!(
        verify_delegation_chain_unsigned(&bad[2], &bad_pool, 10),
        Err(ChainDeny::Amplification(DenyReason::LimitExceeded))
    );

    // An absent ancestor is refused, not silently treated as a root.
    assert_eq!(
        verify_delegation_chain_unsigned(&good[2], &[], 10),
        Err(ChainDeny::MissingAncestor)
    );

    // The depth cap is enforced at the boundary.
    assert_eq!(
        verify_delegation_chain_unsigned_bounded(&good[2], &good_pool, 10, 2),
        Err(ChainDeny::DepthExceeded)
    );
    assert_eq!(
        verify_delegation_chain_unsigned_bounded(&good[2], &good_pool, 10, 3).map(|c| c.len()),
        Ok(3)
    );
}

/// Kills the `valid_from` and expiry boundary mutants of the unsigned walk: the
/// window is enforced with the same inclusive `valid_from` and exclusive
/// `expires_at` as the signed walk and `evaluate`, at the claimed mandate and at
/// a deeper hop. The existing test uses `valid_from = 0`, so without this the
/// strict `<` is unobservable.
#[test]
fn the_unsigned_walk_enforces_the_validity_window() {
    // Before `valid_from` the mandate is refused (`now < valid_from`).
    let not_yet = unsigned_chain(1, Some(0), |m| m.valid_from = 500);
    let pool: Vec<&Mandate> = not_yet.iter().collect();
    assert_eq!(
        verify_delegation_chain_unsigned(&not_yet[0], &pool, 499),
        Err(ChainDeny::NotYetValid)
    );
    // Exactly at `valid_from` it is VALID: the strict `<` must not become `<=`.
    assert_eq!(
        verify_delegation_chain_unsigned(&not_yet[0], &pool, 500).map(|c| c.len()),
        Ok(1)
    );
    assert_eq!(
        verify_delegation_chain_unsigned(&not_yet[0], &pool, 600).map(|c| c.len()),
        Ok(1)
    );

    // A DEEPER hop not yet valid is refused, so the check reaches every hop.
    let deeper = unsigned_chain(3, Some(0), |m| m.valid_from = 700);
    let dpool: Vec<&Mandate> = deeper.iter().collect();
    assert_eq!(
        verify_delegation_chain_unsigned(&deeper[2], &dpool, 650),
        Err(ChainDeny::NotYetValid)
    );
    assert_eq!(
        verify_delegation_chain_unsigned(&deeper[2], &dpool, 700).map(|c| c.len()),
        Ok(3)
    );

    // The expiry is exclusive: at exactly `expires_at` the mandate is refused.
    let expires = unsigned_chain(1, Some(0), |m| m.expires_at = Some(800));
    let epool: Vec<&Mandate> = expires.iter().collect();
    assert_eq!(
        verify_delegation_chain_unsigned(&expires[0], &epool, 800),
        Err(ChainDeny::Expired)
    );
    assert_eq!(
        verify_delegation_chain_unsigned(&expires[0], &epool, 799).map(|c| c.len()),
        Ok(1)
    );
}
