//! The UVO engine: `F(S, T) = S'`.
//!
//! Given a state and a transaction — and an [`AuthReport`] that says which
//! signer devices were cryptographically verified — this crate either returns
//! the next state or a typed [`Rejection`]. It reads no clock, performs no I/O
//! and uses no floating point: the same inputs always produce the same output
//! (INV-05).
//!
//! ## The authority split
//!
//! Signature *validity* is HIDE's job: the caller verifies every declared
//! signer's hybrid signature and records the result in the [`AuthReport`]. What
//! this engine decides is the **economic** question — is this signer *allowed*
//! to do this here, now, for this amount — which is deterministic and needs no
//! cryptography. That split is what lets an independent implementation
//! reproduce every acceptance and rejection vector without reimplementing
//! post-quantum signatures (see `conformance/`).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use uvo_authority::{
    check_no_amplification, evaluate, verify_delegation_chain_unsigned, AuthorityRequest,
    ChainDeny, DenyReason, Mandate, Permission,
};
use uvo_ownership::{Loan, Lock};
use uvo_state::{Attestation, IdentitySnapshot, State};
use uvo_transaction::{Leg, Output, Transaction, TxBody};
use uvo_types::{
    AssetClassId, DeviceId, EntityId, Hash32, MandateId, ObjectId, Quantity, TxId, UvoError,
};
use uvo_value::{derive_object_id, ObjectState, ValueObject};

/// Which declared signers had a cryptographically valid signature.
///
/// The caller builds this by verifying each [`uvo_transaction::TxSignature`]
/// against the signer device's public key (in HIDE, the hybrid Ed25519 +
/// ML-DSA-65 verification). The engine trusts this report and decides the
/// economic question on top of it.
#[derive(Clone, Default, Debug)]
pub struct AuthReport {
    verified: BTreeSet<(EntityId, DeviceId)>,
}

impl AuthReport {
    /// An empty report (nothing verified).
    pub fn new() -> Self {
        AuthReport::default()
    }

    /// Record that `device` of `identity` had a valid signature.
    pub fn mark_verified(&mut self, identity: EntityId, device: DeviceId) {
        self.verified.insert((identity, device));
    }

    /// True when the pair was verified.
    pub fn is_verified(&self, identity: EntityId, device: DeviceId) -> bool {
        self.verified.contains(&(identity, device))
    }
}

/// A machine-readable rejection code. Each maps to an invariant in
/// `docs/invariants-status.md`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RejectionCode {
    /// The transaction is for a different domain (INV-10).
    DomainMismatch,
    /// The transaction declares no signer (INV-03).
    NoSigner,
    /// A declared signer had no verified signature (INV-03).
    SignatureMissing,
    /// A signer's device is not trusted by its identity (INV-08).
    UntrustedDevice,
    /// An identity the transaction refers to is unknown (INV-03).
    UnknownIdentity,
    /// The transaction was already applied (INV-12).
    Replay,
    /// A referenced object does not exist.
    ObjectNotFound,
    /// An input object was already spent (INV-02).
    DoubleSpend,
    /// An input object is locked (INV-13).
    ObjectLocked,
    /// The inputs mix asset classes (INV-14).
    AssetClassMismatch,
    /// Outputs do not equal inputs (INV-01).
    ConservationViolation,
    /// An issue is not authorised by the asset's issuer (INV-04).
    UnauthorizedIssuance,
    /// The asset class is unknown in this domain.
    UnknownAsset,
    /// The operation needs an authority that no signer holds (INV-03).
    NoAuthority,
    /// A referenced mandate does not exist (INV-09).
    MandateMissing,
    /// The mandate was revoked (INV-09).
    MandateRevoked,
    /// The mandate denied the request (INV-09).
    MandateDenied,
    /// A sub-mandate would grant more than its parent (INV-17).
    SubMandateAmplification,
    /// The proposed identity update is not authorised (INV-18).
    InvalidIdentityUpdate,
    /// A transfer had no inputs.
    EmptyTransfer,
    /// A referenced lock does not exist.
    LockNotFound,
    /// The signer is not the lock holder (INV-13).
    NotLockOwner,
    /// A quantity was zero where a positive amount is required.
    ZeroAmount,
    /// A burn is not authorised by the asset class's issuer (INV-04).
    UnauthorizedBurn,
    /// A redemption is not authorised by the common owner (the `Redeem` right)
    /// or by the asset class's issuer (INV-04).
    UnauthorizedRedemption,
    /// A lease's term is not in the future; a lease is time-bounded.
    LeaseExpired,
    /// A lease names the object's own owner as the lessee.
    LeaseToOwner,
    /// A pledge names the object's own owner as the pledgee.
    PledgeToOwner,
    /// The object is already the subject of an outstanding loan (INV-13).
    ObjectOnLoan,
    /// A loan names the object's own owner as the borrower.
    LendToOwner,
    /// A loan's due date is not in the future; a loan is time-bounded.
    LoanDue,
    /// The borrower already has an outstanding loan past its due date.
    BorrowerInDefault,
    /// The same attestation is already recorded (INV-03).
    AttestationExists,
    /// A proof names an attestation the state does not hold (INV-03).
    AttestationNotFound,
}

impl core::fmt::Display for RejectionCode {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

/// A rejected transaction: a code plus a human-readable detail.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rejection {
    /// The machine-readable code.
    pub code: RejectionCode,
    /// What went wrong, in words.
    pub detail: String,
}

impl Rejection {
    fn new(code: RejectionCode, detail: impl Into<String>) -> Rejection {
        Rejection {
            code,
            detail: detail.into(),
        }
    }
}

impl core::fmt::Display for Rejection {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for Rejection {}

impl From<UvoError> for Rejection {
    fn from(error: UvoError) -> Self {
        Rejection::new(RejectionCode::ConservationViolation, error.to_string())
    }
}

fn trusted(state: &State, identity: EntityId, device: DeviceId) -> bool {
    state
        .identities
        .get(&identity)
        .is_some_and(|snapshot| snapshot.trusts(&device))
}

/// True when some signer is `identity` with a trusted device.
fn identity_authorised(
    state: &State,
    identity: EntityId,
    signers: &[uvo_transaction::SignerRef],
) -> bool {
    signers
        .iter()
        .any(|signer| signer.identity == identity && trusted(state, identity, signer.device))
}

fn signer_identities(signers: &[uvo_transaction::SignerRef]) -> BTreeSet<EntityId> {
    signers.iter().map(|signer| signer.identity).collect()
}

/// Apply a transaction to a state, returning the next state or a rejection.
pub fn apply(state: &State, tx: &Transaction, auth: &AuthReport) -> Result<State, Rejection> {
    if tx.domain != state.domain {
        return Err(Rejection::new(
            RejectionCode::DomainMismatch,
            "transaction domain does not match the state domain",
        ));
    }
    let tx_id = tx.id();
    if state.applied.contains(&tx_id) {
        return Err(Rejection::new(
            RejectionCode::Replay,
            "transaction already applied",
        ));
    }
    if tx.signers.is_empty() {
        return Err(Rejection::new(
            RejectionCode::NoSigner,
            "a transaction must declare at least one signer",
        ));
    }
    for signer in &tx.signers {
        if !auth.is_verified(signer.identity, signer.device) {
            return Err(Rejection::new(
                RejectionCode::SignatureMissing,
                format!(
                    "no verified signature for {}::{}",
                    signer.identity, signer.device
                ),
            ));
        }
    }
    // A signer whose device is no longer trusted is refused outright (INV-08).
    // `BindIdentity` is exempt: it is the operation that *changes* the device
    // set, so a founding bind (unknown identity) and a recovery bind (a device
    // not yet in the set) are authorised by their own rules below.
    if !matches!(tx.body, TxBody::BindIdentity { .. }) {
        for signer in &tx.signers {
            if state.identities.contains_key(&signer.identity)
                && !trusted(state, signer.identity, signer.device)
            {
                return Err(Rejection::new(
                    RejectionCode::UntrustedDevice,
                    format!(
                        "device {} is not trusted by {}",
                        signer.device, signer.identity
                    ),
                ));
            }
        }
    }

    let mut next = state.clone();
    match &tx.body {
        TxBody::Issue { asset, to, amount } => {
            apply_issue(state, &mut next, tx, auth, *asset, *to, *amount)?
        }
        TxBody::Transfer {
            inputs, outputs, ..
        } => apply_transfer(state, &mut next, tx, auth, inputs, outputs)?,
        TxBody::Delegate { mandate } => apply_delegate(state, &mut next, tx, auth, mandate)?,
        TxBody::RevokeMandate { mandate, .. } => {
            apply_revoke_mandate(state, &mut next, tx, auth, *mandate)?
        }
        TxBody::BindIdentity {
            identity,
            root,
            devices,
            via_recovery,
        } => apply_bind_identity(
            state,
            &mut next,
            tx,
            *identity,
            *root,
            devices,
            *via_recovery,
        )?,
        TxBody::Lock {
            objects,
            reason,
            expires_at,
        } => apply_lock(state, &mut next, tx, auth, objects, reason, *expires_at)?,
        TxBody::Unlock { lock } => apply_unlock(state, &mut next, tx, auth, *lock)?,
        TxBody::Burn { objects } => apply_burn(state, &mut next, tx, objects)?,
        TxBody::Consume { objects } => apply_consume(state, &mut next, tx, objects)?,
        TxBody::Redeem { objects } => apply_redeem(state, &mut next, tx, objects)?,
        TxBody::Exchange { leg_a, leg_b } => apply_exchange(state, &mut next, tx, leg_a, leg_b)?,
        TxBody::Lease {
            object,
            lessee,
            expires_at,
        } => apply_lease(state, &mut next, tx, *object, *lessee, *expires_at)?,
        TxBody::Pledge { object, pledgee } => {
            apply_pledge(state, &mut next, tx, *object, *pledgee)?
        }
        TxBody::Lend {
            object,
            borrower,
            due,
        } => apply_lend(state, &mut next, tx, *object, *borrower, *due)?,
        TxBody::Attest {
            attester,
            subject,
            digest,
        } => apply_attest(state, &mut next, tx, *attester, *subject, *digest)?,
        TxBody::Prove { attestation } => apply_prove(state, tx, *attestation)?,
    }

    next.applied.insert(tx_id);
    next.seq += 1;
    Ok(next)
}

/// Validate without returning the next state.
pub fn validate(state: &State, tx: &Transaction, auth: &AuthReport) -> Result<(), Rejection> {
    apply(state, tx, auth).map(|_| ())
}

fn require_known(state: &State, identity: EntityId) -> Result<(), Rejection> {
    if state.identities.contains_key(&identity) {
        Ok(())
    } else {
        Err(Rejection::new(
            RejectionCode::UnknownIdentity,
            format!("identity {identity} is not registered"),
        ))
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_issue(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    _auth: &AuthReport,
    asset: AssetClassId,
    to: EntityId,
    amount: Quantity,
) -> Result<(), Rejection> {
    let class = state.assets.get(&asset).ok_or_else(|| {
        Rejection::new(
            RejectionCode::UnknownAsset,
            format!("asset class {asset} is not known"),
        )
    })?;
    let issuer = class.issuer.ok_or_else(|| {
        Rejection::new(
            RejectionCode::UnauthorizedIssuance,
            "asset class declares no issuer, so nothing may be issued",
        )
    })?;
    if !identity_authorised(state, issuer, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::UnauthorizedIssuance,
            format!("only the issuer {issuer} may issue this asset"),
        ));
    }
    require_known(state, to)?;
    if amount.is_zero() {
        return Err(Rejection::new(
            RejectionCode::ZeroAmount,
            "an issue must create a positive amount",
        ));
    }
    let object_id = derive_object_id(asset, amount, to, tx.id(), 0);
    next.objects.insert(
        object_id,
        ValueObject {
            id: object_id,
            asset,
            amount,
            owner: to,
            domain: state.domain,
            lock: None,
            state: ObjectState::Unspent,
            created_by: tx.id(),
            index: 0,
        },
    );
    Ok(())
}

fn apply_transfer(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    _auth: &AuthReport,
    inputs: &[ObjectId],
    outputs: &[Output],
) -> Result<(), Rejection> {
    if inputs.is_empty() {
        return Err(Rejection::new(
            RejectionCode::EmptyTransfer,
            "a transfer must consume at least one object",
        ));
    }
    // Resolve and validate every input.
    let mut total_in = Quantity::ZERO;
    let mut asset: Option<AssetClassId> = None;
    for input in inputs {
        let object = state.objects.get(input).ok_or_else(|| {
            Rejection::new(
                RejectionCode::ObjectNotFound,
                format!("object {input} does not exist"),
            )
        })?;
        if object.domain != state.domain {
            return Err(Rejection::new(
                RejectionCode::DomainMismatch,
                format!("object {input} belongs to another domain"),
            ));
        }
        if object.state != ObjectState::Unspent {
            return Err(Rejection::new(
                RejectionCode::DoubleSpend,
                format!("object {input} is already spent"),
            ));
        }
        if let Some(lock_id) = object.lock {
            let active = state
                .locks
                .get(&lock_id)
                .is_none_or(|lock| lock.is_active(tx.timestamp));
            if active {
                return Err(Rejection::new(
                    RejectionCode::ObjectLocked,
                    format!("object {input} is locked"),
                ));
            }
        }
        match asset {
            None => asset = Some(object.asset),
            Some(a) if a != object.asset => {
                return Err(Rejection::new(
                    RejectionCode::AssetClassMismatch,
                    "inputs belong to different asset classes",
                ))
            }
            _ => {}
        }
        total_in = total_in
            .checked_add(object.amount)
            .map_err(|_| Rejection::new(RejectionCode::ConservationViolation, "input overflow"))?;
    }
    let asset = asset.expect("inputs is non-empty");

    // Conservation: outputs must reconstruct exactly the inputs (INV-01).
    let mut total_out = Quantity::ZERO;
    for output in outputs {
        require_known(state, output.to)?;
        if output.amount.is_zero() {
            return Err(Rejection::new(
                RejectionCode::ZeroAmount,
                "an output must be a positive amount",
            ));
        }
        total_out = total_out
            .checked_add(output.amount)
            .map_err(|_| Rejection::new(RejectionCode::ConservationViolation, "output overflow"))?;
    }
    if total_in != total_out {
        return Err(Rejection::new(
            RejectionCode::ConservationViolation,
            format!("inputs sum to {total_in} but outputs sum to {total_out}"),
        ));
    }

    // Authorization per input: the owner directly, or a mandate to a delegate.
    let mut new_spent = state.mandate_spent.clone();
    for input in inputs {
        let object = state
            .objects
            .get(input)
            .expect("validated above; the state does not change during a transfer");
        let owner = object.owner;
        if identity_authorised(state, owner, &tx.signers) {
            continue;
        }
        // Mandate path: a delegate pays third parties on the owner's behalf,
        // possibly through a sub-mandate chain (INV-17).
        authorise_input_by_mandate(state, tx, owner, object.asset, outputs, &mut new_spent)?;
    }

    // Apply: spend inputs, create outputs.
    for input in inputs {
        if let Some(object) = next.objects.get_mut(input) {
            object.state = ObjectState::Spent;
        }
    }
    for (index, output) in outputs.iter().enumerate() {
        let index = index as u32;
        let object_id = derive_object_id(asset, output.amount, output.to, tx.id(), index);
        next.objects.insert(
            object_id,
            ValueObject {
                id: object_id,
                asset,
                amount: output.amount,
                owner: output.to,
                domain: state.domain,
                lock: None,
                state: ObjectState::Unspent,
                created_by: tx.id(),
                index,
            },
        );
    }
    next.mandate_spent = new_spent;
    discharge_repaid_loans(state, next, inputs, outputs);
    Ok(())
}

/// The mandate path shared by TRANSFER and each EXCHANGE leg.
///
/// A signer that is not the object's owner may still move it when it holds a
/// `Transfer` mandate whose **whole delegation chain** is valid and roots at the
/// owner. The chain is walked from the exercised mandate up to the root
/// principal ([`resolve_delegation_chain`]), so a broken link — a foreign
/// principal, a revoked ancestor, a missing ancestor, or an amplification at any
/// hop ([`check_no_amplification`], INV-17) — is refused, not merely one against
/// the direct parent. Every hop of the chain is then evaluated for each output
/// that leaves the owner, so a spend draws down the exercised mandate **and**
/// every ancestor: no hop's limit can be exceeded by hiding the spend behind a
/// deeper grant.
fn authorise_input_by_mandate(
    state: &State,
    tx: &Transaction,
    owner: EntityId,
    asset: AssetClassId,
    outputs: &[Output],
    new_spent: &mut BTreeMap<MandateId, Quantity>,
) -> Result<(), Rejection> {
    let delegates = signer_identities(&tx.signers);
    let chain = resolve_delegation_chain(state, owner, &delegates, tx.timestamp)?;
    // The delegate that holds the exercised mandate must sign with a trusted
    // device, exactly as a direct owner must.
    let leaf = chain[0];
    if !identity_authorised(state, leaf.delegate, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::UntrustedDevice,
            "the delegate's device is not trusted",
        ));
    }
    let mut spent: Vec<Quantity> = chain
        .iter()
        .map(|mandate| {
            new_spent
                .get(&mandate.id)
                .copied()
                .unwrap_or(Quantity::ZERO)
        })
        .collect();
    // Only payments that leave the owner count against the limit; change back to
    // the owner does not.
    for output in outputs.iter().filter(|output| output.to != owner) {
        for (hop, mandate) in chain.iter().enumerate() {
            let request = AuthorityRequest {
                permission: Permission::Transfer,
                principal: mandate.principal,
                delegate: mandate.delegate,
                asset: Some(asset),
                amount: output.amount,
                recipient: output.to,
                domain: tx.domain,
                now: tx.timestamp,
            };
            match evaluate(mandate, &request, spent[hop]) {
                uvo_authority::Decision::Allow => {}
                uvo_authority::Decision::Deny(DenyReason::LimitExceeded) => {
                    return Err(Rejection::new(
                        RejectionCode::MandateDenied,
                        "the mandate's spending limit would be exceeded",
                    ))
                }
                uvo_authority::Decision::Deny(_) => {
                    return Err(Rejection::new(
                        RejectionCode::MandateDenied,
                        "the mandate does not authorise this payment",
                    ))
                }
            }
            spent[hop] = spent[hop]
                .checked_add(output.amount)
                .map_err(|_| Rejection::new(RejectionCode::MandateDenied, "limit overflow"))?;
        }
    }
    for (hop, mandate) in chain.iter().enumerate() {
        new_spent.insert(mandate.id, spent[hop]);
    }
    Ok(())
}

/// Resolve the mandate chain that authorises `owner`'s movement: a `Transfer`
/// mandate held by a signer whose **whole delegation chain** is valid and whose
/// root principal is `owner`.
///
/// Candidates are the mandates whose `delegate` is a signer and which grant
/// `Permission::Transfer` (a mandate revoked outright is skipped: another
/// mandate, or the owner's own signature, may still authorise the movement). For
/// each, in the state's deterministic id order, the chain is walked to its root
/// with [`verify_delegation_chain_unsigned`] and every link is checked against
/// `revoked_mandates`; the first chain that roots at `owner` wins. A chain that
/// is present but broken is refused: if no candidate roots at `owner`, the first
/// structural fault is returned rather than a bare `NoAuthority`.
fn resolve_delegation_chain<'a>(
    state: &'a State,
    owner: EntityId,
    delegates: &BTreeSet<EntityId>,
    now: u64,
) -> Result<Vec<&'a Mandate>, Rejection> {
    let pool: Vec<&Mandate> = state.mandates.values().collect();
    let mut first_fault: Option<Rejection> = None;
    for mandate in state.mandates.values() {
        if !delegates.contains(&mandate.delegate)
            || !mandate.permissions.contains(&Permission::Transfer)
            || state.revoked_mandates.contains(&mandate.id)
        {
            continue;
        }
        match verify_delegation_chain_unsigned(mandate, &pool, now) {
            Ok(ids) => {
                if ids.iter().any(|id| state.revoked_mandates.contains(id)) {
                    first_fault.get_or_insert_with(|| {
                        Rejection::new(
                            RejectionCode::MandateRevoked,
                            "a mandate in the delegation chain was revoked",
                        )
                    });
                    continue;
                }
                let root = ids.last().and_then(|id| state.mandates.get(id));
                if root.map(|mandate| mandate.principal) == Some(owner) {
                    let chain = ids.iter().filter_map(|id| state.mandates.get(id)).collect();
                    return Ok(chain);
                }
            }
            Err(deny) => {
                first_fault.get_or_insert_with(|| chain_deny_rejection(deny));
            }
        }
    }
    Err(first_fault.unwrap_or_else(|| {
        Rejection::new(
            RejectionCode::NoAuthority,
            format!("no signer is the owner {owner} or an authorised delegate"),
        )
    }))
}

/// Map a structural delegation-chain refusal onto the engine's typed code.
fn chain_deny_rejection(deny: ChainDeny) -> Rejection {
    match deny {
        ChainDeny::MissingAncestor => Rejection::new(
            RejectionCode::MandateMissing,
            "an ancestor mandate in the delegation chain does not exist",
        ),
        ChainDeny::UnsignedLink => Rejection::new(
            RejectionCode::NoAuthority,
            "a link in the delegation chain carries no signature",
        ),
        ChainDeny::NotYetValid => Rejection::new(
            RejectionCode::MandateDenied,
            "a mandate in the delegation chain is not yet valid",
        ),
        ChainDeny::Expired => Rejection::new(
            RejectionCode::MandateDenied,
            "a mandate in the delegation chain has expired",
        ),
        ChainDeny::Amplification(_) => Rejection::new(
            RejectionCode::SubMandateAmplification,
            "a sub-mandate amplifies an ancestor in the delegation chain",
        ),
        ChainDeny::BrokenLinkage => Rejection::new(
            RejectionCode::NoAuthority,
            "a delegation-chain link has a foreign principal",
        ),
        ChainDeny::Cycle => Rejection::new(
            RejectionCode::NoAuthority,
            "the delegation chain revisits a mandate",
        ),
        ChainDeny::DepthExceeded => Rejection::new(
            RejectionCode::NoAuthority,
            "the delegation chain is deeper than the maximum",
        ),
    }
}

fn apply_delegate(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    _auth: &AuthReport,
    mandate: &Mandate,
) -> Result<(), Rejection> {
    if !identity_authorised(state, mandate.principal, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::NoAuthority,
            "only the principal may grant a mandate",
        ));
    }
    if let Some(parent_id) = mandate.parent {
        let parent = state.mandates.get(&parent_id).ok_or_else(|| {
            Rejection::new(
                RejectionCode::MandateMissing,
                "parent mandate does not exist",
            )
        })?;
        if state.revoked_mandates.contains(&parent_id) {
            return Err(Rejection::new(
                RejectionCode::MandateRevoked,
                "parent mandate was revoked",
            ));
        }
        if parent.delegate != mandate.principal {
            return Err(Rejection::new(
                RejectionCode::NoAuthority,
                "a sub-mandate's principal must be the parent mandate's delegate",
            ));
        }
        if !parent.delegatable {
            return Err(Rejection::new(
                RejectionCode::NoAuthority,
                "the parent mandate is not delegatable",
            ));
        }
        check_no_amplification(parent, mandate).map_err(|_| {
            Rejection::new(
                RejectionCode::SubMandateAmplification,
                "a sub-mandate may not grant more than its parent",
            )
        })?;
    }
    next.mandates.insert(mandate.id, mandate.clone());
    next.mandate_spent
        .entry(mandate.id)
        .or_insert(Quantity::ZERO);
    Ok(())
}

fn apply_revoke_mandate(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    _auth: &AuthReport,
    mandate_id: uvo_types::MandateId,
) -> Result<(), Rejection> {
    let mandate = state
        .mandates
        .get(&mandate_id)
        .ok_or_else(|| Rejection::new(RejectionCode::MandateMissing, "mandate does not exist"))?;
    if !identity_authorised(state, mandate.principal, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::NoAuthority,
            "only the principal may revoke a mandate",
        ));
    }
    next.revoked_mandates.insert(mandate_id);
    Ok(())
}

fn apply_bind_identity(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    identity: EntityId,
    root: Hash32,
    devices: &[DeviceId],
    via_recovery: bool,
) -> Result<(), Rejection> {
    if devices.is_empty() {
        return Err(Rejection::new(
            RejectionCode::InvalidIdentityUpdate,
            "an identity must keep at least one device",
        ));
    }
    match state.identities.get(&identity) {
        None => {
            // Creation: the founder device must be one of the declared devices
            // and must have signed (continuity starts here, as in HIDE Create).
            let self_authored = tx
                .signers
                .iter()
                .any(|signer| signer.identity == identity && devices.contains(&signer.device));
            if !self_authored {
                return Err(Rejection::new(
                    RejectionCode::InvalidIdentityUpdate,
                    "a founding bind must be signed by one of its own devices",
                ));
            }
            next.identities.insert(
                identity,
                IdentitySnapshot {
                    root,
                    devices: devices.to_vec(),
                    epoch: 0,
                },
            );
            Ok(())
        }
        Some(existing) => {
            if existing.root != root {
                return Err(Rejection::new(
                    RejectionCode::InvalidIdentityUpdate,
                    "the identity root may not change (recovery preserves it)",
                ));
            }
            let authorised = if via_recovery {
                // The recovery key authorised this at the identity layer; the
                // economic engine records that the new device set self-attests.
                tx.signers
                    .iter()
                    .any(|signer| signer.identity == identity && devices.contains(&signer.device))
            } else {
                // Ordinary update: a currently-trusted device must have signed.
                tx.signers
                    .iter()
                    .any(|signer| signer.identity == identity && existing.trusts(&signer.device))
            };
            if !authorised {
                return Err(Rejection::new(
                    RejectionCode::InvalidIdentityUpdate,
                    "the identity update is not authorised by a trusted device",
                ));
            }
            next.identities.insert(
                identity,
                IdentitySnapshot {
                    root,
                    devices: devices.to_vec(),
                    epoch: existing.epoch + 1,
                },
            );
            Ok(())
        }
    }
}

fn apply_lock(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    _auth: &AuthReport,
    objects: &[ObjectId],
    reason: &str,
    expires_at: Option<u64>,
) -> Result<(), Rejection> {
    if objects.is_empty() {
        return Err(Rejection::new(
            RejectionCode::ObjectNotFound,
            "a lock must cover at least one object",
        ));
    }
    // All covered objects must exist and share one owner, who must have signed.
    let mut holder: Option<EntityId> = None;
    for id in objects {
        let object = state.objects.get(id).ok_or_else(|| {
            Rejection::new(
                RejectionCode::ObjectNotFound,
                format!("object {id} does not exist"),
            )
        })?;
        match holder {
            None => holder = Some(object.owner),
            Some(existing) if existing != object.owner => {
                return Err(Rejection::new(
                    RejectionCode::NoAuthority,
                    "a lock may only cover objects with one owner",
                ))
            }
            _ => {}
        }
    }
    let holder = holder.expect("checked non-empty");
    if !identity_authorised(state, holder, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::NoAuthority,
            "only the owner may lock its objects",
        ));
    }
    let lock_id = Lock::derive_id(objects, holder, reason, tx.nonce);
    next.locks.insert(
        lock_id,
        Lock {
            id: lock_id,
            objects: objects.to_vec(),
            holder,
            reason: reason.to_owned(),
            expires_at,
        },
    );
    for id in objects {
        if let Some(object) = next.objects.get_mut(id) {
            object.lock = Some(lock_id);
        }
    }
    Ok(())
}

fn apply_unlock(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    _auth: &AuthReport,
    lock_id: uvo_types::LockId,
) -> Result<(), Rejection> {
    let lock = state
        .locks
        .get(&lock_id)
        .ok_or_else(|| Rejection::new(RejectionCode::LockNotFound, "lock does not exist"))?;
    if !identity_authorised(state, lock.holder, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::NotLockOwner,
            "only the lock holder may unlock",
        ));
    }
    let covered = lock.objects.clone();
    next.locks.remove(&lock_id);
    for id in covered {
        if let Some(object) = next.objects.get_mut(&id) {
            if object.lock == Some(lock_id) {
                object.lock = None;
            }
        }
    }
    Ok(())
}

/// LEASE: grant a time-bounded right of use over one object to a lessee.
///
/// The object is encumbered for the term by a `Lock` whose holder is the
/// **lessee**, so the lessee -- not the owner -- is the one who may release it
/// early (`apply_unlock` refuses any signer that is not the holder). The term is
/// mandatory, so a lease cannot be perpetual: that would be a transfer. Every
/// gate that consults `object.lock` (transfer, burn, consume, redeem, exchange,
/// lock) therefore refuses the object while the lease is active (INV-13).
fn apply_lease(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    object_id: ObjectId,
    lessee: EntityId,
    expires_at: u64,
) -> Result<(), Rejection> {
    encumbrance_prelude(
        state,
        tx,
        object_id,
        lessee,
        RejectionCode::LeaseToOwner,
        "a lease must name a counterparty other than the owner",
    )?;
    if expires_at <= tx.timestamp {
        return Err(Rejection::new(
            RejectionCode::LeaseExpired,
            "a lease's term must be in the future",
        ));
    }
    let lease_id = Lock::derive_id(&[object_id], lessee, "lease", tx.nonce);
    next.locks.insert(
        lease_id,
        Lock {
            id: lease_id,
            objects: vec![object_id],
            holder: lessee,
            reason: "lease".to_owned(),
            expires_at: Some(expires_at),
        },
    );
    if let Some(object) = next.objects.get_mut(&object_id) {
        object.lock = Some(lease_id);
    }
    Ok(())
}

/// The checks LEASE and PLEDGE share: the object MUST exist, belong to this
/// domain, be unspent and carry no **active** encumbrance; a signer MUST be its
/// owner; and the named counterparty MUST be a known identity other than the
/// owner (`to_owner_code` names the counterparty-must-differ failure, which the
/// two instructions word differently).
///
/// A lock reference naming a lock absent from the state counts as active
/// (fail-closed, matching `apply_transfer`); a lock whose `expires_at` has
/// passed counts as inactive, so an object may be encumbered again once an
/// earlier encumbrance has lapsed.
fn encumbrance_prelude(
    state: &State,
    tx: &Transaction,
    object_id: ObjectId,
    counterparty: EntityId,
    to_owner_code: RejectionCode,
    to_owner_message: &str,
) -> Result<(), Rejection> {
    let object = state.objects.get(&object_id).ok_or_else(|| {
        Rejection::new(
            RejectionCode::ObjectNotFound,
            format!("object {object_id} does not exist"),
        )
    })?;
    if object.domain != state.domain {
        return Err(Rejection::new(
            RejectionCode::DomainMismatch,
            format!("object {object_id} belongs to another domain"),
        ));
    }
    if object.state != ObjectState::Unspent {
        return Err(Rejection::new(
            RejectionCode::DoubleSpend,
            format!("object {object_id} is already spent"),
        ));
    }
    if let Some(lock_id) = object.lock {
        let active = state
            .locks
            .get(&lock_id)
            .is_none_or(|lock| lock.is_active(tx.timestamp));
        if active {
            return Err(Rejection::new(
                RejectionCode::ObjectLocked,
                format!("object {object_id} is already encumbered"),
            ));
        }
    }
    let owner = object.owner;
    if !identity_authorised(state, owner, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::NoAuthority,
            "only the owner may encumber its object",
        ));
    }
    require_known(state, counterparty)?;
    if counterparty == owner {
        return Err(Rejection::new(to_owner_code, to_owner_message));
    }
    Ok(())
}

/// PLEDGE: encumber one object as collateral in favour of a pledgee.
///
/// The object is encumbered with **no term** (a pledge does not lapse with time;
/// it is discharged by repayment, which the pledgee then acknowledges by
/// releasing it), and the recorded holder is the **pledgee** -- so
/// `apply_unlock` lets the pledgee release it and refuses everyone else,
/// including the owner. Supply, ownership and asset class are unchanged.
fn apply_pledge(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    object_id: ObjectId,
    pledgee: EntityId,
) -> Result<(), Rejection> {
    encumbrance_prelude(
        state,
        tx,
        object_id,
        pledgee,
        RejectionCode::PledgeToOwner,
        "a pledge must name a counterparty other than the owner",
    )?;
    let pledge_id = Lock::derive_id(&[object_id], pledgee, "pledge", tx.nonce);
    next.locks.insert(
        pledge_id,
        Lock {
            id: pledge_id,
            objects: vec![object_id],
            holder: pledgee,
            reason: "pledge".to_owned(),
            expires_at: None,
        },
    );
    if let Some(object) = next.objects.get_mut(&object_id) {
        object.lock = Some(pledge_id);
    }
    Ok(())
}

/// LEND: hand possession of one object to a borrower, recording the debt.
///
/// This is the instruction that makes LEASE and PLEDGE a family rather than the
/// same thing three times. Both of those **encumber**: the object stays in its
/// owner's hands and a `Lock` suspends it, so the counterparty may release the
/// encumbrance but can never spend the object. A LEND moves the object: the
/// borrower becomes its owner for the term and **may spend it**, because
/// possession is the whole point of a loan. What the engine keeps is the
/// obligation -- lender, borrower and term end, keyed by the object lent
/// (INV-13: an object under an outstanding loan cannot be lent again).
///
/// The loan is discharged by returning the object to its lender
/// (`discharge_repaid_loans`, called from `apply_transfer`), and until then a
/// borrower whose term has expired may not take on another loan. Nothing here
/// creates or destroys value: the transfer of possession is an ordinary change
/// of ownership, so supply and asset class are untouched.
fn apply_lend(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    object_id: ObjectId,
    borrower: EntityId,
    due: u64,
) -> Result<(), Rejection> {
    let object = state.objects.get(&object_id).ok_or_else(|| {
        Rejection::new(
            RejectionCode::ObjectNotFound,
            format!("object {object_id} does not exist"),
        )
    })?;
    if object.domain != state.domain {
        return Err(Rejection::new(
            RejectionCode::DomainMismatch,
            format!("object {object_id} belongs to another domain"),
        ));
    }
    if object.state != ObjectState::Unspent {
        return Err(Rejection::new(
            RejectionCode::DoubleSpend,
            format!("object {object_id} is already spent"),
        ));
    }
    if let Some(lock_id) = object.lock {
        let active = state
            .locks
            .get(&lock_id)
            .is_none_or(|lock| lock.is_active(tx.timestamp));
        if active {
            return Err(Rejection::new(
                RejectionCode::ObjectLocked,
                format!("object {object_id} is encumbered"),
            ));
        }
    }
    if state.loans.contains_key(&object_id) {
        return Err(Rejection::new(
            RejectionCode::ObjectOnLoan,
            format!("object {object_id} is already on loan"),
        ));
    }
    let lender = object.owner;
    if !identity_authorised(state, lender, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::NoAuthority,
            "only the owner may lend its object",
        ));
    }
    require_known(state, borrower)?;
    if borrower == lender {
        return Err(Rejection::new(
            RejectionCode::LendToOwner,
            "a loan must name a counterparty other than the owner",
        ));
    }
    if due <= tx.timestamp {
        return Err(Rejection::new(
            RejectionCode::LoanDue,
            "a loan's due date must be in the future",
        ));
    }
    let in_default = state
        .loans
        .values()
        .any(|loan| loan.borrower == borrower && loan.is_defaulted(tx.timestamp));
    if in_default {
        return Err(Rejection::new(
            RejectionCode::BorrowerInDefault,
            "the borrower has an outstanding loan past its due date",
        ));
    }

    if let Some(object) = next.objects.get_mut(&object_id) {
        object.owner = borrower;
    }
    next.loans.insert(
        object_id,
        Loan {
            lender,
            borrower,
            due,
        },
    );
    Ok(())
}

/// Discharge every loan the transfer just repaid.
///
/// A loan is repaid **in kind**: the borrower sends the object back, so the
/// lender ends up owning an object of the same asset class and amount. A
/// transfer mints new object ids, so the loan is keyed by the object it was
/// lent as and matched by destination and amount -- the outputs of a transfer
/// are always of the input's asset class, which conservation has already
/// enforced, so comparing the recipient and the quantity is enough. Spending the
/// object to anyone **other** than the lender is allowed and discharges nothing:
/// the debt survives the object, which is what a loan means.
fn discharge_repaid_loans(
    state: &State,
    next: &mut State,
    inputs: &[ObjectId],
    outputs: &[Output],
) {
    for object_id in inputs {
        let Some(loan) = state.loans.get(object_id) else {
            continue;
        };
        let Some(lent) = state.objects.get(object_id) else {
            continue;
        };
        let repaid = outputs
            .iter()
            .any(|output| output.to == loan.lender && output.amount == lent.amount);
        if repaid {
            next.loans.remove(object_id);
        }
    }
}

/// ATTEST: record a signed statement one identity publishes about another.
///
/// This is the first instruction whose subject is an **identity rather than an
/// object**, and the first that records a statement instead of moving or
/// encumbering value: it creates nothing, spends nothing and leaves ownership,
/// balances, supply and every other registry untouched. What it adds is the
/// statement itself, `(attester, subject, digest)`, in the attestations registry
/// under its derived id.
///
/// Authority is the whole gate. The **attester MUST be a signer** -- an
/// attestation nobody signed would be an assertion about someone made by no one
/// -- and both identities MUST be known to the domain, because a statement about
/// a stranger cannot be checked against anything. The `digest` is deliberately
/// opaque: the engine never interprets it, so the same instruction serves a
/// document hash, a HIDE transparency record or an application's own payload.
/// Recording the same triple twice is refused (`AttestationExists`) rather than
/// duplicated, which makes the registry a set of statements and lets a verifier
/// treat membership as proof that the statement was made.
fn apply_attest(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    attester: EntityId,
    subject: EntityId,
    digest: uvo_types::Hash32,
) -> Result<(), Rejection> {
    require_known(state, attester)?;
    require_known(state, subject)?;
    if !identity_authorised(state, attester, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::NoAuthority,
            "only the attester may attest",
        ));
    }
    let id = Attestation::derive_id(attester, subject, digest);
    if state.attestations.contains_key(&id) {
        return Err(Rejection::new(
            RejectionCode::AttestationExists,
            "this attestation is already recorded",
        ));
    }
    next.attestations.insert(
        id,
        Attestation {
            attester,
            subject,
            digest,
        },
    );
    Ok(())
}

/// PROVE: present a recorded attestation.
///
/// The only instruction whose effect is **entirely the transaction itself**. It
/// writes no registry, moves no value and returns no next state: what it does is
/// put a signed presentation of an attestation into the history, which is what a
/// verifier reads. That is why it takes `state` and `tx` and no `next` -- there
/// is nothing to mutate -- and why presenting the same attestation twice is not
/// an error: an attestation is recorded once (ATTEST, `AttestationExists`), but
/// it may be *shown* as often as its attester likes.
///
/// Two gates, in order. The attestation MUST be in the state
/// (`AttestationNotFound`), because presenting something nobody recorded proves
/// nothing; and a signer MUST be the attestation's attester (`NoAuthority`),
/// because a proof is the attester's own act. Note the asymmetry with ATTEST:
/// there the authority is over a *statement being created*, here over a
/// statement already made, and the engine reads the attester from the record
/// rather than from the body -- a body cannot name someone else's attestation as
/// its own.
fn apply_prove(
    state: &State,
    tx: &Transaction,
    attestation: uvo_types::Hash32,
) -> Result<(), Rejection> {
    let record = state.attestations.get(&attestation).ok_or_else(|| {
        Rejection::new(
            RejectionCode::AttestationNotFound,
            "the attestation is not recorded",
        )
    })?;
    if !identity_authorised(state, record.attester, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::NoAuthority,
            "only the attester may prove",
        ));
    }
    Ok(())
}

/// Resolve the objects a burn or consume covers. Each MUST exist, belong to
/// this domain, be unspent and carry no active lock (INV-13). An empty vector
/// is refused (`ObjectNotFound`, mirroring `LOCK`).
fn resolve_destroyable<'a>(
    state: &'a State,
    tx: &Transaction,
    objects: &[ObjectId],
) -> Result<Vec<&'a ValueObject>, Rejection> {
    if objects.is_empty() {
        return Err(Rejection::new(
            RejectionCode::ObjectNotFound,
            "a burn or consume must cover at least one object",
        ));
    }
    let mut resolved = Vec::with_capacity(objects.len());
    for id in objects {
        let object = state.objects.get(id).ok_or_else(|| {
            Rejection::new(
                RejectionCode::ObjectNotFound,
                format!("object {id} does not exist"),
            )
        })?;
        if object.domain != state.domain {
            return Err(Rejection::new(
                RejectionCode::DomainMismatch,
                format!("object {id} belongs to another domain"),
            ));
        }
        if object.state != ObjectState::Unspent {
            return Err(Rejection::new(
                RejectionCode::DoubleSpend,
                format!("object {id} is already spent"),
            ));
        }
        if let Some(lock_id) = object.lock {
            let active = state
                .locks
                .get(&lock_id)
                .is_none_or(|lock| lock.is_active(tx.timestamp));
            if active {
                return Err(Rejection::new(
                    RejectionCode::ObjectLocked,
                    format!("object {id} is locked"),
                ));
            }
        }
        resolved.push(object);
    }
    Ok(resolved)
}

/// BURN: destroy objects of one asset class, reducing its total supply.
///
/// Authorised by the asset class's issuer -- the mirror of `Issue` (INV-04).
/// Burning debits the issuer's liability in the accounting profile (UVO-0018b
/// R5); the engine only destroys the objects and so lowers `total_supply`.
/// Every object MUST be of one class (INV-14).
fn apply_burn(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    objects: &[ObjectId],
) -> Result<(), Rejection> {
    let resolved = resolve_destroyable(state, tx, objects)?;
    let mut asset: Option<AssetClassId> = None;
    for object in &resolved {
        match asset {
            None => asset = Some(object.asset),
            Some(class) if class != object.asset => {
                return Err(Rejection::new(
                    RejectionCode::AssetClassMismatch,
                    "a burn may only cover one asset class",
                ))
            }
            _ => {}
        }
    }
    let asset = asset.expect("resolved is non-empty");
    let class = state.assets.get(&asset).ok_or_else(|| {
        Rejection::new(
            RejectionCode::UnknownAsset,
            format!("asset class {asset} is not known"),
        )
    })?;
    let issuer = class.issuer.ok_or_else(|| {
        Rejection::new(
            RejectionCode::UnauthorizedBurn,
            "asset class declares no issuer, so nothing may burn",
        )
    })?;
    if !identity_authorised(state, issuer, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::UnauthorizedBurn,
            format!("only the issuer {issuer} may burn this asset"),
        ));
    }
    for id in objects {
        if let Some(object) = next.objects.get_mut(id) {
            object.state = ObjectState::Spent;
        }
    }
    Ok(())
}

/// CONSUME: extinguish owned objects by exercising the consume right over each.
///
/// Authorised by the common owner of the objects (`Right::Consume` over an owned
/// object, UVO-0006 §6). The objects are destroyed and the supply falls; the
/// accounting profile pairs the reduction against a right or a service.
fn apply_consume(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    objects: &[ObjectId],
) -> Result<(), Rejection> {
    let resolved = resolve_destroyable(state, tx, objects)?;
    let mut owner: Option<EntityId> = None;
    for object in &resolved {
        match owner {
            None => owner = Some(object.owner),
            Some(existing) if existing != object.owner => {
                return Err(Rejection::new(
                    RejectionCode::NoAuthority,
                    "a consume may only cover objects with one owner",
                ))
            }
            _ => {}
        }
    }
    let owner = owner.expect("resolved is non-empty");
    if !identity_authorised(state, owner, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::NoAuthority,
            "only the owner may consume its objects",
        ));
    }
    for id in objects {
        if let Some(object) = next.objects.get_mut(id) {
            object.state = ObjectState::Spent;
        }
    }
    Ok(())
}

/// REDEEM: honour a claim by returning its objects to the class's issuer.
///
/// A redemption is a **two-sided discharge of a claim**: the holder surrenders
/// it (exercising `Right::Redeem`, UVO-0006 §6) and the issuer accepts it back,
/// retiring its liability (the mirror of `Issue`, UVO-0018b R5). It is therefore
/// authorised by **both** a signer that is the common owner of the covered
/// objects **and** a signer that is the asset class's issuer -- the one
/// authorisation rule that distinguishes it from `BURN` (issuer only) and
/// `CONSUME` (owner only). The class MUST declare an issuer (a claim names a
/// counterparty). Every covered object MUST be of one class (INV-14); the
/// covered objects become `Spent`, so the class's supply falls by their sum
/// (`B > 0`, INV-01, INV-19).
fn apply_redeem(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    objects: &[ObjectId],
) -> Result<(), Rejection> {
    let resolved = resolve_destroyable(state, tx, objects)?;
    let mut asset: Option<AssetClassId> = None;
    let mut owner: Option<EntityId> = None;
    for object in &resolved {
        match asset {
            None => asset = Some(object.asset),
            Some(class) if class != object.asset => {
                return Err(Rejection::new(
                    RejectionCode::AssetClassMismatch,
                    "a redemption may only cover one asset class",
                ))
            }
            _ => {}
        }
        match owner {
            None => owner = Some(object.owner),
            Some(existing) if existing != object.owner => {
                return Err(Rejection::new(
                    RejectionCode::UnauthorizedRedemption,
                    "a redemption may only cover objects with one owner",
                ))
            }
            _ => {}
        }
    }
    let asset = asset.expect("resolved is non-empty");
    let owner = owner.expect("resolved is non-empty");
    let class = state.assets.get(&asset).ok_or_else(|| {
        Rejection::new(
            RejectionCode::UnknownAsset,
            format!("asset class {asset} is not known"),
        )
    })?;
    let issuer = class.issuer.ok_or_else(|| {
        Rejection::new(
            RejectionCode::UnauthorizedRedemption,
            "asset class declares no issuer, so nothing may be redeemed",
        )
    })?;
    // The holder must surrender the claim...
    if !identity_authorised(state, owner, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::UnauthorizedRedemption,
            format!("only the owner {owner} may surrender this claim"),
        ));
    }
    // ...and the issuer must honour it.
    if !identity_authorised(state, issuer, &tx.signers) {
        return Err(Rejection::new(
            RejectionCode::UnauthorizedRedemption,
            format!("only the issuer {issuer} may honour this claim"),
        ));
    }
    for id in objects {
        if let Some(object) = next.objects.get_mut(id) {
            object.state = ObjectState::Spent;
        }
    }
    Ok(())
}

/// Resolve, class-check and conserve one leg of an exchange.
///
/// Mirrors the input loop of `apply_transfer`: every input MUST exist, belong to
/// this domain, be unspent and carry no active lock; all inputs of the leg MUST
/// share one asset class (INV-14); and the leg's outputs MUST reconstruct
/// exactly the leg's inputs (INV-01). Returns the leg's asset class.
fn resolve_leg(
    state: &State,
    tx: &Transaction,
    inputs: &[ObjectId],
    outputs: &[Output],
) -> Result<AssetClassId, Rejection> {
    let mut total_in = Quantity::ZERO;
    let mut asset: Option<AssetClassId> = None;
    for input in inputs {
        let object = state.objects.get(input).ok_or_else(|| {
            Rejection::new(
                RejectionCode::ObjectNotFound,
                format!("object {input} does not exist"),
            )
        })?;
        if object.domain != state.domain {
            return Err(Rejection::new(
                RejectionCode::DomainMismatch,
                format!("object {input} belongs to another domain"),
            ));
        }
        if object.state != ObjectState::Unspent {
            return Err(Rejection::new(
                RejectionCode::DoubleSpend,
                format!("object {input} is already spent"),
            ));
        }
        if let Some(lock_id) = object.lock {
            let active = state
                .locks
                .get(&lock_id)
                .is_none_or(|lock| lock.is_active(tx.timestamp));
            if active {
                return Err(Rejection::new(
                    RejectionCode::ObjectLocked,
                    format!("object {input} is locked"),
                ));
            }
        }
        match asset {
            None => asset = Some(object.asset),
            Some(class) if class != object.asset => {
                return Err(Rejection::new(
                    RejectionCode::AssetClassMismatch,
                    "the inputs of one exchange leg belong to different asset classes",
                ))
            }
            _ => {}
        }
        total_in = total_in
            .checked_add(object.amount)
            .map_err(|_| Rejection::new(RejectionCode::ConservationViolation, "input overflow"))?;
    }
    let asset = asset.expect("the caller checked the leg is non-empty");

    let mut total_out = Quantity::ZERO;
    for output in outputs {
        require_known(state, output.to)?;
        if output.amount.is_zero() {
            return Err(Rejection::new(
                RejectionCode::ZeroAmount,
                "an output must be a positive amount",
            ));
        }
        total_out = total_out
            .checked_add(output.amount)
            .map_err(|_| Rejection::new(RejectionCode::ConservationViolation, "output overflow"))?;
    }
    if total_in != total_out {
        return Err(Rejection::new(
            RejectionCode::ConservationViolation,
            format!("a leg's inputs sum to {total_in} but its outputs sum to {total_out}"),
        ));
    }
    Ok(asset)
}

/// Authorise every input of one leg: its owner directly, or a `Transfer` mandate.
///
/// Identical to the mandate path of `apply_transfer`; only outputs that leave
/// the owner count against the mandate's limit.
fn authorise_leg(
    state: &State,
    tx: &Transaction,
    inputs: &[ObjectId],
    outputs: &[Output],
    new_spent: &mut BTreeMap<MandateId, Quantity>,
) -> Result<(), Rejection> {
    for input in inputs {
        let object = state
            .objects
            .get(input)
            .expect("resolved before authorisation; the state does not change");
        let owner = object.owner;
        if identity_authorised(state, owner, &tx.signers) {
            continue;
        }
        authorise_input_by_mandate(state, tx, owner, object.asset, outputs, new_spent)?;
    }
    Ok(())
}

/// EXCHANGE: an atomic two-sided swap.
///
/// Each leg conserves per asset class (INV-01, INV-14); every input of **both**
/// legs must be authorised (its owner, or a `Transfer` mandate) -- the joint
/// two-sided rule that distinguishes EXCHANGE from a `Transfer`. Both legs
/// commit or fail together (INV-06). Outputs are numbered with one global index
/// across the two legs, so two otherwise-equal outputs never collide.
fn apply_exchange(
    state: &State,
    next: &mut State,
    tx: &Transaction,
    leg_a: &Leg,
    leg_b: &Leg,
) -> Result<(), Rejection> {
    if leg_a.inputs.is_empty() || leg_b.inputs.is_empty() {
        return Err(Rejection::new(
            RejectionCode::EmptyTransfer,
            "an exchange has two legs, each with at least one input",
        ));
    }
    let asset_a = resolve_leg(state, tx, &leg_a.inputs, &leg_a.outputs)?;
    let asset_b = resolve_leg(state, tx, &leg_b.inputs, &leg_b.outputs)?;

    let mut new_spent = state.mandate_spent.clone();
    authorise_leg(state, tx, &leg_a.inputs, &leg_a.outputs, &mut new_spent)?;
    authorise_leg(state, tx, &leg_b.inputs, &leg_b.outputs, &mut new_spent)?;

    for id in leg_a.inputs.iter().chain(leg_b.inputs.iter()) {
        if let Some(object) = next.objects.get_mut(id) {
            object.state = ObjectState::Spent;
        }
    }
    let txid = tx.id();
    let mut index: u32 = 0;
    for output in &leg_a.outputs {
        add_exchange_output(next, asset_a, output, txid, index);
        index += 1;
    }
    for output in &leg_b.outputs {
        add_exchange_output(next, asset_b, output, txid, index);
        index += 1;
    }
    next.mandate_spent = new_spent;
    Ok(())
}

fn add_exchange_output(
    next: &mut State,
    asset: AssetClassId,
    output: &Output,
    txid: TxId,
    index: u32,
) {
    let object_id = derive_object_id(asset, output.amount, output.to, txid, index);
    next.objects.insert(
        object_id,
        ValueObject {
            id: object_id,
            asset,
            amount: output.amount,
            owner: output.to,
            domain: next.domain,
            lock: None,
            state: ObjectState::Unspent,
            created_by: txid,
            index,
        },
    );
}

/// The change in one identity's balance for one asset across a state pair.
pub fn delta(before: &State, after: &State, owner: EntityId, asset: AssetClassId) -> i128 {
    let a = before.balance_of(owner, asset).value() as i128;
    let b = after.balance_of(owner, asset).value() as i128;
    b - a
}

/// Total unspent supply across every asset class (audit helper).
pub fn total_supply_all(state: &State) -> Quantity {
    let mut total = Quantity::ZERO;
    for asset in state.assets.keys() {
        total = total
            .checked_add(state.total_supply(*asset))
            .expect("within bounds");
    }
    total
}

/// Convenience alias for the transaction id type used in tests.
pub type TransactionId = TxId;

#[cfg(test)]
mod tests {
    use super::*;
    use uvo_transaction::{SignerRef, TxBody};
    use uvo_types::{ChainId, DomainId};

    fn auth_for(signers: &[SignerRef]) -> AuthReport {
        let mut report = AuthReport::new();
        for signer in signers {
            report.mark_verified(signer.identity, signer.device);
        }
        report
    }

    fn signer(identity: u8, device: u8) -> SignerRef {
        SignerRef {
            identity: EntityId::from_bytes([identity; 32]),
            device: DeviceId::from_bytes([device; 32]),
        }
    }

    fn tx(domain: DomainId, body: TxBody, signers: Vec<SignerRef>) -> Transaction {
        Transaction {
            domain,
            chain: ChainId::from_bytes([1u8; 32]),
            timestamp: 0,
            nonce: 1,
            body,
            signers,
        }
    }

    #[test]
    fn replay_is_rejected() {
        let domain = DomainId::from_bytes([9u8; 32]);
        let mut state = State::new(domain);
        state.identities.insert(
            EntityId::from_bytes([1u8; 32]),
            IdentitySnapshot {
                root: Hash32::ZERO,
                devices: vec![DeviceId::from_bytes([2u8; 32])],
                epoch: 0,
            },
        );
        let t = tx(
            domain,
            TxBody::Unlock {
                lock: uvo_types::LockId::from_bytes([1u8; 32]),
            },
            vec![signer(1, 2)],
        );
        let report = auth_for(&t.signers);
        // First attempt fails for a different reason (no such lock), but the id
        // is only recorded on success — so drive a success path instead.
        let _ = apply(&state, &t, &report);
        // A transaction already in `applied` is a replay.
        state.applied.insert(t.id());
        assert_eq!(
            apply(&state, &t, &report).unwrap_err().code,
            RejectionCode::Replay
        );
    }

    #[test]
    fn missing_signature_is_rejected() {
        let domain = DomainId::from_bytes([9u8; 32]);
        let state = State::new(domain);
        let t = tx(
            domain,
            TxBody::Unlock {
                lock: uvo_types::LockId::from_bytes([1u8; 32]),
            },
            vec![signer(1, 2)],
        );
        let report = AuthReport::new();
        assert_eq!(
            apply(&state, &t, &report).unwrap_err().code,
            RejectionCode::SignatureMissing
        );
    }

    #[test]
    fn domain_mismatch_is_rejected() {
        let state = State::new(DomainId::from_bytes([1u8; 32]));
        let t = tx(
            DomainId::from_bytes([2u8; 32]),
            TxBody::Unlock {
                lock: uvo_types::LockId::from_bytes([1u8; 32]),
            },
            vec![signer(1, 2)],
        );
        let report = auth_for(&t.signers);
        assert_eq!(
            apply(&state, &t, &report).unwrap_err().code,
            RejectionCode::DomainMismatch
        );
    }
}
