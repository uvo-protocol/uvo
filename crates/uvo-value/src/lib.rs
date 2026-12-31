//! The UVO **value object** and the asset classes it belongs to.
//!
//! A value object is the unit of ownership in UVO: it carries an asset class,
//! an exact amount and an owner, and it is either unspent or spent. Transfer
//! consumes inputs and produces outputs; conservation is checked per asset
//! class, which is the mechanism behind INV-01 and INV-14.
//!
//! Object identifiers are **derived, not chosen**: an id is the domain-separated
//! hash of `(asset, amount, owner, creating transaction, output index)`. Two
//! different outputs can never collide, and no issuer can mint a second object
//! with the same id (INV-04).

#![forbid(unsafe_code)]

use uvo_format::{Decode, Encode, MapReader};
use uvo_types::{AssetClassId, DomainId, EntityId, LockId, ObjectId, Quantity, TxId, UvoError};

/// An asset class: the namespace that decides which quantities are comparable.
///
/// Two objects with different asset classes are never fungible (INV-14), even
/// if their issuer is the same.
#[derive(Clone, PartialEq, Eq)]
pub struct AssetClass {
    /// The derived identifier.
    pub id: AssetClassId,
    /// A short human symbol (e.g. `TEST`, `EUR`). Not the identity.
    pub symbol: String,
    /// How many decimal places the display uses. The engine never sees this.
    pub decimals: u8,
    /// The issuer, when the class is issued by an identity.
    pub issuer: Option<EntityId>,
    /// The domain the class lives in (INV-10).
    pub domain: DomainId,
}

impl AssetClass {
    /// Derive the identifier of an asset class.
    pub fn derive_id(
        symbol: &str,
        decimals: u8,
        issuer: Option<EntityId>,
        domain: DomainId,
    ) -> AssetClassId {
        let issuer_bytes = issuer.map_or([0u8; 32], |id| *id.as_bytes());
        let decimals_bytes = [decimals];
        AssetClassId::from_hash(uvo_crypto::tagged_hash(
            b"UVO/1.0 asset-class",
            &[
                symbol.as_bytes(),
                &decimals_bytes,
                &issuer_bytes,
                domain.as_bytes(),
            ],
        ))
    }

    /// Build a class, deriving its id.
    pub fn new(symbol: &str, decimals: u8, issuer: Option<EntityId>, domain: DomainId) -> Self {
        let id = Self::derive_id(symbol, decimals, issuer, domain);
        AssetClass {
            id,
            symbol: symbol.to_owned(),
            decimals,
            issuer,
            domain,
        }
    }
}

impl core::fmt::Debug for AssetClass {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "AssetClass({} {})", self.symbol, self.id)
    }
}

impl Encode for AssetClass {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(5);
        encoder.uint(1);
        self.id.encode(encoder);
        encoder.uint(2);
        encoder.text(&self.symbol);
        encoder.uint(3);
        encoder.uint(self.decimals as u64);
        encoder.uint(4);
        self.issuer.encode(encoder);
        encoder.uint(5);
        self.domain.encode(encoder);
    }
}

impl Decode for AssetClass {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut id = None;
        let mut symbol = None;
        let mut decimals = None;
        let mut issuer: Option<Option<EntityId>> = None;
        let mut domain = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => id = Some(AssetClassId::decode(decoder)?),
                2 => symbol = Some(decoder.text()?.to_owned()),
                3 => decimals = Some(decoder.uint()? as u8),
                4 => issuer = Some(Option::<EntityId>::decode(decoder)?),
                5 => domain = Some(DomainId::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown AssetClass field")),
            }
        }
        reader.finish()?;
        Ok(AssetClass {
            id: id.ok_or(UvoError::MissingField("AssetClass.id"))?,
            symbol: symbol.ok_or(UvoError::MissingField("AssetClass.symbol"))?,
            decimals: decimals.ok_or(UvoError::MissingField("AssetClass.decimals"))?,
            issuer: issuer.unwrap_or(None),
            domain: domain.ok_or(UvoError::MissingField("AssetClass.domain"))?,
        })
    }
}

/// Whether a value object may still be spent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObjectState {
    /// Available to be consumed.
    Unspent,
    /// Already consumed by a finalized transaction (the double-spend tombstone).
    Spent,
}

/// A value object: an amount of one asset class owned by one identity.
#[derive(Clone, PartialEq, Eq)]
pub struct ValueObject {
    /// Derived identifier.
    pub id: ObjectId,
    /// The asset class.
    pub asset: AssetClassId,
    /// The exact amount.
    pub amount: Quantity,
    /// The owner identity (never a device).
    pub owner: EntityId,
    /// The domain the object lives in.
    pub domain: DomainId,
    /// A lock / encumbrance, when present (INV-13).
    pub lock: Option<LockId>,
    /// Spent or not.
    pub state: ObjectState,
    /// The transaction that created this object.
    pub created_by: TxId,
    /// The output index within that transaction.
    pub index: u32,
}

impl ValueObject {
    /// True when the object can take part in a transfer's inputs.
    pub fn is_spendable(&self) -> bool {
        self.state == ObjectState::Unspent && self.lock.is_none()
    }
}

impl core::fmt::Debug for ValueObject {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "ValueObject({} {} {} owner={})",
            self.id,
            self.amount,
            self.asset.to_hex()[..8].to_owned(),
            self.owner
        )
    }
}

impl Encode for ObjectState {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.uint(match self {
            ObjectState::Unspent => 0,
            ObjectState::Spent => 1,
        });
    }
}

impl Decode for ObjectState {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        match decoder.uint()? {
            0 => Ok(ObjectState::Unspent),
            1 => Ok(ObjectState::Spent),
            _ => Err(UvoError::Malformed("unknown ObjectState")),
        }
    }
}

impl Encode for ValueObject {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(9);
        encoder.uint(1);
        self.id.encode(encoder);
        encoder.uint(2);
        self.asset.encode(encoder);
        encoder.uint(3);
        self.amount.encode(encoder);
        encoder.uint(4);
        self.owner.encode(encoder);
        encoder.uint(5);
        self.domain.encode(encoder);
        encoder.uint(6);
        self.lock.encode(encoder);
        encoder.uint(7);
        self.state.encode(encoder);
        encoder.uint(8);
        self.created_by.encode(encoder);
        encoder.uint(9);
        encoder.uint(self.index as u64);
    }
}

impl Decode for ValueObject {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut id = None;
        let mut asset = None;
        let mut amount = None;
        let mut owner = None;
        let mut domain = None;
        let mut lock: Option<Option<LockId>> = None;
        let mut state = None;
        let mut created_by = None;
        let mut index = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => id = Some(ObjectId::decode(decoder)?),
                2 => asset = Some(AssetClassId::decode(decoder)?),
                3 => amount = Some(Quantity::decode(decoder)?),
                4 => owner = Some(EntityId::decode(decoder)?),
                5 => domain = Some(DomainId::decode(decoder)?),
                6 => lock = Some(Option::<LockId>::decode(decoder)?),
                7 => state = Some(ObjectState::decode(decoder)?),
                8 => created_by = Some(TxId::decode(decoder)?),
                9 => {
                    let raw = decoder.uint()?;
                    if raw > u32::MAX as u64 {
                        return Err(UvoError::Malformed("object index out of range"));
                    }
                    index = Some(raw as u32);
                }
                _ => return Err(UvoError::Malformed("unknown ValueObject field")),
            }
        }
        reader.finish()?;
        Ok(ValueObject {
            id: id.ok_or(UvoError::MissingField("ValueObject.id"))?,
            asset: asset.ok_or(UvoError::MissingField("ValueObject.asset"))?,
            amount: amount.ok_or(UvoError::MissingField("ValueObject.amount"))?,
            owner: owner.ok_or(UvoError::MissingField("ValueObject.owner"))?,
            domain: domain.ok_or(UvoError::MissingField("ValueObject.domain"))?,
            lock: lock.unwrap_or(None),
            state: state.ok_or(UvoError::MissingField("ValueObject.state"))?,
            created_by: created_by.ok_or(UvoError::MissingField("ValueObject.created_by"))?,
            index: index.ok_or(UvoError::MissingField("ValueObject.index"))?,
        })
    }
}

/// Derive the identifier of an output.
pub fn derive_object_id(
    asset: AssetClassId,
    amount: Quantity,
    owner: EntityId,
    created_by: TxId,
    index: u32,
) -> ObjectId {
    let amount_bytes = amount.value().to_be_bytes();
    let index_bytes = index.to_be_bytes();
    ObjectId::from_hash(uvo_crypto::tagged_hash(
        b"UVO/1.0 object",
        &[
            asset.as_bytes(),
            &amount_bytes,
            owner.as_bytes(),
            created_by.as_bytes(),
            &index_bytes,
        ],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn domain() -> DomainId {
        DomainId::from_bytes([3u8; 32])
    }

    #[test]
    fn object_ids_are_derived_and_distinct() {
        let a = derive_object_id(
            AssetClassId::from_bytes([1u8; 32]),
            Quantity::new(10),
            EntityId::from_bytes([2u8; 32]),
            TxId::from_bytes([4u8; 32]),
            0,
        );
        let b = derive_object_id(
            AssetClassId::from_bytes([1u8; 32]),
            Quantity::new(10),
            EntityId::from_bytes([2u8; 32]),
            TxId::from_bytes([4u8; 32]),
            1,
        );
        assert_ne!(
            a, b,
            "the output index must separate two otherwise equal outputs"
        );
    }

    #[test]
    fn asset_class_roundtrips() {
        let class = AssetClass::new("TEST", 0, Some(EntityId::from_bytes([9u8; 32])), domain());
        let bytes = uvo_format::to_canonical(&class);
        let back: AssetClass = uvo_format::from_canonical(&bytes).unwrap();
        assert_eq!(class, back);
    }

    #[test]
    fn value_object_roundtrips() {
        let object = ValueObject {
            id: ObjectId::from_bytes([5u8; 32]),
            asset: AssetClassId::from_bytes([1u8; 32]),
            amount: Quantity::new(1000),
            owner: EntityId::from_bytes([2u8; 32]),
            domain: domain(),
            lock: None,
            state: ObjectState::Unspent,
            created_by: TxId::from_bytes([7u8; 32]),
            index: 0,
        };
        let bytes = uvo_format::to_canonical(&object);
        let back: ValueObject = uvo_format::from_canonical(&bytes).unwrap();
        assert_eq!(object, back);
        assert!(object.is_spendable());
    }
}
