//! Mutation-coverage tests for the value model.
//!
//! `cargo mutants` showed that the identifier derivations, `is_spendable`, the
//! `ObjectState` codec and the debug forms could be altered without a test
//! failing. Each test names the mutant it kills.

use uvo_format::{from_canonical, to_canonical};
use uvo_types::{AssetClassId, DomainId, EntityId, LockId, ObjectId, Quantity, TxId, UvoError};
use uvo_value::{derive_object_id, AssetClass, ObjectState, ValueObject};

fn domain(n: u8) -> DomainId {
    DomainId::from_bytes([n; 32])
}

/// Kills mutants of `AssetClass::derive_id` that ignore a field: the identifier
/// must depend on the symbol, the decimals, the issuer and the domain.
#[test]
fn asset_class_id_depends_on_every_field() {
    let base = AssetClass::derive_id("TEST", 0, Some(EntityId::from_bytes([9u8; 32])), domain(3));
    assert_ne!(
        base,
        AssetClass::derive_id("TESU", 0, Some(EntityId::from_bytes([9u8; 32])), domain(3)),
        "symbol"
    );
    assert_ne!(
        base,
        AssetClass::derive_id("TEST", 1, Some(EntityId::from_bytes([9u8; 32])), domain(3)),
        "decimals"
    );
    assert_ne!(
        base,
        AssetClass::derive_id("TEST", 0, Some(EntityId::from_bytes([8u8; 32])), domain(3)),
        "issuer identity"
    );
    assert_ne!(
        base,
        AssetClass::derive_id("TEST", 0, Some(EntityId::from_bytes([9u8; 32])), domain(4)),
        "domain"
    );
    // An absent issuer is a distinct class from one issued by identity 9.
    assert_ne!(
        AssetClass::derive_id("TEST", 0, None, domain(3)),
        base,
        "issued vs unissued"
    );
    // Known collapse, deliberate and documented here so it does not surprise a
    // reader: `derive_id` encodes an absent issuer as the all-zero bytes, so
    // `None` and `Some(EntityId::ZERO)` derive the SAME identifier. The all-zero
    // identity is "no identity" everywhere else in UVO, so this is consistent.
    assert_eq!(
        AssetClass::derive_id("TEST", 0, None, domain(3)),
        AssetClass::derive_id("TEST", 0, Some(EntityId::ZERO), domain(3)),
    );
}

/// Kills `replace <impl Debug for AssetClass>::fmt with Ok(Default::default())`.
#[test]
fn asset_class_debug_names_the_symbol() {
    let class = AssetClass::new("EUR", 2, None, domain(3));
    assert_eq!(
        format!("{class:?}"),
        format!("AssetClass(EUR {})", class.id)
    );
}

/// Kills the `is_spendable` mutants (`&&` -> `||`, `==` -> `!=`,
/// `is_none` -> `is_some`): an object is spendable only when it is unspent AND
/// unlocked.
#[test]
fn is_spendable_requires_unspent_and_unlocked() {
    let base = ValueObject {
        id: ObjectId::from_bytes([5u8; 32]),
        asset: AssetClassId::from_bytes([1u8; 32]),
        amount: Quantity::new(10),
        owner: EntityId::from_bytes([2u8; 32]),
        domain: domain(3),
        lock: None,
        state: ObjectState::Unspent,
        created_by: TxId::from_bytes([7u8; 32]),
        index: 0,
    };
    assert!(base.is_spendable());
    let spent = ValueObject {
        state: ObjectState::Spent,
        ..base.clone()
    };
    assert!(!spent.is_spendable(), "a spent object is not spendable");
    let locked = ValueObject {
        lock: Some(LockId::from_bytes([6u8; 32])),
        ..base.clone()
    };
    assert!(!locked.is_spendable(), "a locked object is not spendable");
    let both = ValueObject {
        state: ObjectState::Spent,
        lock: Some(LockId::from_bytes([6u8; 32])),
        ..base
    };
    assert!(!both.is_spendable());
}

/// Kills `replace <impl Debug for ValueObject>::fmt with Ok(Default::default())`.
#[test]
fn value_object_debug_names_owner_and_amount() {
    let object = ValueObject {
        id: ObjectId::from_bytes([5u8; 32]),
        asset: AssetClassId::from_bytes([1u8; 32]),
        amount: Quantity::new(1000),
        owner: EntityId::from_bytes([2u8; 32]),
        domain: domain(3),
        lock: None,
        state: ObjectState::Unspent,
        created_by: TxId::from_bytes([7u8; 32]),
        index: 0,
    };
    let text = format!("{object:?}");
    assert!(text.starts_with("ValueObject("), "{text}");
    assert!(text.contains("1000"), "{text}");
    assert!(text.contains(&format!("owner={}", object.owner)), "{text}");
    assert!(
        text.contains("01010101"),
        "the asset id is truncated to 8 hex chars: {text}"
    );
}

/// Kills the `ObjectState` encode/decode mutants: unspent encodes as 0, spent as
/// 1, and each decodes back to itself.
#[test]
fn object_state_round_trips_to_its_discriminant() {
    assert_eq!(to_canonical(&ObjectState::Unspent), vec![0]);
    assert_eq!(to_canonical(&ObjectState::Spent), vec![1]);
    assert_eq!(
        from_canonical::<ObjectState>(&[0]).unwrap(),
        ObjectState::Unspent
    );
    assert_eq!(
        from_canonical::<ObjectState>(&[1]).unwrap(),
        ObjectState::Spent
    );
    assert_eq!(
        from_canonical::<ObjectState>(&[2]),
        Err(UvoError::Malformed("unknown ObjectState"))
    );
}

/// Kills mutants of `derive_object_id` that ignore a field.
#[test]
fn object_id_depends_on_every_field() {
    let base = derive_object_id(
        AssetClassId::from_bytes([1u8; 32]),
        Quantity::new(10),
        EntityId::from_bytes([2u8; 32]),
        TxId::from_bytes([4u8; 32]),
        0,
    );
    assert_ne!(
        base,
        derive_object_id(
            AssetClassId::from_bytes([9u8; 32]),
            Quantity::new(10),
            EntityId::from_bytes([2u8; 32]),
            TxId::from_bytes([4u8; 32]),
            0
        ),
        "asset"
    );
    assert_ne!(
        base,
        derive_object_id(
            AssetClassId::from_bytes([1u8; 32]),
            Quantity::new(11),
            EntityId::from_bytes([2u8; 32]),
            TxId::from_bytes([4u8; 32]),
            0
        ),
        "amount"
    );
    assert_ne!(
        base,
        derive_object_id(
            AssetClassId::from_bytes([1u8; 32]),
            Quantity::new(10),
            EntityId::from_bytes([3u8; 32]),
            TxId::from_bytes([4u8; 32]),
            0
        ),
        "owner"
    );
    assert_ne!(
        base,
        derive_object_id(
            AssetClassId::from_bytes([1u8; 32]),
            Quantity::new(10),
            EntityId::from_bytes([2u8; 32]),
            TxId::from_bytes([5u8; 32]),
            0
        ),
        "creating transaction"
    );
    assert_ne!(
        base,
        derive_object_id(
            AssetClassId::from_bytes([1u8; 32]),
            Quantity::new(10),
            EntityId::from_bytes([2u8; 32]),
            TxId::from_bytes([4u8; 32]),
            1
        ),
        "index"
    );
}

/// Kills the `index > u32::MAX` guard in `ValueObject::decode`: an object index
/// that does not fit a `u32` is malformed, not truncated.
#[test]
fn a_value_object_index_beyond_u32_is_refused() {
    let object = ValueObject {
        id: ObjectId::from_bytes([5u8; 32]),
        asset: AssetClassId::from_bytes([1u8; 32]),
        amount: Quantity::new(1),
        owner: EntityId::from_bytes([2u8; 32]),
        domain: domain(3),
        lock: None,
        state: ObjectState::Unspent,
        created_by: TxId::from_bytes([7u8; 32]),
        index: u32::MAX,
    };
    let good = to_canonical(&object);
    assert_eq!(from_canonical::<ValueObject>(&good).unwrap(), object);
    // The same encoding with the index widened to 2^32 must be refused.
    let mut widened = good.clone();
    // Replace the single-byte index (`0x1a ff ff ff ff` is the 4-byte form of
    // u32::MAX) with the 8-byte form `0x1b 00 00 00 01 00 00 00 00` (2^32).
    let n = widened.len();
    assert_eq!(
        &widened[n - 5..],
        &[0x1a, 0xff, 0xff, 0xff, 0xff],
        "index is the last field"
    );
    widened.truncate(n - 5);
    widened.extend_from_slice(&[0x1b, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00]);
    assert_eq!(
        from_canonical::<ValueObject>(&widened),
        Err(UvoError::Malformed("object index out of range"))
    );
}
