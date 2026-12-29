//! The store's recorded line of saves: the cross-store conflicting-branch
//! detection `docs/limitations.md` named as missing (row A10 of the codeable
//! gap inventory).
//!
//! The line lives in `state.lineage`: one `<parent> <tip>` pair per save, the
//! parent being the commitment that save replaced (`-` when the store was
//! empty). A checked open accepts a store whose entries form one chain and
//! whose state continues the line's last recorded tip; it refuses anything
//! else with `StorageError::LineageBreak`. What the line cannot see is
//! measured here rather than assumed: two copies that diverge without ever
//! exchanging files are each internally consistent, and each opens clean.

use std::fs;
use uvo_state::State;
use uvo_storage::{StorageError, Store};
use uvo_types::DomainId;

fn domain() -> DomainId {
    DomainId::from_bytes([9u8; 32])
}

/// A distinct state per `seq` (the commitment is a function of the content).
fn state(seq: u64) -> State {
    let mut state = State::new(domain());
    state.seq = seq;
    state
}

fn lineage_text(dir: &std::path::Path) -> String {
    fs::read_to_string(dir.join("state.lineage")).unwrap()
}

/// Copy the state pair the way a partial "sync" between two directories would.
fn copy_state_pair(from: &std::path::Path, to: &std::path::Path) {
    for name in ["state.cbor", "state.commit"] {
        fs::copy(from.join(name), to.join(name)).unwrap();
    }
}

/// A store with no state has no line, and the first save starts it at `-`.
#[test]
fn a_fresh_store_starts_the_line_at_its_first_save() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert!(!dir.path().join("state.lineage").exists());
    let first = state(1);
    store.save_state(&first).unwrap();
    assert_eq!(
        lineage_text(dir.path()),
        format!("- {}\n", first.commitment().to_hex())
    );
}

/// Each entry records the commitment the save REPLACED and the one it wrote,
/// and a checked open accepts a line that chains across sessions.
#[test]
fn the_line_records_the_replaced_tip_and_chains_across_sessions() {
    let dir = tempfile::tempdir().unwrap();
    let first = state(1);
    let second = state(2);
    assert_ne!(first.commitment(), second.commitment());
    {
        let store = Store::open(dir.path()).unwrap();
        store.save_state(&first).unwrap();
    }
    {
        let store = Store::open_checked(dir.path()).unwrap();
        assert_eq!(store.load_state().unwrap().unwrap(), first);
        store.save_state(&second).unwrap();
    }
    Store::open_checked(dir.path()).unwrap();
    assert_eq!(
        lineage_text(dir.path()),
        format!(
            "- {}\n{} {}\n",
            first.commitment().to_hex(),
            first.commitment().to_hex(),
            second.commitment().to_hex()
        )
    );
}

/// Two copies that share a history and then diverge are each consistent on
/// their own; the fork becomes visible the moment one directory's state pair
/// is moved onto the other - and the checked open refuses it.
#[test]
fn a_state_that_does_not_continue_the_line_is_refused() {
    let origin = tempfile::tempdir().unwrap();
    let copy = tempfile::tempdir().unwrap();
    let first = state(1);
    let mine = state(2);
    let foreign = state(3);
    {
        let store = Store::open(origin.path()).unwrap();
        store.save_state(&first).unwrap();
        store.save_state(&mine).unwrap();
    }
    {
        let store = Store::open(copy.path()).unwrap();
        store.save_state(&first).unwrap();
        store.save_state(&foreign).unwrap();
    }
    // While the two directories are apart, each opens clean: that is the
    // limit of a local check, measured rather than assumed.
    Store::open_checked(origin.path()).unwrap();
    Store::open_checked(copy.path()).unwrap();

    // A partial sync: the origin's state pair arrives in the copy, whose line
    // still stands on its own branch.
    copy_state_pair(origin.path(), copy.path());
    match Store::open_checked(copy.path()) {
        Err(StorageError::LineageBreak { recorded, found }) => {
            assert_eq!(recorded, Some(foreign.commitment()));
            assert_eq!(found, Some(mine.commitment()));
        }
        other => panic!("expected a lineage break, got {other:?}"),
    }
    // The origin still opens checked: the refusal names only the mixed store.
    Store::open_checked(origin.path()).unwrap();
}

/// A save over a state another branch left behind records the tip it actually
/// replaced, so the line itself shows the fork at that entry.
#[test]
fn a_save_over_a_foreign_state_breaks_the_line_at_that_entry() {
    let origin = tempfile::tempdir().unwrap();
    let copy = tempfile::tempdir().unwrap();
    let first = state(1);
    let mine = state(2);
    let foreign = state(3);
    {
        let store = Store::open(origin.path()).unwrap();
        store.save_state(&first).unwrap();
        store.save_state(&mine).unwrap();
    }
    {
        let store = Store::open(copy.path()).unwrap();
        store.save_state(&first).unwrap();
        store.save_state(&foreign).unwrap();
    }
    copy_state_pair(origin.path(), copy.path());
    // An unchecked open is the recovery path; the next save is honest about
    // what it replaced.
    {
        let store = Store::open(copy.path()).unwrap();
        store.save_state(&state(4)).unwrap();
    }
    match Store::open_checked(copy.path()) {
        Err(StorageError::LineageBreak { recorded, found }) => {
            assert_eq!(recorded, Some(foreign.commitment()));
            assert_eq!(found, Some(mine.commitment()));
        }
        other => panic!("expected a lineage break at the mixed entry, got {other:?}"),
    }
}

/// A line that branches in the middle is refused even when its tip equals the
/// stored state - and a `-` parent in the middle of the line breaks it too.
#[test]
fn a_line_that_branches_in_the_middle_is_refused_by_the_chain_check() {
    let dir = tempfile::tempdir().unwrap();
    let first = state(1);
    let second = state(2);
    let third = state(3);
    {
        let store = Store::open(dir.path()).unwrap();
        store.save_state(&first).unwrap();
        store.save_state(&second).unwrap();
        store.save_state(&third).unwrap();
    }
    let forked = format!(
        "- {}\n{} {}\n{} {}\n",
        first.commitment().to_hex(),
        first.commitment().to_hex(),
        second.commitment().to_hex(),
        first.commitment().to_hex(),
        third.commitment().to_hex()
    );
    fs::write(dir.path().join("state.lineage"), &forked).unwrap();
    match Store::open_checked(dir.path()) {
        Err(StorageError::LineageBreak { recorded, found }) => {
            assert_eq!(recorded, Some(second.commitment()));
            assert_eq!(found, Some(first.commitment()));
        }
        other => panic!("expected a lineage break, got {other:?}"),
    }

    let reset_mid_line = format!(
        "- {}\n{} {}\n- {}\n",
        first.commitment().to_hex(),
        first.commitment().to_hex(),
        second.commitment().to_hex(),
        third.commitment().to_hex()
    );
    fs::write(dir.path().join("state.lineage"), &reset_mid_line).unwrap();
    match Store::open_checked(dir.path()) {
        Err(StorageError::LineageBreak { recorded, found }) => {
            assert_eq!(recorded, Some(second.commitment()));
            assert_eq!(found, None);
        }
        other => panic!("expected a lineage break at the reset entry, got {other:?}"),
    }
}

/// A store from before the line existed carries none: the checked open skips
/// the chain check, the next save adopts the line at the tip it replaced, and
/// every later check still holds. A malformed entry, by contrast, is an error.
#[test]
fn a_missing_line_is_skipped_but_a_malformed_one_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let first = state(1);
    let second = state(2);
    {
        let store = Store::open(dir.path()).unwrap();
        store.save_state(&first).unwrap();
    }
    fs::remove_file(dir.path().join("state.lineage")).unwrap();
    // Nothing to check: the open is accepted.
    Store::open_checked(dir.path()).unwrap();
    {
        let store = Store::open(dir.path()).unwrap();
        store.save_state(&second).unwrap();
    }
    // Adoption: the first entry names the tip the save actually replaced.
    assert_eq!(
        lineage_text(dir.path()),
        format!(
            "{} {}\n",
            first.commitment().to_hex(),
            second.commitment().to_hex()
        )
    );
    Store::open_checked(dir.path()).unwrap();

    // Malformed entries are refused, never skipped.
    let hex = first.commitment().to_hex();
    for malformed in [
        "\n".to_owned(),
        "-\n".to_owned(),
        format!("{hex}\n"),
        format!("{hex} {hex} extra\n"),
        "zz zz\n".to_owned(),
    ] {
        fs::write(dir.path().join("state.lineage"), &malformed).unwrap();
        match Store::open_checked(dir.path()) {
            Err(StorageError::Codec(_)) => {}
            other => panic!("expected a codec refusal for {malformed:?}, got {other:?}"),
        }
    }
}

/// Kills `replace match guard error.kind() == NotFound with true` in
/// `read_lineage`: only a genuinely MISSING line is skipped. A line that is
/// there and cannot be read is an error, or a fork would open clean.
///
/// The trigger is a directory where the file is expected: reading it fails with
/// a kind other than `NotFound` on both Linux and Windows.
#[test]
fn only_a_missing_line_is_skipped_an_unreadable_one_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    {
        let store = Store::open(dir.path()).unwrap();
        store.save_state(&state(1)).unwrap();
    }
    fs::remove_file(dir.path().join("state.lineage")).unwrap();
    fs::create_dir(dir.path().join("state.lineage")).unwrap();
    match Store::open_checked(dir.path()) {
        Err(StorageError::Codec(_)) => {}
        other => panic!("expected a codec refusal for an unreadable line, got {other:?}"),
    }
}

/// A checked open with no state on disk has nothing to check and succeeds.
#[test]
fn a_checked_open_without_a_state_has_nothing_to_check() {
    let dir = tempfile::tempdir().unwrap();
    Store::open_checked(dir.path()).unwrap();
}

/// The unreadable half of the line's reader: a `state.lineage` that exists but
/// cannot be read as a file is an error, never read as an absent line - the case
/// that kills the mutant turning the `NotFound` guard into a catch-all (found by
/// the CI mutation gate on 2026-12-29, the day the line landed).
#[test]
fn a_lineage_path_that_cannot_be_read_is_an_error_not_an_empty_line() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store.save_state(&state(1)).unwrap();
    drop(store);

    // A directory where the line should be: readable by neither platform.
    let lineage = dir.path().join("state.lineage");
    fs::remove_file(&lineage).unwrap();
    fs::create_dir(&lineage).unwrap();

    match Store::open_checked(dir.path()) {
        Err(StorageError::Codec(_)) => {}
        other => panic!("expected a codec refusal for an unreadable lineage, got {other:?}"),
    }
}
