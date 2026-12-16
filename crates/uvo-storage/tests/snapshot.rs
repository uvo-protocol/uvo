//! The stored snapshot and its anchor: the pair round-trips through the store
//! and every disagreement between the two parts is refused, naming what
//! disagreed.
//!
//! The states here are built directly (the storage layer's business is bytes,
//! not economic transitions; the engine-level tests live beside `uvo-state`).

use std::fs;
use uvo_state::{CompactPlan, Snapshot, SnapshotAnchor, State};
use uvo_storage::{plan_from_log, StorageError, Store};
use uvo_transaction::{Output, Transaction, TxBody};
use uvo_types::{ChainId, DomainId, EntityId, ObjectId, Quantity, TxId};
use uvo_value::{AssetClass, ObjectState, ValueObject};

fn domain() -> DomainId {
    DomainId::from_bytes([1u8; 32])
}

fn owner(n: u8) -> EntityId {
    EntityId::from_bytes([n; 32])
}

fn object(id: u8, state: ObjectState, owner_byte: u8) -> ValueObject {
    ValueObject {
        id: ObjectId::from_bytes([id; 32]),
        asset: AssetClass::new("T", 0, None, domain()).id,
        amount: Quantity::new(10),
        owner: owner(owner_byte),
        domain: domain(),
        lock: None,
        state,
        created_by: TxId::from_bytes([id; 32]),
        index: 0,
    }
}

/// A transfer that spends `ObjectId([1; 32])`.
fn spending_transfer() -> Transaction {
    Transaction {
        domain: domain(),
        chain: ChainId::from_bytes([2u8; 32]),
        timestamp: 1,
        nonce: 1,
        body: TxBody::Transfer {
            inputs: vec![ObjectId::from_bytes([1u8; 32])],
            outputs: vec![Output {
                to: owner(2),
                amount: Quantity::new(10),
            }],
            memo: None,
        },
        signers: vec![],
    }
}

/// A state with one live object, two engine-shaped tombstones and an applied
/// set that names the spending transfer.
fn fixture() -> (State, Transaction) {
    let mut state = State::new(domain());
    state.objects.insert(
        ObjectId::from_bytes([1u8; 32]),
        object(1, ObjectState::Spent, 3),
    );
    state.objects.insert(
        ObjectId::from_bytes([3u8; 32]),
        object(3, ObjectState::Spent, 4),
    );
    state.objects.insert(
        ObjectId::from_bytes([2u8; 32]),
        object(2, ObjectState::Unspent, 3),
    );
    let spend = spending_transfer();
    state.applied.insert(spend.id());
    state.applied.insert(TxId::from_bytes([7u8; 32]));
    (state, spend)
}

/// The pair round-trips: `compact_plan` reads the store's own log, the snapshot
/// verifies against its source *before* it is stored and against the anchor
/// *after* it is reloaded, and the materialised state keeps every fact the
/// engine reads.
#[test]
fn a_snapshot_round_trips_and_verifies_before_and_after_storage() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let (state, spend) = fixture();
    store.append_tx(&spend).unwrap();

    let plan = store.compact_plan(&state).unwrap();
    assert!(
        plan.is_droppable(&spend.id()),
        "the log proves the transfer spend-like"
    );
    let snapshot = Snapshot::take(&state, &plan);

    // Before: the anchor re-derives from the state it was taken from.
    snapshot
        .verify_source(&state, &plan)
        .expect("the anchor describes its source");
    store.save_snapshot(&snapshot).unwrap();

    // After: a fresh open verifies the pair against the anchor.
    drop(store);
    let reopened = Store::open(dir.path()).unwrap();
    let loaded = reopened
        .load_snapshot()
        .unwrap()
        .expect("a snapshot was stored");
    assert_eq!(loaded, snapshot);
    loaded.verify().expect("the reloaded pair verifies");
    loaded
        .verify_source(&state, &plan)
        .expect("the reloaded anchor still re-derives from the source");

    // The materialised state carries the tombstone facts and the unspent
    // object; the dropped applied id is the only applied entry gone.
    let restored = loaded.materialise();
    assert!(restored.objects[&ObjectId::from_bytes([1u8; 32])].state == ObjectState::Spent);
    assert_eq!(restored.objects.len(), 3);
    assert!(!restored.applied.contains(&spend.id()));
    assert!(restored.applied.contains(&TxId::from_bytes([7u8; 32])));
}

/// The anchor alone re-verifies the pair from its canonical bytes, and its
/// recorded fields are the ones the state re-derives.
#[test]
fn the_stored_anchor_re_verifies_the_compacted_form() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let (state, spend) = fixture();
    store.append_tx(&spend).unwrap();
    let plan = store.compact_plan(&state).unwrap();
    let snapshot = Snapshot::take(&state, &plan);
    store.save_snapshot(&snapshot).unwrap();

    let anchor_bytes = fs::read(dir.path().join("snapshot.anchor")).unwrap();
    let anchor: SnapshotAnchor = uvo_format::from_canonical(&anchor_bytes).expect("decodes");
    assert_eq!(anchor, snapshot.anchor);
    assert_eq!(anchor.source, state.commitment());
    assert_eq!(anchor.spent_count, 2);
    assert_eq!(anchor.applied_total, 2);
    assert_eq!(anchor.applied_kept, 1);
    anchor
        .verify_compacted(&snapshot.compacted)
        .expect("the anchor alone verifies the compacted form");
}

/// A raw byte flipped inside the stored compacted form is refused: the pair no
/// longer agrees, and the refusal names both commitments.
#[test]
fn a_tampered_compacted_form_is_refused_naming_the_commitments() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let (state, spend) = fixture();
    store.append_tx(&spend).unwrap();
    let snapshot = Snapshot::take(&state, &store.compact_plan(&state).unwrap());
    store.save_snapshot(&snapshot).unwrap();
    drop(store);

    // The last byte of the compacted encoding is the last byte of the highest
    // tombstone's owner — flipping it keeps the CBOR decodable and changes the
    // commitment, which is exactly the attack the anchor catches.
    let path = dir.path().join("snapshot.cbor");
    let mut bytes = fs::read(&path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    fs::write(&path, &bytes).unwrap();

    let reopened = Store::open(dir.path()).unwrap();
    match reopened.load_snapshot() {
        Err(StorageError::Snapshot(uvo_state::AnchorError::CompactedMismatch {
            expected,
            found,
        })) => {
            assert_eq!(expected, snapshot.anchor.compacted);
            assert_ne!(expected, found);
        }
        other => panic!("expected a compacted mismatch, got {other:?}"),
    }
    assert!(
        StorageError::Snapshot(uvo_state::AnchorError::CompactedMismatch {
            expected: snapshot.anchor.compacted,
            found: snapshot.anchor.source,
        })
        .to_string()
        .contains("snapshot commitment mismatch")
    );
}

/// A compacted form without its anchor is an incomplete pair and is refused; an
/// anchor without a compacted form is simply no snapshot yet.
#[test]
fn an_incomplete_pair_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let (state, spend) = fixture();
    store.append_tx(&spend).unwrap();
    let snapshot = Snapshot::take(&state, &store.compact_plan(&state).unwrap());
    store.save_snapshot(&snapshot).unwrap();

    // Remove the anchor: the compacted form alone cannot be verified.
    fs::remove_file(dir.path().join("snapshot.anchor")).unwrap();
    match store.load_snapshot() {
        Err(StorageError::Codec(uvo_types::UvoError::MissingField(name))) => {
            assert_eq!(name, "snapshot.anchor");
        }
        other => panic!("expected a missing anchor, got {other:?}"),
    }

    // Remove the compacted form: no snapshot yet (the anchor is a pin, not a
    // state).
    fs::remove_file(dir.path().join("snapshot.cbor")).unwrap();
    assert!(store.load_snapshot().unwrap().is_none());
}

/// An empty store has no snapshot, and a pair whose parts disagree is refused
/// at write time — nothing is written.
#[test]
fn a_lying_pair_is_refused_at_write_time() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert!(store.load_snapshot().unwrap().is_none());

    let (state, _spend) = fixture();
    let plan = CompactPlan::keep_all();
    let mut snapshot = Snapshot::take(&state, &plan);
    // Make the compacted form disagree with its own anchor.
    snapshot
        .compacted
        .spent
        .get_mut(&ObjectId::from_bytes([1u8; 32]))
        .expect("present")
        .owner = owner(9);
    match store.save_snapshot(&snapshot) {
        Err(StorageError::Snapshot(uvo_state::AnchorError::CompactedMismatch { .. })) => {}
        other => panic!("expected a compacted mismatch, got {other:?}"),
    }
    assert!(!dir.path().join("snapshot.cbor").exists());
    assert!(!dir.path().join("snapshot.anchor").exists());
}

/// `plan_from_log` is fail-closed outside the store too: an applied id whose
/// transaction the log does not hold is kept.
#[test]
fn an_applied_id_without_its_transaction_is_kept() {
    let (state, spend) = fixture();
    let plan = plan_from_log(&state, &[]);
    assert!(!plan.is_droppable(&spend.id()));
    assert!(plan.droppable().is_empty());
    let plan = plan_from_log(&state, std::slice::from_ref(&spend));
    assert!(plan.is_droppable(&spend.id()));
}

/// Only `NotFound` means "no snapshot has been written": a path that EXISTS
/// but cannot be read is a read error, and an unreadable anchor is a read
/// error too, not a missing one. A directory where the file belongs produces
/// a non-`NotFound` error on every platform, and the file names are the
/// documented ones (`snapshot.cbor`, `snapshot.anchor`).
#[test]
fn an_unreadable_snapshot_or_anchor_is_a_read_error_not_an_absent_one() {
    // No file at all: the documented `Ok(None)`.
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert!(
        store.load_snapshot().unwrap().is_none(),
        "an empty store has no snapshot"
    );

    // The snapshot path exists as a DIRECTORY: the read fails with a kind
    // that is not NotFound and must be reported as a read error.
    std::fs::create_dir(dir.path().join("snapshot.cbor")).unwrap();
    match store.load_snapshot() {
        Err(StorageError::Codec(uvo_types::UvoError::Malformed(message))) => {
            assert_eq!(message, "cannot read the snapshot");
        }
        other => panic!("an unreadable snapshot must be a read error, got {other:?}"),
    }

    // A stored pair whose anchor is now unreadable: the pair is incomplete in
    // a way that is NOT "the anchor was never written".
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let (state, spend) = fixture();
    store.append_tx(&spend).unwrap();
    let plan = store.compact_plan(&state).unwrap();
    let snapshot = Snapshot::take(&state, &plan);
    store.save_snapshot(&snapshot).unwrap();
    std::fs::remove_file(dir.path().join("snapshot.anchor")).unwrap();
    std::fs::create_dir(dir.path().join("snapshot.anchor")).unwrap();
    match store.load_snapshot() {
        Err(StorageError::Codec(uvo_types::UvoError::Malformed(message))) => {
            assert_eq!(message, "cannot read the snapshot anchor");
        }
        other => panic!("an unreadable anchor must be a read error, got {other:?}"),
    }
}
