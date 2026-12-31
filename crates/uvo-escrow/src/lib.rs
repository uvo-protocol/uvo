//! `uvo-escrow` — escrow and the conditional release, as a **protocol layer**
//! over the sixteen engine instructions (UVO-0012 §2.4).
//!
//! This crate adds nothing to the engine: no new `TxBody` variant, no new wire
//! discriminant and no new state field. It composes instructions the engine
//! already has — `BindIdentity`, `Delegate`, `Pledge` (an encumbrance whose
//! holder is a counterparty), `Unlock` and `Transfer` — into a first-class
//! escrow with a conditional release:
//!
//! * [`Escrow::open`] prepares the escrow on top of a [`uvo_state::State`] and
//!   returns a [`Plan`] — it **never mutates the state**; it returns the exact
//!   transactions to submit and verifies them against the current state first.
//! * an [`Escrow`] holds exactly one value object **for a payer** until a
//!   caller-supplied logical deadline resolves: the **arbiter** may release it
//!   to the payee or refund the payer **before** the deadline; **after** the
//!   deadline only the **payee** may claim it; an unclaimed escrow may be
//!   expired back to the payer.
//!
//! ## Why these instructions, and the one deviation from "Lock"
//!
//! The hold is an encumbrance: the object must be unspendable by **both**
//! parties while the escrow is open. `TxBody::Lock` cannot express that — the
//! engine's `apply_lock` always records the object's **owner** as the lock
//! holder, so the payer would remain able to unlock. The instruction whose
//! holder is a **third party** and which **does not lapse with time** is
//! `TxBody::Pledge`: it records a `Lock` whose holder is the named counterparty
//! with no term (`apply_pledge`), and `apply_unlock` authorises only that
//! holder. The escrow therefore uses `Pledge` to hold and `Unlock` to release —
//! the same `Lock`/`Unlock` mechanism the design asks for, through the one
//! instruction that can name a non-owner holder.
//!
//! ## What the engine enforces, and what this crate enforces
//!
//! * **The engine** enforces that the object is encumbered (nobody may spend it
//!   while it is held) and that whoever acts is the escrow identity (the lock
//!   holder), or a delegate the payer authorised (the release transfer goes
//!   through a `Transfer` mandate from the payer to the escrow identity).
//! * **This crate** enforces the *conditional* part — who may command the
//!   escrow identity and when — by refusing to produce a plan that violates the
//!   rule, and by re-checking every leg through [`uvo_execution::apply`] before
//!   returning it (INV-06 atomicity: a plan one of whose legs would be refused
//!   is never produced).
//!
//! Everything is deterministic: no clock, no float, no randomness. The deadline
//! is a caller-supplied logical tick, compared only against the `timestamp` of
//! the transactions the plan carries.

#![forbid(unsafe_code)]

use uvo_authority::{Mandate, Permission, Recipient};
use uvo_execution::{apply, AuthReport, RejectionCode};
use uvo_ownership::Lock;
use uvo_state::State;
use uvo_transaction::{Output, SignerRef, Transaction, TxBody};
use uvo_types::{
    AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, LockId, MandateId, ObjectId,
    Quantity, TxId,
};
use uvo_value::ObjectState;

/// The identifier of an escrow: a tagged hash over its defining parameters, so
/// two escrows with the same payer, payee, arbiter, object and nonce are the
/// same escrow and derive the same escrow identity.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EscrowId(Hash32);

impl EscrowId {
    /// Wrap a hash as an escrow id (a derived value, never chosen).
    pub const fn from_hash(hash: Hash32) -> Self {
        EscrowId(hash)
    }

    /// Borrow the raw bytes.
    pub fn as_bytes(&self) -> &[u8; uvo_types::HASH_LEN] {
        self.0.as_bytes()
    }

    /// Lower-case hexadecimal.
    pub fn to_hex(&self) -> String {
        self.0.to_hex()
    }
}

impl core::fmt::Display for EscrowId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl core::fmt::Debug for EscrowId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "EscrowId({})", &self.to_hex()[..16])
    }
}

/// Every escrow failure, as a typed variant with a stable name. No `unwrap` on
/// the value path returns one of these instead.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EscrowError {
    /// A party named by the parameters is not a registered identity.
    UnknownParty(EntityId),
    /// A party's declared device is not trusted by that identity.
    PartyDeviceNotTrusted {
        /// The party.
        identity: EntityId,
        /// The device that is not trusted.
        device: DeviceId,
    },
    /// The payer, payee and arbiter MUST be distinct identities.
    PartiesNotDistinct,
    /// The object named by the parameters does not exist.
    ObjectNotFound(ObjectId),
    /// The object is not owned by the payer.
    ObjectNotOwnedByPayer {
        /// The object.
        object: ObjectId,
        /// Its actual owner.
        owner: EntityId,
    },
    /// The object lives in another domain (INV-10, INV-20).
    ObjectDomainMismatch(ObjectId),
    /// The object was already spent (INV-02): it cannot be escrowed.
    ObjectUnavailable(ObjectId),
    /// The object already carries an active escrow (or any active encumbrance);
    /// it is **held** and cannot be held twice.
    EscrowHeld(ObjectId),
    /// The escrow amount is zero; an escrow holds a positive value.
    ZeroAmount,
    /// The deadline is not strictly after the escrow opens; a deadline MUST be
    /// in the future of its own opening (no clock: both are logical ticks).
    DeadlineNotFuture {
        /// The requested deadline.
        deadline: u64,
        /// The logical time the escrow would open at.
        opens_at: u64,
    },
    /// The escrow is no longer open (released, refunded or expired) and can
    /// never be reopened.
    EscrowClosed(EscrowId),
    /// Only the arbiter may act on an open escrow before its deadline.
    NotArbiter(EntityId),
    /// The arbiter may not act at or after the deadline; only the payee may
    /// claim then.
    EscrowExpired {
        /// The deadline.
        deadline: u64,
        /// The logical time of the attempt.
        at: u64,
    },
    /// The payee may claim only at or after the deadline.
    NotYetExpired {
        /// The deadline.
        deadline: u64,
        /// The logical time of the attempt.
        at: u64,
    },
    /// A leg of the plan would be refused by [`uvo_execution::apply`]; the plan
    /// is therefore not produced (INV-06 atomicity).
    PlanRefused {
        /// The engine's rejection code for the offending leg.
        code: RejectionCode,
        /// The engine's human-readable detail.
        detail: String,
    },
}

impl core::fmt::Display for EscrowError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            EscrowError::UnknownParty(id) => write!(f, "unknown party {id}"),
            EscrowError::PartyDeviceNotTrusted { identity, device } => {
                write!(f, "device {device} is not trusted by {identity}")
            }
            EscrowError::PartiesNotDistinct => {
                f.write_str("the payer, payee and arbiter must be distinct identities")
            }
            EscrowError::ObjectNotFound(object) => write!(f, "object {object} does not exist"),
            EscrowError::ObjectNotOwnedByPayer { object, owner } => {
                write!(f, "object {object} is owned by {owner}, not by the payer")
            }
            EscrowError::ObjectDomainMismatch(object) => {
                write!(f, "object {object} belongs to another domain")
            }
            EscrowError::ObjectUnavailable(object) => {
                write!(f, "object {object} is already spent")
            }
            EscrowError::EscrowHeld(object) => {
                write!(f, "object {object} is already held by an active escrow")
            }
            EscrowError::ZeroAmount => f.write_str("an escrow must hold a positive amount"),
            EscrowError::DeadlineNotFuture { deadline, opens_at } => write!(
                f,
                "deadline {deadline} is not after the opening tick {opens_at}"
            ),
            EscrowError::EscrowClosed(id) => write!(f, "escrow {id} is closed"),
            EscrowError::NotArbiter(id) => {
                write!(f, "{id} is not the arbiter of this escrow")
            }
            EscrowError::EscrowExpired { deadline, at } => write!(
                f,
                "the escrow expired at {deadline}; the arbiter may not act at {at}"
            ),
            EscrowError::NotYetExpired { deadline, at } => write!(
                f,
                "the escrow deadline {deadline} has not been reached at {at}"
            ),
            EscrowError::PlanRefused { code, detail } => {
                write!(f, "the plan would be refused: {code}: {detail}")
            }
        }
    }
}

impl std::error::Error for EscrowError {}

/// Whether an escrow is still holding its object.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EscrowStatus {
    /// The object is held: owned by the payer, unspent and encumbered by the
    /// escrow lock.
    Open,
    /// The escrow has resolved (released, refunded or expired) — or its object
    /// is gone. It can never reopen.
    Closed,
}

/// Which transition a [`Plan`] performs. Recorded so a caller can label an
/// emitted plan without re-deriving it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Transition {
    /// Establish the escrow (bind the escrow identity, grant the mandate,
    /// pledge the object).
    Open,
    /// The arbiter releases the object to the payee (before the deadline).
    Release,
    /// The arbiter refunds the object to the payer by removing the hold
    /// (before the deadline).
    Refund,
    /// The payee claims the object at or after the deadline.
    Claim,
    /// After the deadline an unclaimed escrow is released back to the payer.
    Expire,
}

/// The parameters of a new escrow. The caller supplies the three parties, the
/// object to hold, the action devices, a unique nonce, the opening logical tick
/// and the deadline (a logical tick strictly after the opening).
#[derive(Clone, Debug)]
pub struct Params {
    /// The payer: the object's owner and the principal of the release mandate.
    pub payer: EntityId,
    /// The party that receives the object on a release or a claim.
    pub payee: EntityId,
    /// The party that may release or refund before the deadline.
    pub arbiter: EntityId,
    /// The device of `payer` that signs the opening transactions.
    pub payer_device: DeviceId,
    /// The device of `payee` that signs a claim.
    pub payee_device: DeviceId,
    /// The device of `arbiter` that signs a release or refund.
    pub arbiter_device: DeviceId,
    /// The value object to hold.
    pub object: ObjectId,
    /// The chain the escrow transactions are addressed to.
    pub chain: ChainId,
    /// A unique nonce for this escrow (distinguishes two escrows over the same
    /// object and parties, and seeds the escrow lock).
    pub nonce: u64,
    /// The logical time the escrow opens (the `timestamp` of the opening
    /// transactions — never a wall clock).
    pub opens_at: u64,
    /// The logical time at which only the payee may claim.
    pub deadline: u64,
}

/// An escrow: the hold of one value object for a payer until a logical deadline
/// resolves. Obtain one from [`Escrow::open`] (via [`Plan::escrow`]); it is a
/// value description that reads a [`State`] but never mutates it.
#[derive(Clone, Debug)]
pub struct Escrow {
    id: EscrowId,
    domain: DomainId,
    chain: ChainId,
    object: ObjectId,
    asset: AssetClassId,
    amount: Quantity,
    payer: EntityId,
    payee: EntityId,
    arbiter: EntityId,
    payer_device: DeviceId,
    payee_device: DeviceId,
    arbiter_device: DeviceId,
    identity: EntityId,
    device: DeviceId,
    root: Hash32,
    lock: LockId,
    mandate: MandateId,
    opens_at: u64,
    deadline: u64,
    nonce: u64,
}

impl Escrow {
    /// The escrow id (the derived identifier of this escrow).
    pub fn id(&self) -> EscrowId {
        self.id
    }

    /// The held value object.
    pub fn object(&self) -> ObjectId {
        self.object
    }

    /// The payer.
    pub fn payer(&self) -> EntityId {
        self.payer
    }

    /// The payee.
    pub fn payee(&self) -> EntityId {
        self.payee
    }

    /// The arbiter.
    pub fn arbiter(&self) -> EntityId {
        self.arbiter
    }

    /// The deadline (a logical tick).
    pub fn deadline(&self) -> u64 {
        self.deadline
    }

    /// The logical tick the escrow opened at.
    pub fn opened_at(&self) -> u64 {
        self.opens_at
    }

    /// The escrow identity: the derived, single identity that is the holder of
    /// the encumbrance and the delegate of the release mandate. The engine sees
    /// one actor, which is what makes a conditional release expressible at all.
    pub fn identity(&self) -> EntityId {
        self.identity
    }

    /// The escrow lock (the encumbrance that holds the object).
    pub fn lock(&self) -> LockId {
        self.lock
    }

    /// The release mandate (the payer's grant of `Transfer` to the escrow
    /// identity, bound to this object's asset and to the payee).
    pub fn mandate(&self) -> MandateId {
        self.mandate
    }

    /// The status of the escrow, **read from the state** (never trusted from
    /// the caller): open while the object is owned by the payer, unspent and
    /// encumbered by this escrow's lock; closed otherwise.
    pub fn status(&self, state: &State) -> EscrowStatus {
        let held = state.objects.get(&self.object).is_some_and(|object| {
            object.state == ObjectState::Unspent
                && object.owner == self.payer
                && object.lock == Some(self.lock)
        }) && state.locks.contains_key(&self.lock);
        if held {
            EscrowStatus::Open
        } else {
            EscrowStatus::Closed
        }
    }

    /// True while the escrow is open.
    pub fn is_open(&self, state: &State) -> bool {
        self.status(state) == EscrowStatus::Open
    }

    /// Plan the opening of an escrow: bind the derived escrow identity, grant
    /// the payer's release mandate and pledge the object to the escrow
    /// identity. Every leg is verified against `state` through
    /// [`uvo_execution::apply`]; the state is never mutated here.
    pub fn open(state: &State, params: Params) -> Result<Plan, EscrowError> {
        let escrow = Self::resolve(state, &params)?;

        let device = escrow.device;
        let identity = escrow.identity;

        // 1 — Bind the escrow identity (founding bind: its own derived device
        //     signs and is in the declared set).
        let bind = escrow.transaction(
            params.opens_at,
            params.nonce,
            TxBody::BindIdentity {
                identity,
                root: escrow.root,
                devices: vec![device],
                via_recovery: false,
            },
            vec![SignerRef { identity, device }],
        );

        // 2 — The payer grants the escrow identity a bounded `Transfer`
        //     mandate: this asset, at most this amount, to the payee only.
        let mandate = escrow.mandate_body();
        let delegate = escrow.transaction(
            params.opens_at,
            params.nonce.wrapping_add(1),
            TxBody::Delegate { mandate },
            vec![SignerRef {
                identity: escrow.payer,
                device: escrow.payer_device,
            }],
        );

        // 3 — The payer pledges the object to the escrow identity: the hold.
        let pledge = escrow.transaction(
            params.opens_at,
            params.nonce,
            TxBody::Pledge {
                object: escrow.object,
                pledgee: identity,
            },
            vec![SignerRef {
                identity: escrow.payer,
                device: escrow.payer_device,
            }],
        );

        let transactions = vec![bind, delegate, pledge];
        dry_run(state, &transactions)?;
        Ok(Plan {
            escrow,
            transition: Transition::Open,
            transactions,
        })
    }

    /// Plan a release: the **arbiter**, acting **before** the deadline, moves
    /// the object to the payee (unlock, then transfer through the mandate).
    pub fn release(&self, state: &State, by: EntityId, at: u64) -> Result<Plan, EscrowError> {
        self.require_open(state)?;
        if by != self.arbiter {
            return Err(EscrowError::NotArbiter(by));
        }
        if at >= self.deadline {
            return Err(EscrowError::EscrowExpired {
                deadline: self.deadline,
                at,
            });
        }
        self.release_plan(
            state,
            Transition::Release,
            self.arbiter,
            self.arbiter_device,
            at,
        )
    }

    /// Plan a refund: the **arbiter**, acting **before** the deadline, removes
    /// the hold so the object stays with the payer.
    pub fn refund(&self, state: &State, by: EntityId, at: u64) -> Result<Plan, EscrowError> {
        self.require_open(state)?;
        if by != self.arbiter {
            return Err(EscrowError::NotArbiter(by));
        }
        if at >= self.deadline {
            return Err(EscrowError::EscrowExpired {
                deadline: self.deadline,
                at,
            });
        }
        let unlock = self.unlock_transaction(
            at,
            vec![
                SignerRef {
                    identity: self.identity,
                    device: self.device,
                },
                SignerRef {
                    identity: self.arbiter,
                    device: self.arbiter_device,
                },
            ],
        );
        let transactions = vec![unlock];
        dry_run(state, &transactions)?;
        Ok(Plan {
            escrow: self.clone(),
            transition: Transition::Refund,
            transactions,
        })
    }

    /// Plan a claim: the **payee**, at or after the deadline, moves the object
    /// to itself (unlock, then transfer through the mandate).
    pub fn claim(&self, state: &State, at: u64) -> Result<Plan, EscrowError> {
        self.require_open(state)?;
        if at < self.deadline {
            return Err(EscrowError::NotYetExpired {
                deadline: self.deadline,
                at,
            });
        }
        self.release_plan(state, Transition::Claim, self.payee, self.payee_device, at)
    }

    /// Plan an expiry: at or after the deadline an unclaimed escrow is released
    /// back to the payer by removing the hold. Permissionless (no party need
    /// act); the object simply returns to its owner.
    pub fn expire(&self, state: &State, at: u64) -> Result<Plan, EscrowError> {
        self.require_open(state)?;
        if at < self.deadline {
            return Err(EscrowError::NotYetExpired {
                deadline: self.deadline,
                at,
            });
        }
        let unlock = self.unlock_transaction(
            at,
            vec![SignerRef {
                identity: self.identity,
                device: self.device,
            }],
        );
        let transactions = vec![unlock];
        dry_run(state, &transactions)?;
        Ok(Plan {
            escrow: self.clone(),
            transition: Transition::Expire,
            transactions,
        })
    }

    /// The shared release/claim plan: unlock the object, then transfer it to
    /// the payee through the mandate, both signed by the escrow identity and by
    /// the acting party.
    fn release_plan(
        &self,
        state: &State,
        transition: Transition,
        actor: EntityId,
        actor_device: DeviceId,
        at: u64,
    ) -> Result<Plan, EscrowError> {
        let signers = vec![
            SignerRef {
                identity: self.identity,
                device: self.device,
            },
            SignerRef {
                identity: actor,
                device: actor_device,
            },
        ];
        let unlock = self.unlock_transaction(at, signers.clone());
        let transfer = self.transaction(
            at,
            self.nonce.wrapping_add(2),
            TxBody::Transfer {
                inputs: vec![self.object],
                outputs: vec![Output {
                    to: self.payee,
                    amount: self.amount,
                }],
                memo: None,
            },
            signers,
        );
        let transactions = vec![unlock, transfer];
        dry_run(state, &transactions)?;
        Ok(Plan {
            escrow: self.clone(),
            transition,
            transactions,
        })
    }

    fn require_open(&self, state: &State) -> Result<(), EscrowError> {
        if self.is_open(state) {
            Ok(())
        } else {
            Err(EscrowError::EscrowClosed(self.id))
        }
    }

    fn unlock_transaction(&self, at: u64, signers: Vec<SignerRef>) -> Transaction {
        self.transaction(
            at,
            self.nonce.wrapping_add(3),
            TxBody::Unlock { lock: self.lock },
            signers,
        )
    }

    fn transaction(
        &self,
        timestamp: u64,
        nonce: u64,
        body: TxBody,
        signers: Vec<SignerRef>,
    ) -> Transaction {
        Transaction {
            domain: self.domain,
            chain: self.chain,
            timestamp,
            nonce,
            body,
            signers,
        }
    }

    fn mandate_body(&self) -> Mandate {
        Mandate {
            id: MandateId::ZERO,
            principal: self.payer,
            delegate: self.identity,
            permissions: vec![Permission::Transfer],
            limit: Some(self.amount),
            asset: Some(self.asset),
            domain: self.domain,
            recipients: Recipient::Only(vec![self.payee]),
            valid_from: 0,
            expires_at: None,
            nonce: self.nonce,
            delegatable: false,
            parent: None,
        }
        .with_id()
    }

    /// Validate the parameters against `state` and derive the escrow identity,
    /// the lock and the mandate.
    fn resolve(state: &State, params: &Params) -> Result<Escrow, EscrowError> {
        for party in [params.payer, params.payee, params.arbiter] {
            if !state.identities.contains_key(&party) {
                return Err(EscrowError::UnknownParty(party));
            }
        }
        for (identity, device) in [
            (params.payer, params.payer_device),
            (params.payee, params.payee_device),
            (params.arbiter, params.arbiter_device),
        ] {
            if !state
                .identities
                .get(&identity)
                .is_some_and(|snapshot| snapshot.trusts(&device))
            {
                return Err(EscrowError::PartyDeviceNotTrusted { identity, device });
            }
        }
        if params.payer == params.payee
            || params.payer == params.arbiter
            || params.payee == params.arbiter
        {
            return Err(EscrowError::PartiesNotDistinct);
        }
        let object = state
            .objects
            .get(&params.object)
            .ok_or(EscrowError::ObjectNotFound(params.object))?;
        if object.domain != state.domain {
            return Err(EscrowError::ObjectDomainMismatch(params.object));
        }
        if object.state != ObjectState::Unspent {
            return Err(EscrowError::ObjectUnavailable(params.object));
        }
        if object.owner != params.payer {
            return Err(EscrowError::ObjectNotOwnedByPayer {
                object: params.object,
                owner: object.owner,
            });
        }
        if object.lock.is_some() {
            return Err(EscrowError::EscrowHeld(params.object));
        }
        if object.amount.is_zero() {
            return Err(EscrowError::ZeroAmount);
        }
        if params.deadline <= params.opens_at {
            return Err(EscrowError::DeadlineNotFuture {
                deadline: params.deadline,
                opens_at: params.opens_at,
            });
        }

        let id = EscrowId(uvo_crypto::tagged_hash(
            b"UVO/1.0 escrow",
            &[
                params.payer.as_bytes(),
                params.payee.as_bytes(),
                params.arbiter.as_bytes(),
                params.object.as_bytes(),
                &params.nonce.to_be_bytes(),
            ],
        ));
        let identity = EntityId::from_hash(uvo_crypto::tagged_hash(
            b"UVO/1.0 escrow identity",
            &[id.as_bytes()],
        ));
        // The escrow identity is created once and never again: if it is already
        // bound, this escrow was opened before and has resolved (or is open).
        // A closed escrow therefore can never reopen.
        if state.identities.contains_key(&identity) {
            return Err(EscrowError::EscrowClosed(id));
        }
        let device = DeviceId::from_hash(uvo_crypto::tagged_hash(
            b"UVO/1.0 escrow device",
            &[id.as_bytes()],
        ));
        let root = uvo_crypto::tagged_hash(b"UVO/1.0 escrow root", &[id.as_bytes()]);
        // The lock the engine derives for PLEDGE: reason "pledge", the pledge
        // transaction's nonce, and the escrow identity as holder.
        let lock = Lock::derive_id(&[params.object], identity, "pledge", params.nonce);

        let mandate = Mandate {
            id: MandateId::ZERO,
            principal: params.payer,
            delegate: identity,
            permissions: vec![Permission::Transfer],
            limit: Some(object.amount),
            asset: Some(object.asset),
            domain: state.domain,
            recipients: Recipient::Only(vec![params.payee]),
            valid_from: 0,
            expires_at: None,
            nonce: params.nonce,
            delegatable: false,
            parent: None,
        }
        .with_id();

        Ok(Escrow {
            id,
            domain: state.domain,
            chain: params.chain,
            object: params.object,
            asset: object.asset,
            amount: object.amount,
            payer: params.payer,
            payee: params.payee,
            arbiter: params.arbiter,
            payer_device: params.payer_device,
            payee_device: params.payee_device,
            arbiter_device: params.arbiter_device,
            identity,
            device,
            root,
            lock,
            mandate: mandate.id,
            opens_at: params.opens_at,
            deadline: params.deadline,
            nonce: params.nonce,
        })
    }
}

/// A set of transactions that moves an escrow from its current state to the
/// next one. A `Plan` is a value: the crate never mutates a [`State`] to
/// produce it, it verifies every leg against the state through
/// [`uvo_execution::apply`], and it returns the exact transactions to submit.
#[derive(Clone, Debug)]
pub struct Plan {
    escrow: Escrow,
    transition: Transition,
    transactions: Vec<Transaction>,
}

impl Plan {
    /// The escrow this plan belongs to.
    pub fn escrow(&self) -> &Escrow {
        &self.escrow
    }

    /// Which transition the plan performs.
    pub fn transition(&self) -> Transition {
        self.transition
    }

    /// The transactions to submit, in order.
    pub fn transactions(&self) -> &[Transaction] {
        &self.transactions
    }

    /// Re-verify the plan against `state` (every leg through
    /// [`uvo_execution::apply`]) and return the transactions to submit. A plan
    /// whose state has drifted so a leg would be refused is not produced.
    pub fn submit(&self, state: &State) -> Result<Vec<Transaction>, EscrowError> {
        dry_run(state, &self.transactions)?;
        Ok(self.transactions.clone())
    }

    /// Verify the plan against `state` without returning it.
    pub fn verify(&self, state: &State) -> Result<(), EscrowError> {
        dry_run(state, &self.transactions)
    }

    /// Apply the plan to a **clone** of `state` and return the resulting state
    /// and the ids of the transactions that were accepted. The caller's state
    /// is untouched; this is a convenience for callers that want the successor
    /// state without re-implementing the loop.
    pub fn apply(&self, state: &State) -> Result<(State, Vec<TxId>), EscrowError> {
        let mut current = state.clone();
        let mut ids = Vec::with_capacity(self.transactions.len());
        for transaction in &self.transactions {
            let report = auth_for(&transaction.signers);
            match apply(&current, transaction, &report) {
                Ok(next) => {
                    ids.push(transaction.id());
                    current = next;
                }
                Err(rejection) => {
                    return Err(EscrowError::PlanRefused {
                        code: rejection.code,
                        detail: rejection.detail,
                    })
                }
            }
        }
        Ok((current, ids))
    }
}

/// Build an [`AuthReport`] that marks every declared signer verified. The crate
/// is not the signature verifier (that is HIDE's job); the report stands in for
/// "each signer's hybrid signature was verified".
fn auth_for(signers: &[SignerRef]) -> AuthReport {
    let mut report = AuthReport::new();
    for signer in signers {
        report.mark_verified(signer.identity, signer.device);
    }
    report
}

/// Run a plan's transactions against `state` **without committing** and refuse
/// the plan if any leg is rejected (INV-06: a plan one of whose legs would be
/// refused is never produced).
fn dry_run(state: &State, transactions: &[Transaction]) -> Result<(), EscrowError> {
    let mut current = state.clone();
    for transaction in transactions {
        let report = auth_for(&transaction.signers);
        match apply(&current, transaction, &report) {
            Ok(next) => current = next,
            Err(rejection) => {
                return Err(EscrowError::PlanRefused {
                    code: rejection.code,
                    detail: rejection.detail,
                })
            }
        }
    }
    Ok(())
}
