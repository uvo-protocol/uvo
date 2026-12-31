//! Mutation-coverage tests for the authoritative state.
//!
//! `cargo mutants` showed that `balance_of`, `total_supply`, `trusts` and
//! `commitment` could be altered without a test failing; the round-trip tests in
//! `src/lib.rs` never asserted the numbers. Each test names the mutant it kills.

use uvo_format::{from_canonical, to_canonical};
use uvo_state::{IdentitySnapshot, State};
use uvo_types::{
    AssetClassId, DeviceId, DomainId, EntityId, Hash32, LockId, ObjectId, Quantity, TxId,
};
use uvo_value::{ObjectState, ValueObject};

fn asset(n: u8) -> AssetClassId {
    AssetClassId::from_bytes([n; 32])
}

fn owner(n: u8) -> EntityId {
    EntityId::from_bytes([n; 32])
}

fn object(
    asset_id: AssetClassId,
    amount: u128,
    owner_id: EntityId,
    state: ObjectState,
) -> ValueObject {
    ValueObject {
        id: ObjectId::from_bytes([(amount as u8).wrapping_add(1); 32]),
        asset: asset_id,
        amount: Quantity::new(amount),
        owner: owner_id,
        domain: DomainId::from_bytes([9u8; 32]),
        lock: None,
        state,
        created_by: TxId::from_bytes([1u8; 32]),
        index: 0,
    }
}

/// Kills the `balance_of` filter mutants (`&&` -> `||`, `==` -> `!=`): a balance
/// counts only unspent objects that match BOTH the owner and the asset.
#[test]
fn balance_of_counts_only_matching_unspent_objects() {
    let mut state = State::new(DomainId::from_bytes([9u8; 32]));
    state.objects.insert(
        ObjectId::from_bytes([1u8; 32]),
        object(asset(1), 100, owner(1), ObjectState::Unspent),
    );
    state.objects.insert(
        ObjectId::from_bytes([2u8; 32]),
        object(asset(1), 50, owner(1), ObjectState::Spent),
    );
    state.objects.insert(
        ObjectId::from_bytes([3u8; 32]),
        object(asset(1), 70, owner(2), ObjectState::Unspent),
    );
    state.objects.insert(
        ObjectId::from_bytes([4u8; 32]),
        object(asset(2), 30, owner(1), ObjectState::Unspent),
    );
    assert_eq!(
        state.balance_of(owner(1), asset(1)),
        Quantity::new(100),
        "spent and other-owner objects are excluded"
    );
    assert_eq!(state.balance_of(owner(2), asset(1)), Quantity::new(70));
    assert_eq!(state.balance_of(owner(1), asset(2)), Quantity::new(30));
    assert_eq!(state.balance_of(owner(3), asset(1)), Quantity::ZERO);
}

/// Kills the `total_supply` filter mutants: the supply of an asset class is the
/// sum of its unspent objects, across owners.
#[test]
fn total_supply_sums_unspent_objects_of_the_asset() {
    let mut state = State::new(DomainId::from_bytes([9u8; 32]));
    state.objects.insert(
        ObjectId::from_bytes([1u8; 32]),
        object(asset(1), 100, owner(1), ObjectState::Unspent),
    );
    state.objects.insert(
        ObjectId::from_bytes([2u8; 32]),
        object(asset(1), 50, owner(1), ObjectState::Spent),
    );
    state.objects.insert(
        ObjectId::from_bytes([3u8; 32]),
        object(asset(1), 70, owner(2), ObjectState::Unspent),
    );
    state.objects.insert(
        ObjectId::from_bytes([4u8; 32]),
        object(asset(2), 30, owner(1), ObjectState::Unspent),
    );
    assert_eq!(state.total_supply(asset(1)), Quantity::new(170));
    assert_eq!(state.total_supply(asset(2)), Quantity::new(30));
    assert_eq!(state.total_supply(asset(9)), Quantity::ZERO);
}

/// Kills `replace trusts -> bool with true|false` and any mutation of
/// `devices.contains`: trust is membership of the device set.
#[test]
fn trusts_is_device_set_membership() {
    let snapshot = IdentitySnapshot {
        root: Hash32::from_bytes([1u8; 32]),
        devices: vec![DeviceId::from_bytes([2u8; 32])],
        epoch: 0,
    };
    assert!(snapshot.trusts(&DeviceId::from_bytes([2u8; 32])));
    assert!(!snapshot.trusts(&DeviceId::from_bytes([3u8; 32])));
}

/// Kills a `commitment` mutant that returns a constant: the commitment is the
/// SHA-256 of the canonical bytes, and it changes when the bytes change.
#[test]
fn the_commitment_is_the_hash_of_the_canonical_bytes() {
    let mut state = State::new(DomainId::from_bytes([9u8; 32]));
    let empty = state.commitment();
    assert_eq!(empty, uvo_crypto::sha256(&state.to_bytes()));
    assert!(!empty.is_zero());
    state.objects.insert(
        ObjectId::from_bytes([1u8; 32]),
        object(asset(1), 1, owner(1), ObjectState::Unspent),
    );
    assert_ne!(state.commitment(), empty);
    assert_eq!(state.commitment(), uvo_crypto::sha256(&state.to_bytes()));
}

/// Kills a `State` codec mutant that drops a field: every field survives a
/// canonical round trip, including a non-empty lock and a non-zero sequence.
#[test]
fn state_round_trips_with_every_field_set() {
    let mut state = State::new(DomainId::from_bytes([9u8; 32]));
    state.objects.insert(
        ObjectId::from_bytes([1u8; 32]),
        ValueObject {
            lock: Some(LockId::from_bytes([8u8; 32])),
            ..object(asset(1), 5, owner(1), ObjectState::Unspent)
        },
    );
    state.seq = 7;
    state.applied.insert(TxId::from_bytes([2u8; 32]));
    let back = State::from_bytes(&state.to_bytes()).unwrap();
    assert_eq!(state, back);
    assert_eq!(back.seq, 7);
    assert_eq!(
        back.objects[&ObjectId::from_bytes([1u8; 32])].lock,
        Some(LockId::from_bytes([8u8; 32]))
    );
}

/// Kills `replace <impl Encode for IdentitySnapshot>::encode with ()` and the
/// three `delete match arm N in <impl Decode for IdentitySnapshot>::decode`
/// mutants: a snapshot's root, device set and epoch all survive a canonical
/// round trip.
#[test]
fn identity_snapshot_round_trips_with_root_devices_and_epoch() {
    let snapshot = IdentitySnapshot {
        root: Hash32::from_bytes([1u8; 32]),
        devices: vec![
            DeviceId::from_bytes([2u8; 32]),
            DeviceId::from_bytes([3u8; 32]),
        ],
        epoch: 9,
    };
    let bytes = to_canonical(&snapshot);
    let back: IdentitySnapshot = from_canonical(&bytes).expect("decodes");
    assert_eq!(back, snapshot);
    assert_eq!(back.root, snapshot.root);
    assert_eq!(back.devices, snapshot.devices);
    assert_eq!(back.epoch, 9);
}
