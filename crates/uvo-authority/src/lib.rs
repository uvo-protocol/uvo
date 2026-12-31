//! Economic mandates — **the mechanism that gives AI no implicit authority**.
//!
//! A mandate is a signed, scoped, bounded, revocable grant from a *principal*
//! to a *delegate*. The protocol — never the model — enforces its limits: the
//! evaluation here is a pure, deterministic, **deny-by-default** function with
//! no clock reads and no I/O. Given the same mandate, request and amount spent
//! so far, it returns the same verdict on every machine.
//!
//! This is UVO-A08 ("an AI never holds implicit economic authority") made
//! mechanical, and it is the layer HIDE deliberately does not have: HIDE
//! answers only "which device of this identity is trusted now".
//!
//! Prior art profiled in `docs/related-work.md`: Google AP2, x402, ERC-4337
//! session keys (`validAfter` / `validUntil`).

#![forbid(unsafe_code)]

use uvo_crypto::Signature;
use uvo_format::{Decode, Encode, MapReader};
use uvo_types::{AssetClassId, DomainId, EntityId, MandateId, Quantity, UvoError};

/// What a delegate is authorised to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Permission {
    /// Move value out of the principal's objects.
    Transfer,
    /// Issue new value of an asset class the principal issues.
    Issue,
    /// Create a sub-mandate (only when `delegatable`).
    Delegate,
    /// Revoke a mandate.
    RevokeMandate,
    /// Register or update an identity's device set.
    BindIdentity,
    /// Place a lock.
    Lock,
    /// Remove a lock.
    Unlock,
}

impl Encode for Permission {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.uint(*self as u64);
    }
}

impl Decode for Permission {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        match decoder.uint()? {
            0 => Ok(Permission::Transfer),
            1 => Ok(Permission::Issue),
            2 => Ok(Permission::Delegate),
            3 => Ok(Permission::RevokeMandate),
            4 => Ok(Permission::BindIdentity),
            5 => Ok(Permission::Lock),
            6 => Ok(Permission::Unlock),
            _ => Err(UvoError::Malformed("unknown Permission")),
        }
    }
}

/// Who a delegate may pay.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Recipient {
    /// Anyone.
    Any,
    /// Only these identities.
    Only(Vec<EntityId>),
    /// Anyone except these.
    Not(Vec<EntityId>),
}

impl Encode for Recipient {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        match self {
            Recipient::Any => {
                encoder.map(1);
                encoder.uint(1);
                encoder.uint(0);
            }
            Recipient::Only(list) => {
                encoder.map(2);
                encoder.uint(1);
                encoder.uint(1);
                encoder.uint(2);
                list.encode(encoder);
            }
            Recipient::Not(list) => {
                encoder.map(2);
                encoder.uint(1);
                encoder.uint(2);
                encoder.uint(2);
                list.encode(encoder);
            }
        }
    }
}

impl Decode for Recipient {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut kind = None;
        let mut list: Option<Vec<EntityId>> = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => kind = Some(decoder.uint()?),
                2 => list = Some(Vec::<EntityId>::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown Recipient field")),
            }
        }
        reader.finish()?;
        match kind.ok_or(UvoError::MissingField("Recipient.kind"))? {
            0 => Ok(Recipient::Any),
            1 => Ok(Recipient::Only(
                list.ok_or(UvoError::MissingField("Recipient.list"))?,
            )),
            2 => Ok(Recipient::Not(
                list.ok_or(UvoError::MissingField("Recipient.list"))?,
            )),
            _ => Err(UvoError::Malformed("unknown Recipient kind")),
        }
    }
}

/// The mandate body. Its hash is the mandate identifier; the signature covers
/// that identifier.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Mandate {
    /// Derived identifier.
    pub id: MandateId,
    /// The authority holder granting the mandate.
    pub principal: EntityId,
    /// The delegate receiving the authority.
    pub delegate: EntityId,
    /// What the delegate may do.
    pub permissions: Vec<Permission>,
    /// Total value the delegate may move (across all uses), when bounded.
    pub limit: Option<Quantity>,
    /// The asset class the delegate may touch, when restricted.
    pub asset: Option<AssetClassId>,
    /// The domain the mandate is valid in.
    pub domain: DomainId,
    /// Who the delegate may pay.
    pub recipients: Recipient,
    /// Not valid before this logical time.
    pub valid_from: u64,
    /// Invalid at and after this logical time, when bounded.
    pub expires_at: Option<u64>,
    /// A unique nonce, so two mandates with the same fields are distinct.
    pub nonce: u64,
    /// Whether the delegate may create sub-mandates.
    pub delegatable: bool,
    /// The mandate this one was derived from, when it is a sub-mandate.
    pub parent: Option<MandateId>,
}

impl Mandate {
    /// Derive the identifier from the body (the signature is not part of it).
    pub fn derive_id(body: &Mandate) -> MandateId {
        let canonical = uvo_format::to_canonical(&MandateBody::from(body));
        MandateId::from_hash(uvo_crypto::sha256(&canonical))
    }

    /// Recompute and store the identifier.
    pub fn with_id(mut self) -> Mandate {
        self.id = Mandate::derive_id(&self);
        self
    }
}

/// The signed envelope of a mandate: the body plus the principal's signature
/// over the mandate identifier.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SignedMandate {
    /// The mandate body.
    pub mandate: Mandate,
    /// The principal device's signature (or `None` when carried inside a signed
    /// transaction, where the transaction signature already authorises it).
    pub signature: Option<Signature>,
}

/// The body used to derive a mandate id (everything but the id itself).
#[derive(Clone, PartialEq, Eq, Debug)]
struct MandateBody<'a> {
    principal: &'a EntityId,
    delegate: &'a EntityId,
    permissions: &'a [Permission],
    limit: &'a Option<Quantity>,
    asset: &'a Option<AssetClassId>,
    domain: &'a DomainId,
    recipients: &'a Recipient,
    valid_from: u64,
    expires_at: &'a Option<u64>,
    nonce: u64,
    delegatable: bool,
    parent: &'a Option<MandateId>,
}

impl<'a> From<&'a Mandate> for MandateBody<'a> {
    fn from(m: &'a Mandate) -> Self {
        MandateBody {
            principal: &m.principal,
            delegate: &m.delegate,
            permissions: &m.permissions,
            limit: &m.limit,
            asset: &m.asset,
            domain: &m.domain,
            recipients: &m.recipients,
            valid_from: m.valid_from,
            expires_at: &m.expires_at,
            nonce: m.nonce,
            delegatable: m.delegatable,
            parent: &m.parent,
        }
    }
}

impl Encode for MandateBody<'_> {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(12);
        encoder.uint(1);
        self.principal.encode(encoder);
        encoder.uint(2);
        self.delegate.encode(encoder);
        encoder.uint(3);
        self.permissions.encode(encoder);
        encoder.uint(4);
        self.limit.encode(encoder);
        encoder.uint(5);
        self.asset.encode(encoder);
        encoder.uint(6);
        self.domain.encode(encoder);
        encoder.uint(7);
        self.recipients.encode(encoder);
        encoder.uint(8);
        encoder.uint(self.valid_from);
        encoder.uint(9);
        self.expires_at.encode(encoder);
        encoder.uint(10);
        encoder.uint(self.nonce);
        encoder.uint(11);
        encoder.bool(self.delegatable);
        encoder.uint(12);
        self.parent.encode(encoder);
    }
}

impl Encode for Mandate {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        MandateBody::from(self).encode(encoder);
    }
}

impl Decode for Mandate {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut principal = None;
        let mut delegate = None;
        let mut permissions = None;
        let mut limit: Option<Option<Quantity>> = None;
        let mut asset: Option<Option<AssetClassId>> = None;
        let mut domain = None;
        let mut recipients = None;
        let mut valid_from = None;
        let mut expires_at: Option<Option<u64>> = None;
        let mut nonce = None;
        let mut delegatable = None;
        let mut parent: Option<Option<MandateId>> = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => principal = Some(EntityId::decode(decoder)?),
                2 => delegate = Some(EntityId::decode(decoder)?),
                3 => permissions = Some(Vec::<Permission>::decode(decoder)?),
                4 => limit = Some(Option::<Quantity>::decode(decoder)?),
                5 => asset = Some(Option::<AssetClassId>::decode(decoder)?),
                6 => domain = Some(DomainId::decode(decoder)?),
                7 => recipients = Some(Recipient::decode(decoder)?),
                8 => valid_from = Some(decoder.uint()?),
                9 => expires_at = Some(Option::<u64>::decode(decoder)?),
                10 => nonce = Some(decoder.uint()?),
                11 => delegatable = Some(decoder.bool()?),
                12 => parent = Some(Option::<MandateId>::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown Mandate field")),
            }
        }
        reader.finish()?;
        let mut mandate = Mandate {
            id: MandateId::ZERO,
            principal: principal.ok_or(UvoError::MissingField("Mandate.principal"))?,
            delegate: delegate.ok_or(UvoError::MissingField("Mandate.delegate"))?,
            permissions: permissions.unwrap_or_default(),
            limit: limit.unwrap_or(None),
            asset: asset.unwrap_or(None),
            domain: domain.ok_or(UvoError::MissingField("Mandate.domain"))?,
            recipients: recipients.ok_or(UvoError::MissingField("Mandate.recipients"))?,
            valid_from: valid_from.ok_or(UvoError::MissingField("Mandate.valid_from"))?,
            expires_at: expires_at.unwrap_or(None),
            nonce: nonce.ok_or(UvoError::MissingField("Mandate.nonce"))?,
            delegatable: delegatable.ok_or(UvoError::MissingField("Mandate.delegatable"))?,
            parent: parent.unwrap_or(None),
        };
        mandate.id = Mandate::derive_id(&mandate);
        Ok(mandate)
    }
}

/// Why a mandate denied a request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DenyReason {
    /// The mandate is for a different domain.
    DomainMismatch,
    /// The request's principal is not the mandate's principal.
    PrincipalMismatch,
    /// The request's delegate is not the mandate's delegate.
    NotDelegated,
    /// The permission is not granted.
    PermissionNotGranted,
    /// The asset class is not allowed.
    AssetNotAllowed,
    /// The recipient is not allowed.
    RecipientNotAllowed,
    /// The request is before `valid_from`.
    NotYetValid,
    /// The request is at or after `expires_at`.
    Expired,
    /// The spending limit would be exceeded.
    LimitExceeded,
}

/// The outcome of evaluating a mandate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decision {
    /// The delegate may act.
    Allow,
    /// It may not, for the stated reason.
    Deny(DenyReason),
}

/// One request for authority.
#[derive(Clone, Debug)]
pub struct AuthorityRequest {
    /// The action the delegate wants to take.
    pub permission: Permission,
    /// The principal whose value is affected.
    pub principal: EntityId,
    /// The delegate acting.
    pub delegate: EntityId,
    /// The asset class involved (for spend actions).
    pub asset: Option<AssetClassId>,
    /// The amount involved.
    pub amount: Quantity,
    /// The recipient (for transfers).
    pub recipient: EntityId,
    /// The domain.
    pub domain: DomainId,
    /// The logical time of the request.
    pub now: u64,
}

/// Evaluate a mandate against a request. Pure and deny-by-default.
pub fn evaluate(mandate: &Mandate, request: &AuthorityRequest, spent_so_far: Quantity) -> Decision {
    if mandate.domain != request.domain {
        return Decision::Deny(DenyReason::DomainMismatch);
    }
    if mandate.principal != request.principal {
        return Decision::Deny(DenyReason::PrincipalMismatch);
    }
    if mandate.delegate != request.delegate {
        return Decision::Deny(DenyReason::NotDelegated);
    }
    if !mandate.permissions.contains(&request.permission) {
        return Decision::Deny(DenyReason::PermissionNotGranted);
    }
    if request.now < mandate.valid_from {
        return Decision::Deny(DenyReason::NotYetValid);
    }
    if let Some(expiry) = mandate.expires_at {
        if request.now >= expiry {
            return Decision::Deny(DenyReason::Expired);
        }
    }
    if request.amount.value() > 0 {
        if let Some(asset) = mandate.asset {
            if Some(asset) != request.asset {
                return Decision::Deny(DenyReason::AssetNotAllowed);
            }
        }
        match &mandate.recipients {
            Recipient::Any => {}
            Recipient::Only(list) => {
                if !list.contains(&request.recipient) {
                    return Decision::Deny(DenyReason::RecipientNotAllowed);
                }
            }
            Recipient::Not(list) => {
                if list.contains(&request.recipient) {
                    return Decision::Deny(DenyReason::RecipientNotAllowed);
                }
            }
        }
        if let Some(limit) = mandate.limit {
            let total = match spent_so_far.checked_add(request.amount) {
                Ok(total) => total,
                Err(_) => return Decision::Deny(DenyReason::LimitExceeded),
            };
            if total.value() > limit.value() {
                return Decision::Deny(DenyReason::LimitExceeded);
            }
        }
    }
    Decision::Allow
}

/// INV-17: a sub-mandate may never grant more than its parent.
///
/// Returns `Err` describing the amplification when the child exceeds the
/// parent.
pub fn check_no_amplification(parent: &Mandate, child: &Mandate) -> Result<(), DenyReason> {
    for permission in &child.permissions {
        if !parent.permissions.contains(permission) {
            return Err(DenyReason::PermissionNotGranted);
        }
    }
    if let Some(child_limit) = child.limit {
        match parent.limit {
            Some(parent_limit) if child_limit.value() <= parent_limit.value() => {}
            _ => return Err(DenyReason::LimitExceeded),
        }
    }
    if let (Some(child_expiry), Some(parent_expiry)) = (child.expires_at, parent.expires_at) {
        if child_expiry > parent_expiry {
            return Err(DenyReason::Expired);
        }
    } else if parent.expires_at.is_some() && child.expires_at.is_none() {
        return Err(DenyReason::Expired);
    }
    Ok(())
}

/// The default maximum delegation-chain depth the evaluator enumerates.
///
/// The chain is the claimed mandate plus every ancestor reached through
/// `parent` links, up to the root principal (the first mandate with no parent).
/// A chain deeper than this is refused with [`ChainDeny::DepthExceeded`] rather
/// than silently truncated: an unbounded walk costs work the caller cannot
/// bound, and a truncated walk could hide an amplification above the cut.
pub const MAX_MANDATE_CHAIN_DEPTH: usize = 16;

/// Why a full delegation-chain check failed.
///
/// Distinct from [`DenyReason`], which explains one mandate's refusal: these
/// describe a *chain* that does not hold together end to end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChainDeny {
    /// A mandate named as a `parent` link is not present in the supplied pool.
    MissingAncestor,
    /// A link in the chain carried no signature.
    UnsignedLink,
    /// A hop is not yet valid at the requested time (`valid_from > now`).
    NotYetValid,
    /// A hop is at or past its expiry at the requested time.
    Expired,
    /// The union of scopes/limits would grow down the chain (INV-17) at this hop.
    Amplification(DenyReason),
    /// A sub-mandate's principal is not its parent's delegate.
    BrokenLinkage,
    /// The chain revisits a mandate (a `parent` cycle).
    Cycle,
    /// The chain is deeper than the permitted maximum.
    DepthExceeded,
}

/// Enumerate and verify the **whole** delegation chain of `claimed`, walking
/// from the claimed mandate up to the root principal.
///
/// `pool` MUST contain every ancestor reached through `parent` links; entries
/// not on the chain are ignored. `now` is the caller-supplied logical time used
/// to check validity at every hop.
///
/// The chain is accepted only when, at **every** hop:
///
/// - the linked ancestor exists in `pool` and every link carries a signature
///   ([`ChainDeny::MissingAncestor`], [`ChainDeny::UnsignedLink`]);
/// - the mandate is valid at `now` ([`ChainDeny::NotYetValid`],
///   [`ChainDeny::Expired`]);
/// - the sub-mandate does not amplify its direct parent
///   ([`ChainDeny::Amplification`], INV-17) and its principal is the parent's
///   delegate ([`ChainDeny::BrokenLinkage`]).
///
/// Checking no-amplification pairwise at every hop is sufficient for the whole
/// chain: permission-subsethood, the limit bound and the expiry bound are each
/// transitive, so the union of scopes and the limit never grow down the chain.
///
/// Returns the chain ordered from the claimed mandate to the root principal, or
/// the first violation. Uses [`MAX_MANDATE_CHAIN_DEPTH`]; see
/// [`verify_delegation_chain_bounded`] to supply an explicit depth.
pub fn verify_delegation_chain(
    claimed: &SignedMandate,
    pool: &[SignedMandate],
    now: u64,
) -> Result<Vec<MandateId>, ChainDeny> {
    verify_delegation_chain_bounded(claimed, pool, now, MAX_MANDATE_CHAIN_DEPTH)
}

/// [`verify_delegation_chain`] with an explicit maximum depth.
///
/// `max_depth` is the greatest number of mandates the chain (the claimed
/// mandate included) may contain. A chain that would exceed it is refused with
/// [`ChainDeny::DepthExceeded`].
pub fn verify_delegation_chain_bounded(
    claimed: &SignedMandate,
    pool: &[SignedMandate],
    now: u64,
    max_depth: usize,
) -> Result<Vec<MandateId>, ChainDeny> {
    let mut chain: Vec<MandateId> = Vec::new();
    let mut current: &SignedMandate = claimed;
    loop {
        // Bound the walk before recording one more hop. `==` on a length that
        // grows by exactly one each iteration is exact and cannot mask a cycle.
        if chain.len() == max_depth {
            return Err(ChainDeny::DepthExceeded);
        }
        if current.signature.is_none() {
            return Err(ChainDeny::UnsignedLink);
        }
        if now < current.mandate.valid_from {
            return Err(ChainDeny::NotYetValid);
        }
        if let Some(expiry) = current.mandate.expires_at {
            if now >= expiry {
                return Err(ChainDeny::Expired);
            }
        }
        chain.push(current.mandate.id);
        if current.mandate.parent.is_none() {
            // Reached the root principal: every hop has been verified.
            return Ok(chain);
        }
        let parent_id = current.mandate.parent.expect("checked not none above");
        let parent = pool
            .iter()
            .find(|s| s.mandate.id == parent_id)
            .ok_or(ChainDeny::MissingAncestor)?;
        if chain.contains(&parent_id) {
            return Err(ChainDeny::Cycle);
        }
        check_no_amplification(&parent.mandate, &current.mandate)
            .map_err(ChainDeny::Amplification)?;
        if current.mandate.principal != parent.mandate.delegate {
            return Err(ChainDeny::BrokenLinkage);
        }
        current = parent;
    }
}

/// Enumerate and verify a **delegation chain of unsigned mandate bodies**.
///
/// The engine (`uvo-execution`) stores mandate *bodies* ([`Mandate`]) in state,
/// never a per-link signature: each mandate was authorised by the transaction
/// that granted it (`apply_delegate`, where the principal signed) and is
/// exercised by the transaction that presents it, whose signer set the engine
/// has already checked. This walks the chain exactly as
/// [`verify_delegation_chain`] does — linkage, no-amplification and validity at
/// **every** hop, with a cycle and a depth bound — except for the per-link
/// signature check, which has no counterpart in stored state.
///
/// `pool` MUST contain every ancestor reached through `parent` links; entries
/// not on the chain are ignored. Returns the chain ordered from `claimed` to the
/// root principal, or the first violation. Uses [`MAX_MANDATE_CHAIN_DEPTH`]; see
/// [`verify_delegation_chain_unsigned_bounded`] to supply an explicit depth.
pub fn verify_delegation_chain_unsigned(
    claimed: &Mandate,
    pool: &[&Mandate],
    now: u64,
) -> Result<Vec<MandateId>, ChainDeny> {
    verify_delegation_chain_unsigned_bounded(claimed, pool, now, MAX_MANDATE_CHAIN_DEPTH)
}

/// [`verify_delegation_chain_unsigned`] with an explicit maximum depth.
///
/// `max_depth` is the greatest number of mandates the chain (the claimed
/// mandate included) may contain. A chain that would exceed it is refused with
/// [`ChainDeny::DepthExceeded`].
pub fn verify_delegation_chain_unsigned_bounded(
    claimed: &Mandate,
    pool: &[&Mandate],
    now: u64,
    max_depth: usize,
) -> Result<Vec<MandateId>, ChainDeny> {
    let mut chain: Vec<MandateId> = Vec::new();
    let mut current: &Mandate = claimed;
    loop {
        // Bound the walk before recording one more hop. `==` on a length that
        // grows by exactly one each iteration is exact and cannot mask a cycle.
        if chain.len() == max_depth {
            return Err(ChainDeny::DepthExceeded);
        }
        if now < current.valid_from {
            return Err(ChainDeny::NotYetValid);
        }
        if let Some(expiry) = current.expires_at {
            if now >= expiry {
                return Err(ChainDeny::Expired);
            }
        }
        chain.push(current.id);
        if current.parent.is_none() {
            // Reached the root principal: every hop has been verified.
            return Ok(chain);
        }
        let parent_id = current.parent.expect("checked not none above");
        let parent = pool
            .iter()
            .copied()
            .find(|m| m.id == parent_id)
            .ok_or(ChainDeny::MissingAncestor)?;
        if chain.contains(&parent_id) {
            return Err(ChainDeny::Cycle);
        }
        check_no_amplification(parent, current).map_err(ChainDeny::Amplification)?;
        if current.principal != parent.delegate {
            return Err(ChainDeny::BrokenLinkage);
        }
        current = parent;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_mandate() -> Mandate {
        let mut m = Mandate {
            id: MandateId::ZERO,
            principal: EntityId::from_bytes([1u8; 32]),
            delegate: EntityId::from_bytes([2u8; 32]),
            permissions: vec![Permission::Transfer],
            limit: Some(Quantity::new(50)),
            asset: None,
            domain: DomainId::from_bytes([9u8; 32]),
            recipients: Recipient::Any,
            valid_from: 0,
            expires_at: Some(1000),
            nonce: 1,
            delegatable: false,
            parent: None,
        };
        m.id = Mandate::derive_id(&m);
        m
    }

    fn req(amount: u128, now: u64) -> AuthorityRequest {
        AuthorityRequest {
            permission: Permission::Transfer,
            principal: EntityId::from_bytes([1u8; 32]),
            delegate: EntityId::from_bytes([2u8; 32]),
            asset: None,
            amount: Quantity::new(amount),
            recipient: EntityId::from_bytes([3u8; 32]),
            domain: DomainId::from_bytes([9u8; 32]),
            now,
        }
    }

    #[test]
    fn allows_within_limit() {
        assert_eq!(
            evaluate(&base_mandate(), &req(40, 10), Quantity::new(0)),
            Decision::Allow
        );
    }

    #[test]
    fn denies_over_limit_including_spent_so_far() {
        assert_eq!(
            evaluate(&base_mandate(), &req(40, 10), Quantity::new(20)),
            Decision::Deny(DenyReason::LimitExceeded)
        );
    }

    #[test]
    fn denies_after_expiry() {
        assert_eq!(
            evaluate(&base_mandate(), &req(1, 1000), Quantity::new(0)),
            Decision::Deny(DenyReason::Expired)
        );
    }

    #[test]
    fn denies_wrong_delegate() {
        let mut r = req(1, 10);
        r.delegate = EntityId::from_bytes([7u8; 32]);
        assert_eq!(
            evaluate(&base_mandate(), &r, Quantity::new(0)),
            Decision::Deny(DenyReason::NotDelegated)
        );
    }

    #[test]
    fn sub_mandate_cannot_amplify() {
        let parent = base_mandate();
        let mut child = parent.clone();
        child.limit = Some(Quantity::new(500));
        child.id = Mandate::derive_id(&child);
        assert_eq!(
            check_no_amplification(&parent, &child),
            Err(DenyReason::LimitExceeded)
        );
    }

    #[test]
    fn mandate_roundtrips() {
        let m = base_mandate();
        let bytes = uvo_format::to_canonical(&m);
        let back: Mandate = uvo_format::from_canonical(&bytes).unwrap();
        assert_eq!(m, back);
    }
}
