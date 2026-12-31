//! Durability and single-writer behaviour for the local store.
//!
//! These tests pin the two properties `spec/consensus/finality.md` §2 claimed
//! the store did **not** have: a crash-atomic replacement of the state pair, and
//! detection of a second writer.

use std::fs;
use uvo_state::State;
use uvo_storage::{StorageError, Store};
use uvo_types::DomainId;

fn domain() -> DomainId {
    DomainId::from_bytes([9u8; 32])
}

/// Saving a second state replaces the state and its commitment as one pair: a
/// reader that loads them together never sees them disagree, and the on-disk
/// mirror is replaced too.
#[test]
fn a_state_and_commitment_are_replaced_together() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();

    let first = State::new(domain());
    store.save_state(&first).unwrap();

    let mut second = first.clone();
    second.seq = 7;
    store.save_state(&second).unwrap();

    // The reader path derives the commitment from the same atomic state.
    let loaded = store.load_state().unwrap().unwrap();
    assert_eq!(loaded, second);
    assert_eq!(
        store.load_commitment().unwrap().unwrap(),
        loaded.commitment(),
        "the commitment a reader sees must be the one the state commits to"
    );

    // The mirror file was replaced together with the state.
    let mirror = fs::read_to_string(dir.path().join("state.commit")).unwrap();
    assert_eq!(mirror.trim(), second.commitment().to_hex());

    // The atomic write leaves no temporary file behind.
    assert!(!dir.path().join("state.cbor.tmp").exists());
    assert!(!dir.path().join("state.commit.tmp").exists());
}

/// A `state.commit` that does not match the state is refused on a checked open.
#[test]
fn a_commitment_that_does_not_match_the_state_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let state = State::new(domain());
    store.save_state(&state).unwrap();
    drop(store);

    // A commitment that is valid hex but not this state's commitment.
    let wrong = "00".repeat(32);
    fs::write(dir.path().join("state.commit"), &wrong).unwrap();

    match Store::open_checked(dir.path()) {
        Err(StorageError::CommitmentMismatch { expected, found }) => {
            assert_eq!(expected, state.commitment());
            assert_ne!(found, expected);
        }
        other => panic!("expected a commitment mismatch, got {other:?}"),
    }

    // The refused open released its claim: a fresh open still works.
    let reopened = Store::open(dir.path()).unwrap();
    assert_eq!(reopened.root(), dir.path());
}

/// A second opener is refused, and the error names the process that holds the
/// claim.
#[test]
fn a_second_writer_is_refused_and_the_holder_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let first = Store::open(dir.path()).unwrap();

    match Store::open(dir.path()) {
        Err(StorageError::SecondWriter { holder }) => {
            assert_eq!(holder.pid, std::process::id());
        }
        other => panic!("expected a second-writer refusal, got {other:?}"),
    }

    drop(first);
}

/// Dropping the store releases the claim, so the directory can be opened again.
#[test]
fn dropping_the_store_releases_the_claim() {
    let dir = tempfile::tempdir().unwrap();
    {
        let store = Store::open(dir.path()).unwrap();
        assert!(dir.path().join("store.lock").exists());
        drop(store);
    }
    assert!(
        !dir.path().join("store.lock").exists(),
        "the claim must be released on drop"
    );
    let reopened = Store::open(dir.path()).unwrap();
    assert!(dir.path().join("store.lock").exists());
    drop(reopened);
}

/// A stale lock can be broken explicitly; a live one cannot.
#[test]
fn a_stale_lock_can_be_broken_explicitly_and_a_live_one_cannot() {
    let dir = tempfile::tempdir().unwrap();

    // Live: the current process holds the claim, so a break must refuse and the
    // lock must survive.
    let store = Store::open(dir.path()).unwrap();
    match Store::break_lock(dir.path()) {
        Err(StorageError::LiveHolder { holder }) => {
            assert_eq!(holder.pid, std::process::id());
        }
        // On a platform with no liveness probe, the refusal is the conservative
        // "cannot verify" error instead of "live" — still a refusal.
        Err(StorageError::LockUnverifiable { .. }) => {}
        other => panic!("expected a refusal to break a live lock, got {other:?}"),
    }
    assert!(dir.path().join("store.lock").exists());
    drop(store);

    // Stale (pid reused): a lock naming this pid but a different process start
    // is a holder that no longer exists, and may be broken.
    fs::write(
        dir.path().join("store.lock"),
        format!(
            "pid {}\nstart not-the-real-start-marker\n",
            std::process::id()
        ),
    )
    .unwrap();
    Store::break_lock(dir.path()).expect("a lock with a mismatched start marker is stale");
    assert!(!dir.path().join("store.lock").exists());

    // Stale (process gone): a pid that cannot be a live process is broken.
    fs::write(dir.path().join("store.lock"), "pid 4000000000\nstart 1\n").unwrap();
    Store::break_lock(dir.path()).expect("a lock whose holder process is gone is stale");
    assert!(!dir.path().join("store.lock").exists());
}
