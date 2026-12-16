//! Commitment-preserving compaction: spent tombstones and the applied set.
//!
//! A [`State`] grows without bound: every applied transaction leaves one object
//! tombstone (`ObjectState::Spent` in `objects`) and, for spend-like
//! instructions, a redundant id in `applied`. This module compacts both without
//! changing what the economic engine accepts or refuses.
//!
//! # What a spent tombstone is asked
//!
//! The compaction keeps exactly the facts about a spent object that every query
//! `uvo_execution::apply` makes still depends on. The census (every read site in
//! `crates/uvo-execution/src/lib.rs`):
//!
//! | Query site | Facts it reads of a possibly-spent object |
//! |---|---|
//! | `apply_transfer`, `apply_exchange` (`resolve_leg`), `encumbrance_prelude` (LEASE/PLEDGE), `apply_lend`, `resolve_destroyable` (BURN/CONSUME/REDEEM) | presence, `domain`, `state` (in that guard order: `ObjectNotFound`, `DomainMismatch`, `DoubleSpend`) |
//! | `apply_lock` | presence, `owner` — it does not consult `state`, so a spent object can still be encumbered |
//! | `apply_unlock` | presence and the object's `lock` field — the mutation only clears the field, so a materialised tombstone (whose `lock` is `None`) converges with the original |
//! | `balance_of`, `total_supply` | `owner`, `asset`, `state` — but the sum only counts objects that are `Unspent` |
//! | `discharge_repaid_loans` | only the inputs of the transaction under application, which are validated unspent before this point |
//!
//! `asset`, `amount`, `created_by` and `index` of a **spent** object are read by
//! no engine path: the guard order returns at `DoubleSpend` before any of them
//! matters. [`CompactedState::materialise`] therefore restores a tombstone as a
//! `ValueObject` whose `asset`, `amount`, `created_by` are the canonical zero
//! and whose `index` is `0` — the materialised state is **decision-equivalent**,
//! not byte-equal, and [`SnapshotAnchor::source`] pins the commitment of the
//! state it was compacted from.
//!
//! # The applied set
//!
//! An entry in `applied` is refused as `Replay` (INV-12). Dropping the entry of
//! a **spend-like** transaction (a `Transfer`, `Burn`, `Consume`, `Redeem` or
//! `Exchange`, each of which sets every input to `Spent`) is safe because the
//! tombstone mechanism refuses the replay instead, with `DoubleSpend`, before
//! any mutation: a replayed `Transfer` on a compacted state walks
//! domain → `DoubleSpend` on its first input. Dropping the entry of a
//! **creation-like** transaction is NOT safe — a replayed `Issue` would reinsert
//! an object (its id derives from `tx.id()`, so a replay recreates the very
//! object, and a spent object would be resurrected) — so those ids are kept.
//! [`CompactPlan`] carries the caller-proven droppable ids; this crate never
//! decides droppability itself (it cannot: it holds no transaction bodies), and
//! ids not in the plan's set are kept. The precondition the caller must have
//! established — *the id names a spend-like transaction that was accepted, and
//! its body is known* — belongs to whoever builds the plan (the storage layer's
//! log-based helper); fail-closed behaviour for ids whose transaction is not in
//! the log is to keep them.
//!
//! # The anchor
//!
//! [`SnapshotAnchor`] records the commitment of the state at snapshot time
//! ([`SnapshotAnchor::source`]), the commitment of the compacted representation
//! ([`SnapshotAnchor::compacted`]), a domain-separated digest over the full
//! applied set, and the three counts. [`SnapshotAnchor::verify_compacted`]
//! re-derives the compacted commitment; [`SnapshotAnchor::verify_source`]
//! recompacts the state under the same plan and re-derives the whole anchor, so
//! a snapshot's provenance is checkable whenever the pre-compaction state (or a
//! state that must have been it) is available, and its integrity is checkable
//! from the anchor alone.

use crate::{Attestation, IdentitySnapshot, State};
use std::collections::{BTreeMap, BTreeSet};
use uvo_authority::Mandate;
use uvo_format::{Decode, Encode, MapReader};
use uvo_ownership::{Loan, Lock};
use uvo_types::{
    AssetClassId, DomainId, EntityId, Hash32, LockId, MandateId, ObjectId, Quantity, TxId, UvoError,
};
use uvo_value::{AssetClass, ObjectState, ValueObject};

/// The facts a spent object's tombstone must keep, because some query the
/// engine makes still answers with them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SpentFacts {
    /// The tombstone's domain. `None` means "the same as the snapshot's own
    /// domain", which is the case for every object a conforming engine wrote
    /// (the only way a foreign-domain object enters `objects` is direct
    /// construction or a hand-written encoding). `Some(d)` when `d` is anything
    /// else — the engine refuses such an object's consumption with
    /// `DomainMismatch` *before* `DoubleSpend`, so the value is observable.
    pub domain: Option<DomainId>,
    /// The identity that owned the object when it was spent. `apply_lock` reads
    /// it, so it is not recoverable from anywhere else.
    pub owner: EntityId,
}

impl Encode for SpentFacts {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(2);
        encoder.uint(1);
        self.domain.encode(encoder);
        encoder.uint(2);
        self.owner.encode(encoder);
    }
}

impl Decode for SpentFacts {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut domain = None;
        let mut owner = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => domain = Some(Option::<DomainId>::decode(decoder)?),
                2 => owner = Some(EntityId::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown SpentFacts field")),
            }
        }
        reader.finish()?;
        Ok(SpentFacts {
            domain: domain.ok_or(UvoError::MissingField("SpentFacts.domain"))?,
            owner: owner.ok_or(UvoError::MissingField("SpentFacts.owner"))?,
        })
    }
}

/// Which applied ids a compaction may drop.
///
/// The plan is the caller's proof obligation, not this crate's: an id may be
/// listed here only when it names a spend-like transaction (one that spends at
/// least one object — `Transfer`, `Burn`, `Consume`, `Redeem`, `Exchange`) that
/// the engine accepted, because every such replay is refused by the tombstone
/// mechanism (`DoubleSpend`) before any mutation. Ids outside the plan — every
/// creation-like id, and every id whose transaction the caller cannot present —
/// are kept and keep refusing replays as `Replay`.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct CompactPlan {
    droppable: BTreeSet<TxId>,
}

impl CompactPlan {
    /// A plan that drops nothing: the compacted form then keeps the whole
    /// applied set, and every replay is refused exactly as on the original
    /// state.
    pub fn keep_all() -> CompactPlan {
        CompactPlan {
            droppable: BTreeSet::new(),
        }
    }

    /// A plan that drops `ids` from the applied set. Constructing the plan is
    /// the caller's assertion that each id satisfies the precondition in the
    /// type documentation; ids that are not in the state's applied set are
    /// ignored when the plan is applied.
    pub fn drop_applied<I: IntoIterator<Item = TxId>>(ids: I) -> CompactPlan {
        CompactPlan {
            droppable: ids.into_iter().collect(),
        }
    }

    /// True when the plan drops `id`.
    pub fn is_droppable(&self, id: &TxId) -> bool {
        self.droppable.contains(id)
    }

    /// The ids the plan drops.
    pub fn droppable(&self) -> &BTreeSet<TxId> {
        &self.droppable
    }
}

/// A state with every spent tombstone reduced to its [`SpentFacts`] and every
/// droppable applied id removed.
///
/// `objects` holds only `Unspent` objects (full fidelity: they are still
/// spendable and every field is live); the spent ones live in `spent`. Every
/// other registry is carried verbatim, because every one of them is read by the
/// engine without regard to objects having been spent (locks and loans may
/// still reference spent object ids). The construction is a pure function of
/// `(state, plan)`; the encoding is canonical CBOR with the same key numbering
/// as [`State`], plus `spent` at key 13.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CompactedState {
    /// The domain this state belongs to.
    pub domain: DomainId,
    /// The unspent objects, verbatim.
    pub objects: BTreeMap<ObjectId, ValueObject>,
    /// The spent tombstones, reduced to the facts the engine still reads.
    pub spent: BTreeMap<ObjectId, SpentFacts>,
    /// The asset classes known to the domain.
    pub assets: BTreeMap<AssetClassId, AssetClass>,
    /// The identity snapshots.
    pub identities: BTreeMap<EntityId, IdentitySnapshot>,
    /// The live mandates.
    pub mandates: BTreeMap<MandateId, Mandate>,
    /// How much each mandate has authorised so far (INV-09).
    pub mandate_spent: BTreeMap<MandateId, Quantity>,
    /// The mandates that were revoked.
    pub revoked_mandates: BTreeSet<MandateId>,
    /// The locks (they may cover spent objects, so they are carried verbatim).
    pub locks: BTreeMap<LockId, Lock>,
    /// The outstanding loans, keyed by the object lent.
    pub loans: BTreeMap<ObjectId, Loan>,
    /// The recorded attestations.
    pub attestations: BTreeMap<Hash32, Attestation>,
    /// The applied ids the plan keeps.
    pub applied: BTreeSet<TxId>,
    /// A monotone sequence number.
    pub seq: u64,
}

impl CompactedState {
    /// Compact `state` under `plan`.
    pub fn from_state(state: &State, plan: &CompactPlan) -> CompactedState {
        let mut objects = BTreeMap::new();
        let mut spent = BTreeMap::new();
        for (id, object) in &state.objects {
            match object.state {
                ObjectState::Unspent => {
                    objects.insert(*id, object.clone());
                }
                ObjectState::Spent => {
                    spent.insert(
                        *id,
                        SpentFacts {
                            domain: if object.domain == state.domain {
                                None
                            } else {
                                Some(object.domain)
                            },
                            owner: object.owner,
                        },
                    );
                }
            }
        }
        let applied = state
            .applied
            .iter()
            .filter(|id| !plan.is_droppable(id))
            .copied()
            .collect();
        CompactedState {
            domain: state.domain,
            objects,
            spent,
            assets: state.assets.clone(),
            identities: state.identities.clone(),
            mandates: state.mandates.clone(),
            mandate_spent: state.mandate_spent.clone(),
            revoked_mandates: state.revoked_mandates.clone(),
            locks: state.locks.clone(),
            loans: state.loans.clone(),
            attestations: state.attestations.clone(),
            applied,
            seq: state.seq,
        }
    }

    /// The SHA-256 of the canonical compacted encoding.
    pub fn commitment(&self) -> Hash32 {
        uvo_crypto::sha256(&uvo_format::to_canonical(self))
    }

    /// Serialise to canonical bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        uvo_format::to_canonical(self)
    }

    /// Parse from canonical bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<CompactedState, UvoError> {
        uvo_format::from_canonical(bytes)
    }

    /// True when `id` is a spent tombstone in this representation.
    pub fn is_spent(&self, id: &ObjectId) -> bool {
        self.spent.contains_key(id)
    }

    /// Rebuild a [`State`] that answers every query `uvo_execution::apply`
    /// makes exactly as the state this was compacted from.
    ///
    /// The tombstones are restored with faithful `id`, `domain`, `owner` and
    /// `state = Spent`; `asset`, `amount`, `created_by` are the canonical zero
    /// and `index` is `0`, because no engine path reads them for a spent object
    /// (the module documentation carries the census). The result is therefore
    /// **not** the original state and does not commit to the anchor's
    /// [`SnapshotAnchor::source`]: it is the value to run the engine on, not a
    /// value to re-commit. An id present in both `objects` and `spent` (only
    /// possible in a hand-written encoding) keeps the full-fidelity entry.
    pub fn materialise(&self) -> State {
        let mut objects = self.objects.clone();
        for (id, facts) in &self.spent {
            objects.entry(*id).or_insert_with(|| ValueObject {
                id: *id,
                asset: AssetClassId::from_bytes([0u8; 32]),
                amount: Quantity::ZERO,
                owner: facts.owner,
                domain: facts.domain.unwrap_or(self.domain),
                lock: None,
                state: ObjectState::Spent,
                created_by: TxId::from_bytes([0u8; 32]),
                index: 0,
            });
        }
        State {
            domain: self.domain,
            objects,
            assets: self.assets.clone(),
            identities: self.identities.clone(),
            mandates: self.mandates.clone(),
            mandate_spent: self.mandate_spent.clone(),
            revoked_mandates: self.revoked_mandates.clone(),
            locks: self.locks.clone(),
            loans: self.loans.clone(),
            attestations: self.attestations.clone(),
            applied: self.applied.clone(),
            seq: self.seq,
        }
    }
}

impl Encode for CompactedState {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(13);
        encoder.uint(1);
        self.domain.encode(encoder);
        encoder.uint(2);
        self.objects.encode(encoder);
        encoder.uint(3);
        self.assets.encode(encoder);
        encoder.uint(4);
        self.identities.encode(encoder);
        encoder.uint(5);
        self.mandates.encode(encoder);
        encoder.uint(6);
        self.mandate_spent.encode(encoder);
        encoder.uint(7);
        self.revoked_mandates.encode(encoder);
        encoder.uint(8);
        self.locks.encode(encoder);
        encoder.uint(9);
        self.applied.encode(encoder);
        encoder.uint(10);
        encoder.uint(self.seq);
        encoder.uint(11);
        self.loans.encode(encoder);
        encoder.uint(12);
        self.attestations.encode(encoder);
        encoder.uint(13);
        self.spent.encode(encoder);
    }
}

impl Decode for CompactedState {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut domain = None;
        let mut objects = None;
        let mut spent = None;
        let mut assets = None;
        let mut identities = None;
        let mut mandates = None;
        let mut mandate_spent = None;
        let mut revoked_mandates = None;
        let mut locks = None;
        let mut applied = None;
        let mut seq = None;
        let mut loans = None;
        let mut attestations = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => domain = Some(DomainId::decode(decoder)?),
                2 => objects = Some(BTreeMap::<ObjectId, ValueObject>::decode(decoder)?),
                3 => assets = Some(BTreeMap::<AssetClassId, AssetClass>::decode(decoder)?),
                4 => identities = Some(BTreeMap::<EntityId, IdentitySnapshot>::decode(decoder)?),
                5 => mandates = Some(BTreeMap::<MandateId, Mandate>::decode(decoder)?),
                6 => mandate_spent = Some(BTreeMap::<MandateId, Quantity>::decode(decoder)?),
                7 => revoked_mandates = Some(BTreeSet::<MandateId>::decode(decoder)?),
                8 => locks = Some(BTreeMap::<LockId, Lock>::decode(decoder)?),
                9 => applied = Some(BTreeSet::<TxId>::decode(decoder)?),
                10 => seq = Some(decoder.uint()?),
                11 => loans = Some(BTreeMap::<ObjectId, Loan>::decode(decoder)?),
                12 => attestations = Some(BTreeMap::<Hash32, Attestation>::decode(decoder)?),
                13 => spent = Some(BTreeMap::<ObjectId, SpentFacts>::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown CompactedState field")),
            }
        }
        reader.finish()?;
        Ok(CompactedState {
            domain: domain.ok_or(UvoError::MissingField("CompactedState.domain"))?,
            objects: objects.ok_or(UvoError::MissingField("CompactedState.objects"))?,
            spent: spent.ok_or(UvoError::MissingField("CompactedState.spent"))?,
            assets: assets.ok_or(UvoError::MissingField("CompactedState.assets"))?,
            identities: identities.ok_or(UvoError::MissingField("CompactedState.identities"))?,
            mandates: mandates.ok_or(UvoError::MissingField("CompactedState.mandates"))?,
            mandate_spent: mandate_spent
                .ok_or(UvoError::MissingField("CompactedState.mandate_spent"))?,
            revoked_mandates: revoked_mandates
                .ok_or(UvoError::MissingField("CompactedState.revoked_mandates"))?,
            locks: locks.ok_or(UvoError::MissingField("CompactedState.locks"))?,
            applied: applied.ok_or(UvoError::MissingField("CompactedState.applied"))?,
            seq: seq.ok_or(UvoError::MissingField("CompactedState.seq"))?,
            loans: loans.ok_or(UvoError::MissingField("CompactedState.loans"))?,
            attestations: attestations
                .ok_or(UvoError::MissingField("CompactedState.attestations"))?,
        })
    }
}

/// A domain-separated digest over an applied set, in the set's own (canonical)
/// order.
fn applied_root(applied: &BTreeSet<TxId>) -> Hash32 {
    let mut parts: Vec<&[u8]> = Vec::with_capacity(applied.len());
    for id in applied {
        parts.push(id.as_bytes());
    }
    uvo_crypto::tagged_hash(b"UVO/1.0 compaction applied root", &parts)
}

/// The pinned description of one snapshot: the two commitments, a digest over
/// the full applied set, and the counts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SnapshotAnchor {
    /// The domain.
    pub domain: DomainId,
    /// The sequence number at snapshot time.
    pub seq: u64,
    /// The commitment of the state the snapshot was taken from (the value an
    /// audit pins; `SHA-256` of the full canonical state).
    pub source: Hash32,
    /// The commitment of the compacted representation.
    pub compacted: Hash32,
    /// The digest over the **full** applied set at snapshot time, including the
    /// ids the plan dropped.
    pub applied_root: Hash32,
    /// How many tombstones were compacted.
    pub spent_count: u64,
    /// How many applied ids the snapshot state carried in total.
    pub applied_total: u64,
    /// How many applied ids the compacted form keeps.
    pub applied_kept: u64,
}

impl SnapshotAnchor {
    /// Derive the anchor of `compacted`, which must have been produced from
    /// `state` (that is what [`SnapshotAnchor::verify_source`] exists to check).
    pub fn derive(state: &State, compacted: &CompactedState) -> SnapshotAnchor {
        SnapshotAnchor {
            domain: state.domain,
            seq: state.seq,
            source: state.commitment(),
            compacted: compacted.commitment(),
            applied_root: applied_root(&state.applied),
            spent_count: compacted.spent.len() as u64,
            applied_total: state.applied.len() as u64,
            applied_kept: compacted.applied.len() as u64,
        }
    }

    /// Verify the compacted representation against the anchor: its commitment
    /// must be the recorded one. This is the check a reader performs with the
    /// anchor alone (tamper-evidence of the compacted bytes).
    pub fn verify_compacted(&self, compacted: &CompactedState) -> Result<(), AnchorError> {
        let found = compacted.commitment();
        if found != self.compacted {
            return Err(AnchorError::CompactedMismatch {
                expected: self.compacted,
                found,
            });
        }
        Ok(())
    }

    /// Verify the anchor against the state it claims to describe: recompact
    /// `state` under `plan` and require every recorded field to re-derive. This
    /// is the check that binds the anchor to the pre-compaction commitment.
    pub fn verify_source(&self, state: &State, plan: &CompactPlan) -> Result<(), AnchorError> {
        let source = state.commitment();
        if source != self.source {
            return Err(AnchorError::SourceMismatch {
                expected: self.source,
                found: source,
            });
        }
        if self.domain != state.domain {
            return Err(AnchorError::DomainMismatch {
                expected: self.domain,
                found: state.domain,
            });
        }
        self.check_count("seq", self.seq, state.seq)?;
        let rebuilt = CompactedState::from_state(state, plan);
        let expected = SnapshotAnchor::derive(state, &rebuilt);
        if expected.compacted != self.compacted {
            return Err(AnchorError::CompactedMismatch {
                expected: self.compacted,
                found: expected.compacted,
            });
        }
        if expected.applied_root != self.applied_root {
            return Err(AnchorError::AppliedRootMismatch {
                expected: self.applied_root,
                found: expected.applied_root,
            });
        }
        self.check_count("spent_count", self.spent_count, expected.spent_count)?;
        self.check_count("applied_total", self.applied_total, expected.applied_total)?;
        self.check_count("applied_kept", self.applied_kept, expected.applied_kept)?;
        Ok(())
    }

    fn check_count(
        &self,
        field: &'static str,
        recorded: u64,
        derived: u64,
    ) -> Result<(), AnchorError> {
        if recorded != derived {
            return Err(AnchorError::CountMismatch {
                field,
                expected: recorded,
                found: derived,
            });
        }
        Ok(())
    }
}

impl Encode for SnapshotAnchor {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(8);
        encoder.uint(1);
        self.domain.encode(encoder);
        encoder.uint(2);
        encoder.uint(self.seq);
        encoder.uint(3);
        self.source.encode(encoder);
        encoder.uint(4);
        self.compacted.encode(encoder);
        encoder.uint(5);
        self.applied_root.encode(encoder);
        encoder.uint(6);
        encoder.uint(self.spent_count);
        encoder.uint(7);
        encoder.uint(self.applied_total);
        encoder.uint(8);
        encoder.uint(self.applied_kept);
    }
}

impl Decode for SnapshotAnchor {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut domain = None;
        let mut seq = None;
        let mut source = None;
        let mut compacted = None;
        let mut applied_root = None;
        let mut spent_count = None;
        let mut applied_total = None;
        let mut applied_kept = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => domain = Some(DomainId::decode(decoder)?),
                2 => seq = Some(decoder.uint()?),
                3 => source = Some(Hash32::decode(decoder)?),
                4 => compacted = Some(Hash32::decode(decoder)?),
                5 => applied_root = Some(Hash32::decode(decoder)?),
                6 => spent_count = Some(decoder.uint()?),
                7 => applied_total = Some(decoder.uint()?),
                8 => applied_kept = Some(decoder.uint()?),
                _ => return Err(UvoError::Malformed("unknown SnapshotAnchor field")),
            }
        }
        reader.finish()?;
        Ok(SnapshotAnchor {
            domain: domain.ok_or(UvoError::MissingField("SnapshotAnchor.domain"))?,
            seq: seq.ok_or(UvoError::MissingField("SnapshotAnchor.seq"))?,
            source: source.ok_or(UvoError::MissingField("SnapshotAnchor.source"))?,
            compacted: compacted.ok_or(UvoError::MissingField("SnapshotAnchor.compacted"))?,
            applied_root: applied_root
                .ok_or(UvoError::MissingField("SnapshotAnchor.applied_root"))?,
            spent_count: spent_count.ok_or(UvoError::MissingField("SnapshotAnchor.spent_count"))?,
            applied_total: applied_total
                .ok_or(UvoError::MissingField("SnapshotAnchor.applied_total"))?,
            applied_kept: applied_kept
                .ok_or(UvoError::MissingField("SnapshotAnchor.applied_kept"))?,
        })
    }
}

/// Why an anchor might not describe what it claims to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnchorError {
    /// The anchor's domain is not the state's domain.
    DomainMismatch {
        /// The domain the anchor records.
        expected: DomainId,
        /// The domain of the state presented for verification.
        found: DomainId,
    },
    /// The state's commitment is not the anchor's `source`.
    SourceMismatch {
        /// The commitment the anchor records.
        expected: Hash32,
        /// The commitment of the state presented for verification.
        found: Hash32,
    },
    /// The compacted representation's commitment is not the anchor's
    /// `compacted` (or a recompaction under the given plan disagrees with the
    /// recorded one — the plan then does not match the one used at snapshot
    /// time).
    CompactedMismatch {
        /// The commitment the anchor records.
        expected: Hash32,
        /// The commitment actually found or re-derived.
        found: Hash32,
    },
    /// The digest over the applied set does not re-derive (the state's applied
    /// set is not the one the anchor was taken over).
    AppliedRootMismatch {
        /// The digest the anchor records.
        expected: Hash32,
        /// The digest re-derived from the state.
        found: Hash32,
    },
    /// A recorded count does not re-derive.
    CountMismatch {
        /// Which count (a field name from [`SnapshotAnchor`]).
        field: &'static str,
        /// The value the anchor records.
        expected: u64,
        /// The value re-derived from the state.
        found: u64,
    },
}

impl core::fmt::Display for AnchorError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            AnchorError::DomainMismatch { expected, found } => write!(
                f,
                "snapshot domain mismatch: the anchor records {expected} but the state is in {found}"
            ),
            AnchorError::SourceMismatch { expected, found } => write!(
                f,
                "snapshot source mismatch: the anchor pins {expected} but the state commits to {found}"
            ),
            AnchorError::CompactedMismatch { expected, found } => write!(
                f,
                "snapshot commitment mismatch: the anchor pins {expected} but the compacted form commits to {found}"
            ),
            AnchorError::AppliedRootMismatch { expected, found } => write!(
                f,
                "snapshot applied-root mismatch: the anchor pins {expected} but the state re-derives {found}"
            ),
            AnchorError::CountMismatch {
                field,
                expected,
                found,
            } => write!(
                f,
                "snapshot count mismatch for {field}: the anchor records {expected} but the state re-derives {found}"
            ),
        }
    }
}

impl std::error::Error for AnchorError {}

/// A compacted state and the anchor that pins it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Snapshot {
    /// The pinned commitments and counts.
    pub anchor: SnapshotAnchor,
    /// The compacted representation.
    pub compacted: CompactedState,
}

impl Snapshot {
    /// Take a snapshot of `state` under `plan`.
    pub fn take(state: &State, plan: &CompactPlan) -> Snapshot {
        let compacted = CompactedState::from_state(state, plan);
        let anchor = SnapshotAnchor::derive(state, &compacted);
        Snapshot { anchor, compacted }
    }

    /// The state to run the engine on (see
    /// [`CompactedState::materialise`] for what is and is not faithful).
    pub fn materialise(&self) -> State {
        self.compacted.materialise()
    }

    /// Verify the compacted form against the anchor.
    pub fn verify(&self) -> Result<(), AnchorError> {
        self.anchor.verify_compacted(&self.compacted)
    }

    /// Verify the whole snapshot against the state it was taken from.
    pub fn verify_source(&self, state: &State, plan: &CompactPlan) -> Result<(), AnchorError> {
        self.anchor.verify_source(state, plan)
    }

    /// The canonical bytes of the pair (map { 1: anchor, 2: compacted }).
    pub fn to_bytes(&self) -> Vec<u8> {
        uvo_format::to_canonical(self)
    }

    /// Parse a pair from canonical bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Snapshot, UvoError> {
        uvo_format::from_canonical(bytes)
    }
}

impl Encode for Snapshot {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(2);
        encoder.uint(1);
        self.anchor.encode(encoder);
        encoder.uint(2);
        self.compacted.encode(encoder);
    }
}

impl Decode for Snapshot {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut anchor = None;
        let mut compacted = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => anchor = Some(SnapshotAnchor::decode(decoder)?),
                2 => compacted = Some(CompactedState::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown Snapshot field")),
            }
        }
        reader.finish()?;
        Ok(Snapshot {
            anchor: anchor.ok_or(UvoError::MissingField("Snapshot.anchor"))?,
            compacted: compacted.ok_or(UvoError::MissingField("Snapshot.compacted"))?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::State;

    fn domain() -> DomainId {
        DomainId::from_bytes([1u8; 32])
    }

    fn object(id: u8, owner: u8, domain_byte: u8, state: ObjectState) -> ValueObject {
        ValueObject {
            id: ObjectId::from_bytes([id; 32]),
            asset: AssetClassId::from_bytes([7u8; 32]),
            amount: Quantity::new(500),
            owner: EntityId::from_bytes([owner; 32]),
            domain: DomainId::from_bytes([domain_byte; 32]),
            lock: None,
            state,
            created_by: TxId::from_bytes([3u8; 32]),
            index: 0,
        }
    }

    fn rich_state() -> State {
        let mut state = State::new(domain());
        state.objects.insert(
            ObjectId::from_bytes([1u8; 32]),
            object(1, 10, 1, ObjectState::Unspent),
        );
        state.objects.insert(
            ObjectId::from_bytes([2u8; 32]),
            object(2, 20, 1, ObjectState::Spent),
        );
        // A foreign-domain tombstone: the engine answers DomainMismatch, not
        // DoubleSpend, so the domain must survive compaction.
        state.objects.insert(
            ObjectId::from_bytes([3u8; 32]),
            object(3, 30, 9, ObjectState::Spent),
        );
        state.applied.insert(TxId::from_bytes([4u8; 32]));
        state.applied.insert(TxId::from_bytes([5u8; 32]));
        state.seq = 3;
        state
    }

    /// Kills `from_state` mutants that partition by the wrong predicate: unspent
    /// objects stay full, spent ones reduce to exactly the two facts, a
    /// same-domain tombstone drops its domain, a foreign one keeps it.
    #[test]
    fn compaction_partitions_objects_and_keeps_domain_and_owner_facts() {
        let state = rich_state();
        let compacted = CompactedState::from_state(&state, &CompactPlan::keep_all());
        assert_eq!(compacted.objects.len(), 1);
        assert_eq!(
            compacted.objects[&ObjectId::from_bytes([1u8; 32])],
            state.objects[&ObjectId::from_bytes([1u8; 32])]
        );
        assert_eq!(compacted.spent.len(), 2);
        assert_eq!(
            compacted.spent[&ObjectId::from_bytes([2u8; 32])],
            SpentFacts {
                domain: None,
                owner: EntityId::from_bytes([20u8; 32]),
            }
        );
        assert_eq!(
            compacted.spent[&ObjectId::from_bytes([3u8; 32])],
            SpentFacts {
                domain: Some(DomainId::from_bytes([9u8; 32])),
                owner: EntityId::from_bytes([30u8; 32]),
            }
        );
        assert_eq!(compacted.seq, 3);
        assert_eq!(compacted.applied.len(), 2);
    }

    /// Kills the `applied` filter mutants (`!` dropped, predicate inverted): a
    /// plan drops exactly the ids it names, and `keep_all` drops none.
    #[test]
    fn the_plan_drops_exactly_the_ids_it_names() {
        let state = rich_state();
        let dropped = TxId::from_bytes([4u8; 32]);
        let plan = CompactPlan::drop_applied([dropped]);
        assert!(plan.is_droppable(&dropped));
        assert!(!plan.is_droppable(&TxId::from_bytes([5u8; 32])));
        assert_eq!(plan.droppable().len(), 1);
        let compacted = CompactedState::from_state(&state, &plan);
        assert_eq!(compacted.applied.len(), 1);
        assert!(compacted.applied.contains(&TxId::from_bytes([5u8; 32])));
        // A plan naming an id the state does not carry changes nothing.
        let elsewhere = CompactedState::from_state(
            &state,
            &CompactPlan::drop_applied([TxId::from_bytes([6u8; 32])]),
        );
        assert_eq!(
            elsewhere,
            CompactedState::from_state(&state, &CompactPlan::keep_all())
        );
    }

    /// Kills the codec mutants: every field survives an exact canonical round
    /// trip, including the materialised-tombstone constants.
    #[test]
    fn the_compacted_state_round_trips_every_field() {
        let state = rich_state();
        let compacted = CompactedState::from_state(&state, &CompactPlan::keep_all());
        let bytes = compacted.to_bytes();
        let back = CompactedState::from_bytes(&bytes).expect("decodes");
        assert_eq!(compacted, back);
        assert_eq!(back.commitment(), uvo_crypto::sha256(&bytes));
    }

    /// The materialised tombstone carries the documented constants: the facts
    /// the engine reads are faithful; the fields no engine path reads are the
    /// canonical zeros. Kills mutants in the fabricated fields (they are
    /// observable here and in no engine decision).
    #[test]
    fn materialise_restores_facts_and_zeroes_only_unread_fields() {
        let state = rich_state();
        let compacted = CompactedState::from_state(&state, &CompactPlan::keep_all());
        let restored = compacted.materialise();
        let tomb = &restored.objects[&ObjectId::from_bytes([2u8; 32])];
        assert_eq!(tomb.owner, EntityId::from_bytes([20u8; 32]));
        assert_eq!(tomb.domain, domain());
        assert_eq!(tomb.state, ObjectState::Spent);
        assert_eq!(tomb.asset, AssetClassId::from_bytes([0u8; 32]));
        assert_eq!(tomb.amount, Quantity::ZERO);
        assert_eq!(tomb.created_by, TxId::from_bytes([0u8; 32]));
        assert_eq!(tomb.index, 0);
        assert_eq!(tomb.lock, None);
        let foreign = &restored.objects[&ObjectId::from_bytes([3u8; 32])];
        assert_eq!(foreign.domain, DomainId::from_bytes([9u8; 32]));
        // Unspent objects are verbatim: the same id, amount, lock and creator.
        assert_eq!(
            restored.objects[&ObjectId::from_bytes([1u8; 32])],
            state.objects[&ObjectId::from_bytes([1u8; 32])]
        );
        // Every registry is carried through.
        assert_eq!(restored.applied, state.applied);
        assert_eq!(restored.seq, state.seq);
        assert_eq!(restored.assets, state.assets);
    }

    /// A full-fidelity entry wins over a conflicting tombstone fact — the
    /// `or_insert_with` contract for hand-written encodings.
    #[test]
    fn a_full_object_wins_over_a_conflicting_tombstone_fact() {
        let mut state = rich_state();
        let id = ObjectId::from_bytes([2u8; 32]);
        state.objects.get_mut(&id).expect("present").state = ObjectState::Unspent;
        // Both maps now claim the id (only constructible by hand).
        let mut compacted = CompactedState::from_state(&state, &CompactPlan::keep_all());
        compacted.spent.insert(
            id,
            SpentFacts {
                domain: None,
                owner: EntityId::from_bytes([99u8; 32]),
            },
        );
        let restored = compacted.materialise();
        assert_eq!(restored.objects[&id].state, ObjectState::Unspent);
        assert_eq!(
            restored.objects[&id].owner,
            EntityId::from_bytes([20u8; 32])
        );
    }

    /// Kills the `materialise` domain-resolution mutants (`unwrap_or` with the
    /// wrong fallback): a same-domain tombstone restores under the state's own
    /// domain.
    #[test]
    fn materialise_resolves_the_domain_shorthand_to_the_state_domain() {
        let state = rich_state();
        let compacted = CompactedState::from_state(&state, &CompactPlan::keep_all());
        let restored = compacted.materialise();
        assert_eq!(
            restored.objects[&ObjectId::from_bytes([2u8; 32])].domain,
            restored.domain
        );
    }

    /// The anchor is derived from commitments and counts; the counts are pinned
    /// as literals so a mutant in `derive` cannot hide behind its own output.
    #[test]
    fn the_anchor_records_the_two_commitments_and_the_counts() {
        let state = rich_state();
        let dropped = TxId::from_bytes([4u8; 32]);
        let plan = CompactPlan::drop_applied([dropped]);
        let snapshot = Snapshot::take(&state, &plan);
        assert_eq!(snapshot.anchor.domain, state.domain);
        assert_eq!(snapshot.anchor.seq, 3);
        assert_eq!(snapshot.anchor.source, state.commitment());
        assert_eq!(snapshot.anchor.compacted, snapshot.compacted.commitment());
        assert_eq!(snapshot.anchor.spent_count, 2);
        assert_eq!(snapshot.anchor.applied_total, 2);
        assert_eq!(snapshot.anchor.applied_kept, 1);
        assert_eq!(
            snapshot.anchor.applied_root,
            uvo_crypto::tagged_hash(
                b"UVO/1.0 compaction applied root",
                &[
                    TxId::from_bytes([4u8; 32]).as_bytes(),
                    TxId::from_bytes([5u8; 32]).as_bytes(),
                ]
            ),
            "the root covers the full applied set, dropped ids included"
        );
        assert_eq!(snapshot.anchor.applied_root, applied_root(&state.applied));
    }

    /// The anchor round-trips through canonical bytes and a snapshot blob
    /// carries both parts.
    #[test]
    fn snapshot_and_anchor_round_trip_canonically() {
        let state = rich_state();
        let snapshot = Snapshot::take(&state, &CompactPlan::keep_all());
        let bytes = snapshot.to_bytes();
        let back = Snapshot::from_bytes(&bytes).expect("decodes");
        assert_eq!(back, snapshot);
        let anchor_bytes = uvo_format::to_canonical(&snapshot.anchor);
        let anchor_back: SnapshotAnchor =
            uvo_format::from_canonical(&anchor_bytes).expect("decodes");
        assert_eq!(anchor_back, snapshot.anchor);
        let compacted_back =
            CompactedState::from_bytes(&uvo_format::to_canonical(&snapshot.compacted))
                .expect("decodes");
        assert_eq!(compacted_back, snapshot.compacted);
    }

    /// Anchor verification: the compacted form verifies against the anchor, the
    /// anchor re-derives from the source state under the same plan, and both
    /// checks refuse a tampered input.
    #[test]
    fn the_anchor_verifies_the_compacted_form_and_the_source_state() {
        let state = rich_state();
        let plan = CompactPlan::drop_applied([TxId::from_bytes([4u8; 32])]);
        let snapshot = Snapshot::take(&state, &plan);
        assert_eq!(snapshot.verify(), Ok(()));
        assert_eq!(snapshot.verify_source(&state, &plan), Ok(()));

        // A different plan means a different compacted form: the source check
        // refuses it, naming the commitment.
        match snapshot.verify_source(&state, &CompactPlan::keep_all()) {
            Err(AnchorError::CompactedMismatch { expected, found }) => {
                assert_eq!(expected, snapshot.anchor.compacted);
                assert_ne!(found, expected);
            }
            other => panic!("expected a compacted mismatch, got {other:?}"),
        }

        // A different state is not the source the anchor pins.
        let mut other = state.clone();
        other.seq = 99;
        match snapshot.verify_source(&other, &plan) {
            Err(AnchorError::SourceMismatch { expected, found }) => {
                assert_eq!(expected, snapshot.anchor.source);
                assert_ne!(found, expected);
            }
            other => panic!("expected a source mismatch, got {other:?}"),
        }

        // A tampered compacted form fails the anchor check.
        let mut tampered = snapshot.compacted.clone();
        let id = ObjectId::from_bytes([2u8; 32]);
        tampered.spent.get_mut(&id).expect("present").owner = EntityId::from_bytes([77u8; 32]);
        match snapshot.anchor.verify_compacted(&tampered) {
            Err(AnchorError::CompactedMismatch { .. }) => {}
            other => panic!("expected a compacted mismatch, got {other:?}"),
        }
        assert!(snapshot.anchor.verify_compacted(&tampered).is_err());
    }

    /// A tampered applied set re-derives a different root, and a tampered count
    /// is named. Each mismatch renders a message naming its cause.
    #[test]
    fn anchor_verification_names_a_root_mismatch_and_a_count_mismatch() {
        let state = rich_state();
        let plan = CompactPlan::keep_all();
        let snapshot = Snapshot::take(&state, &plan);

        let mut wrong_root = snapshot.anchor;
        wrong_root.applied_root = Hash32::from_bytes([1u8; 32]);
        match wrong_root.verify_source(&state, &plan) {
            Err(AnchorError::AppliedRootMismatch { expected, found }) => {
                assert_eq!(expected, Hash32::from_bytes([1u8; 32]));
                assert_eq!(found, snapshot.anchor.applied_root);
            }
            other => panic!("expected an applied-root mismatch, got {other:?}"),
        }

        let mut wrong_count = snapshot.anchor;
        wrong_count.spent_count = 41;
        match wrong_count.verify_source(&state, &plan) {
            Err(AnchorError::CountMismatch {
                field,
                expected,
                found,
            }) => {
                assert_eq!(field, "spent_count");
                assert_eq!((expected, found), (41, 2));
            }
            other => panic!("expected a count mismatch, got {other:?}"),
        }

        // The domain and the sequence number are checked too: an anchor that
        // lies about either does not describe the source.
        let lying_domain = SnapshotAnchor {
            domain: DomainId::from_bytes([0xABu8; 32]),
            ..snapshot.anchor
        };
        match lying_domain.verify_source(&state, &plan) {
            Err(AnchorError::DomainMismatch { expected, found }) => {
                assert_eq!(expected, DomainId::from_bytes([0xABu8; 32]));
                assert_eq!(found, state.domain);
            }
            other => panic!("expected a domain mismatch, got {other:?}"),
        }
        let lying_seq = SnapshotAnchor {
            seq: 77,
            ..snapshot.anchor
        };
        match lying_seq.verify_source(&state, &plan) {
            Err(AnchorError::CountMismatch {
                field,
                expected,
                found,
            }) => {
                assert_eq!(field, "seq");
                assert_eq!((expected, found), (77, 3));
            }
            other => panic!("expected a count mismatch, got {other:?}"),
        }

        let rendered = AnchorError::CountMismatch {
            field: "spent_count",
            expected: 41,
            found: 2,
        }
        .to_string();
        assert!(rendered.contains("snapshot count mismatch for spent_count"));

        let applied_total = SnapshotAnchor {
            applied_total: 9,
            ..snapshot.anchor
        };
        match applied_total.verify_source(&state, &plan) {
            Err(AnchorError::CountMismatch { field, .. }) => assert_eq!(field, "applied_total"),
            other => panic!("expected a count mismatch, got {other:?}"),
        }
        let applied_kept = SnapshotAnchor {
            applied_kept: 9,
            ..snapshot.anchor
        };
        match applied_kept.verify_source(&state, &plan) {
            Err(AnchorError::CountMismatch { field, .. }) => assert_eq!(field, "applied_kept"),
            other => panic!("expected a count mismatch, got {other:?}"),
        }
    }

    /// Every `AnchorError` renders the values it decided on, and they are
    /// distinct strings (kills a Display that prints a constant).
    #[test]
    fn every_anchor_error_renders_its_values() {
        let a = Hash32::from_bytes([1u8; 32]);
        let b = Hash32::from_bytes([2u8; 32]);
        let rendered = [
            AnchorError::DomainMismatch {
                expected: DomainId::from_bytes([3u8; 32]),
                found: DomainId::from_bytes([4u8; 32]),
            }
            .to_string(),
            AnchorError::SourceMismatch {
                expected: a,
                found: b,
            }
            .to_string(),
            AnchorError::CompactedMismatch {
                expected: a,
                found: b,
            }
            .to_string(),
            AnchorError::AppliedRootMismatch {
                expected: a,
                found: b,
            }
            .to_string(),
            AnchorError::CountMismatch {
                field: "spent_count",
                expected: 3,
                found: 4,
            }
            .to_string(),
        ];
        assert!(rendered[0].contains("domain mismatch"));
        assert!(rendered[1].contains(&a.to_hex()) && rendered[1].contains(&b.to_hex()));
        assert!(rendered[2].contains(&a.to_hex()) && rendered[2].contains(&b.to_hex()));
        assert!(rendered[3].contains(&a.to_hex()) && rendered[3].contains(&b.to_hex()));
        assert!(
            rendered[4].contains("spent_count")
                && rendered[4].contains('3')
                && rendered[4].contains('4')
        );
        for i in 0..rendered.len() {
            for j in (i + 1)..rendered.len() {
                assert_ne!(rendered[i], rendered[j]);
            }
        }
        let error: &dyn std::error::Error = &AnchorError::CountMismatch {
            field: "x",
            expected: 0,
            found: 1,
        };
        assert!(error.to_string().contains("count mismatch"));
    }

    /// Kills decode mutants that drop a field: a blob missing one key is
    /// refused with a `MissingField` naming it. The blobs are hand-written so
    /// the map declares exactly the keys present.
    #[test]
    fn a_compacted_state_missing_a_field_is_refused() {
        // SpentFacts without its `owner` (key 2).
        let mut encoder = uvo_format::Encoder::new();
        encoder.map(1);
        encoder.uint(1);
        encoder.null();
        match uvo_format::from_canonical::<SpentFacts>(&encoder.into_bytes()) {
            Err(UvoError::MissingField(name)) => assert_eq!(name, "SpentFacts.owner"),
            other => panic!("expected a missing-field refusal, got {other:?}"),
        }

        // CompactedState with keys 1..=12 and no `spent` (key 13).
        let state = rich_state();
        let compacted = CompactedState::from_state(&state, &CompactPlan::keep_all());
        let mut encoder = uvo_format::Encoder::new();
        encoder.map(12);
        encoder.uint(1);
        compacted.domain.encode(&mut encoder);
        encoder.uint(2);
        compacted.objects.encode(&mut encoder);
        encoder.uint(3);
        compacted.assets.encode(&mut encoder);
        encoder.uint(4);
        compacted.identities.encode(&mut encoder);
        encoder.uint(5);
        compacted.mandates.encode(&mut encoder);
        encoder.uint(6);
        compacted.mandate_spent.encode(&mut encoder);
        encoder.uint(7);
        compacted.revoked_mandates.encode(&mut encoder);
        encoder.uint(8);
        compacted.locks.encode(&mut encoder);
        encoder.uint(9);
        compacted.applied.encode(&mut encoder);
        encoder.uint(10);
        encoder.uint(compacted.seq);
        encoder.uint(11);
        compacted.loans.encode(&mut encoder);
        encoder.uint(12);
        compacted.attestations.encode(&mut encoder);
        match uvo_format::from_canonical::<CompactedState>(&encoder.into_bytes()) {
            Err(UvoError::MissingField(name)) => assert_eq!(name, "CompactedState.spent"),
            other => panic!("expected a missing-field refusal, got {other:?}"),
        }

        // Snapshot without its `compacted` (key 2).
        let mut encoder = uvo_format::Encoder::new();
        encoder.map(1);
        encoder.uint(1);
        SnapshotAnchor::derive(&state, &compacted).encode(&mut encoder);
        match uvo_format::from_canonical::<Snapshot>(&encoder.into_bytes()) {
            Err(UvoError::MissingField(name)) => assert_eq!(name, "Snapshot.compacted"),
            other => panic!("expected a missing-field refusal, got {other:?}"),
        }
    }

    /// Determinism: the same state and plan compact to byte-identical forms,
    /// and the order of the plan's ids cannot leak into the encoding (a set).
    #[test]
    fn compaction_is_deterministic() {
        let state = rich_state();
        let a = CompactedState::from_state(&state, &CompactPlan::keep_all()).to_bytes();
        let b = CompactedState::from_state(&state, &CompactPlan::keep_all()).to_bytes();
        assert_eq!(a, b);
        let one_way = CompactedState::from_state(
            &state,
            &CompactPlan::drop_applied([TxId::from_bytes([4u8; 32]), TxId::from_bytes([5u8; 32])]),
        )
        .to_bytes();
        let other_way = CompactedState::from_state(
            &state,
            &CompactPlan::drop_applied([TxId::from_bytes([5u8; 32]), TxId::from_bytes([4u8; 32])]),
        )
        .to_bytes();
        assert_eq!(one_way, other_way);
        assert_ne!(one_way, a);
    }
}
