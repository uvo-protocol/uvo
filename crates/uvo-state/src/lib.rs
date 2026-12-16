//! The authoritative state of one UVO domain.
//!
//! The state is a pure value: cloning it and applying a transaction yields the
//! next state, with no interior mutability, no clock and no I/O. Its
//! [`State::commitment`] is the SHA-256 of its canonical encoding, so two nodes
//! that agree on the state agree on one 32-byte value — the object a signature
//! or an audit pins.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

pub mod compaction;

pub use compaction::{
    AnchorError, CompactPlan, CompactedState, Snapshot, SnapshotAnchor, SpentFacts,
};

use uvo_authority::Mandate;
use uvo_format::{Decode, Encode, MapReader};
use uvo_ownership::{Loan, Lock};
use uvo_types::{
    AssetClassId, DeviceId, DomainId, EntityId, Hash32, LockId, MandateId, ObjectId, Quantity,
    TxId, UvoError,
};
use uvo_value::{AssetClass, ObjectState, ValueObject};

/// The device set of one identity, as the economic engine sees it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IdentitySnapshot {
    /// The HIDE log root (stable across recovery, INV-18).
    pub root: Hash32,
    /// The devices trusted now.
    pub devices: Vec<DeviceId>,
    /// A monotone counter, bumped on every update.
    pub epoch: u64,
}

impl IdentitySnapshot {
    /// True when `device` is trusted.
    pub fn trusts(&self, device: &DeviceId) -> bool {
        self.devices.contains(device)
    }
}

impl Encode for IdentitySnapshot {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(3);
        encoder.uint(1);
        self.root.encode(encoder);
        encoder.uint(2);
        self.devices.encode(encoder);
        encoder.uint(3);
        encoder.uint(self.epoch);
    }
}

impl Decode for IdentitySnapshot {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut root = None;
        let mut devices = None;
        let mut epoch = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => root = Some(Hash32::decode(decoder)?),
                2 => devices = Some(Vec::<DeviceId>::decode(decoder)?),
                3 => epoch = Some(decoder.uint()?),
                _ => return Err(UvoError::Malformed("unknown IdentitySnapshot field")),
            }
        }
        reader.finish()?;
        Ok(IdentitySnapshot {
            root: root.ok_or(UvoError::MissingField("IdentitySnapshot.root"))?,
            devices: devices.ok_or(UvoError::MissingField("IdentitySnapshot.devices"))?,
            epoch: epoch.ok_or(UvoError::MissingField("IdentitySnapshot.epoch"))?,
        })
    }
}

/// A signed statement one identity publishes about another (or about itself).
///
/// The `digest` is **opaque to the engine**: UVO records that an identity made a
/// statement over some 32-byte value, not what that value means. Interpreting it
/// (a document hash, a HIDE transparency record, a sealed payload) is the
/// application's job, which is what keeps ATTEST usable by every profile without
/// the engine learning a new vocabulary.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Attestation {
    /// The identity that made the statement.
    pub attester: EntityId,
    /// The identity the statement is about.
    pub subject: EntityId,
    /// The statement itself, opaque to the engine.
    pub digest: Hash32,
}

impl Attestation {
    /// Derive the identifier of an attestation: a tagged hash of the triple, so
    /// the same statement by the same attester about the same subject is one
    /// record and cannot be recorded twice.
    pub fn derive_id(attester: EntityId, subject: EntityId, digest: Hash32) -> Hash32 {
        uvo_crypto::tagged_hash(
            b"UVO/1.0 attestation",
            &[attester.as_bytes(), subject.as_bytes(), digest.as_bytes()],
        )
    }
}

impl Encode for Attestation {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(3);
        encoder.uint(1);
        self.attester.encode(encoder);
        encoder.uint(2);
        self.subject.encode(encoder);
        encoder.uint(3);
        self.digest.encode(encoder);
    }
}

impl Decode for Attestation {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut attester = None;
        let mut subject = None;
        let mut digest = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => attester = Some(EntityId::decode(decoder)?),
                2 => subject = Some(EntityId::decode(decoder)?),
                3 => digest = Some(Hash32::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown Attestation field")),
            }
        }
        reader.finish()?;
        Ok(Attestation {
            attester: attester.ok_or(UvoError::MissingField("Attestation.attester"))?,
            subject: subject.ok_or(UvoError::MissingField("Attestation.subject"))?,
            digest: digest.ok_or(UvoError::MissingField("Attestation.digest"))?,
        })
    }
}

/// The authoritative state of a domain.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct State {
    /// The domain this state belongs to.
    pub domain: DomainId,
    /// Every value object, spent ones included (the double-spend tombstone).
    pub objects: BTreeMap<ObjectId, ValueObject>,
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
    /// The locks.
    pub locks: BTreeMap<LockId, Lock>,
    /// The outstanding loans, keyed by the object lent (INV-13: at most one at
    /// a time), so a loan is both the debt and the object that secures it.
    pub loans: BTreeMap<ObjectId, Loan>,
    /// The recorded attestations, keyed by their derived id.
    pub attestations: BTreeMap<Hash32, Attestation>,
    /// Every applied transaction id (INV-12).
    pub applied: BTreeSet<TxId>,
    /// A monotone sequence number.
    pub seq: u64,
}

impl State {
    /// A fresh empty state for a domain.
    pub fn new(domain: DomainId) -> State {
        State {
            domain,
            objects: BTreeMap::new(),
            assets: BTreeMap::new(),
            identities: BTreeMap::new(),
            mandates: BTreeMap::new(),
            mandate_spent: BTreeMap::new(),
            revoked_mandates: BTreeSet::new(),
            locks: BTreeMap::new(),
            loans: BTreeMap::new(),
            attestations: BTreeMap::new(),
            applied: BTreeSet::new(),
            seq: 0,
        }
    }

    /// Register an asset class (a governance action, not a transaction).
    pub fn register_asset(&mut self, class: AssetClass) {
        self.assets.insert(class.id, class);
    }

    /// The balance of an identity in one asset class: the sum of its unspent,
    /// unlocked objects.
    pub fn balance_of(&self, owner: EntityId, asset: AssetClassId) -> Quantity {
        let mut total = Quantity::ZERO;
        for object in self.objects.values() {
            if object.owner == owner
                && object.asset == asset
                && object.state == ObjectState::Unspent
            {
                total = total
                    .checked_add(object.amount)
                    .expect("state is kept within u128 bounds");
            }
        }
        total
    }

    /// The total unspent supply of an asset class.
    pub fn total_supply(&self, asset: AssetClassId) -> Quantity {
        let mut total = Quantity::ZERO;
        for object in self.objects.values() {
            if object.asset == asset && object.state == ObjectState::Unspent {
                total = total
                    .checked_add(object.amount)
                    .expect("state is kept within u128 bounds");
            }
        }
        total
    }

    /// The SHA-256 of the canonical state encoding.
    pub fn commitment(&self) -> Hash32 {
        uvo_crypto::sha256(&uvo_format::to_canonical(self))
    }

    /// Serialise the state to canonical bytes (for storage and vectors).
    pub fn to_bytes(&self) -> Vec<u8> {
        uvo_format::to_canonical(self)
    }

    /// Parse a state from canonical bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<State, UvoError> {
        uvo_format::from_canonical(bytes)
    }
}

impl Encode for State {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(12);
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
    }
}

impl Decode for State {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut domain = None;
        let mut objects = None;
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
                _ => return Err(UvoError::Malformed("unknown State field")),
            }
        }
        reader.finish()?;
        Ok(State {
            domain: domain.ok_or(UvoError::MissingField("State.domain"))?,
            objects: objects.ok_or(UvoError::MissingField("State.objects"))?,
            assets: assets.ok_or(UvoError::MissingField("State.assets"))?,
            identities: identities.ok_or(UvoError::MissingField("State.identities"))?,
            mandates: mandates.ok_or(UvoError::MissingField("State.mandates"))?,
            mandate_spent: mandate_spent.ok_or(UvoError::MissingField("State.mandate_spent"))?,
            revoked_mandates: revoked_mandates
                .ok_or(UvoError::MissingField("State.revoked_mandates"))?,
            locks: locks.ok_or(UvoError::MissingField("State.locks"))?,
            applied: applied.ok_or(UvoError::MissingField("State.applied"))?,
            seq: seq.ok_or(UvoError::MissingField("State.seq"))?,
            loans: loans.ok_or(UvoError::MissingField("State.loans"))?,
            attestations: attestations.ok_or(UvoError::MissingField("State.attestations"))?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_roundtrips_and_commitment_is_stable() {
        let mut state = State::new(DomainId::from_bytes([9u8; 32]));
        state.register_asset(AssetClass::new("TEST", 0, None, state.domain));
        let bytes = state.to_bytes();
        let back = State::from_bytes(&bytes).unwrap();
        assert_eq!(state, back);
        assert_eq!(state.commitment(), back.commitment());
    }

    #[test]
    fn commitment_changes_with_content() {
        let mut a = State::new(DomainId::from_bytes([9u8; 32]));
        let b = a.clone();
        a.register_asset(AssetClass::new("TEST", 0, None, a.domain));
        assert_ne!(a.commitment(), b.commitment());
    }

    #[test]
    fn the_attestation_registry_round_trips() {
        let mut state = State::new(DomainId::from_bytes([9u8; 32]));
        let attester = EntityId::from_bytes([1u8; 32]);
        let subject = EntityId::from_bytes([2u8; 32]);
        let digest = Hash32::from_bytes([3u8; 32]);
        let id = Attestation::derive_id(attester, subject, digest);
        state.attestations.insert(
            id,
            Attestation {
                attester,
                subject,
                digest,
            },
        );
        let bytes = state.to_bytes();
        let back = State::from_bytes(&bytes).unwrap();
        assert_eq!(state, back);
        assert_eq!(back.attestations[&id].subject, subject);
        // The id is a function of the triple: a different subject is a
        // different statement, and the same triple is one record.
        assert_ne!(
            id,
            Attestation::derive_id(attester, EntityId::from_bytes([4u8; 32]), digest)
        );
    }
}
