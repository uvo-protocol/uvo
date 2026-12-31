//! Mutation-coverage tests for local persistence.
//!
//! `cargo mutants` showed that the log framing and the missing-file paths could
//! be altered without a test failing. Each test names the mutant it kills.
//!
//! Only `uvo-state`, `uvo-transaction` and `uvo-types` are used: `uvo-storage`
//! does not depend on `uvo-value`, so a state is made non-trivial through the
//! fields this crate already sees (`seq`, `applied`).

use uvo_state::State;
use uvo_storage::Store;
use uvo_transaction::{Transaction, TxBody};
use uvo_types::{ChainId, DomainId, LockId, TxId, UvoError};

fn tx(lock: u8, nonce: u64) -> Transaction {
    Transaction {
        domain: DomainId::from_bytes([9u8; 32]),
        chain: ChainId::from_bytes([1u8; 32]),
        timestamp: nonce,
        nonce,
        body: TxBody::Unlock {
            lock: LockId::from_bytes([lock; 32]),
        },
        signers: vec![],
    }
}

/// Kills a mutation of the length-prefixed log framing (the `+`/`-` and index
/// arithmetic in `append_tx`/`read_log`): each transaction reads back exactly.
#[test]
fn the_log_frames_each_transaction_exactly() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let first = tx(1, 1);
    let second = tx(2, 2);
    store.append_tx(&first).unwrap();
    store.append_tx(&second).unwrap();
    let log = store.read_log().unwrap();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0], first);
    assert_eq!(log[1], second);
    assert_ne!(log[0], log[1], "the two frames must not be confused");
}

/// Kills a mutation of the missing-file branches: an empty store has no state,
/// no commitment and an empty log -- not errors.
#[test]
fn an_empty_store_reports_absence_not_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.load_state().unwrap(), None);
    assert_eq!(store.load_commitment().unwrap(), None);
    assert!(store.read_log().unwrap().is_empty());
}

/// Kills `replace match guard error.kind() == NotFound with true` in
/// `load_state`, `load_commitment` and `read_log`: only a genuinely MISSING file
/// means "absent". Any other read failure is an error.
///
/// The trigger is a directory where each file is expected: reading it fails with
/// a kind other than `NotFound` on both Linux and Windows.
#[test]
fn only_a_missing_file_means_absence() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    std::fs::create_dir(dir.path().join("state.cbor")).unwrap();
    std::fs::create_dir(dir.path().join("state.commit")).unwrap();
    std::fs::create_dir(dir.path().join("transactions.log")).unwrap();
    assert!(matches!(store.load_state(), Err(UvoError::Malformed(_))));
    assert!(matches!(
        store.load_commitment(),
        Err(UvoError::Malformed(_))
    ));
    assert!(matches!(store.read_log(), Err(UvoError::Malformed(_))));
}

/// Kills a mutation of the commitment file handling: what is written is what is
/// read back, and it matches the state's own commitment.
#[test]
fn the_saved_commitment_matches_the_state() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let mut state = State::new(DomainId::from_bytes([9u8; 32]));
    state.applied.insert(TxId::from_bytes([3u8; 32]));
    state.seq = 4;
    store.save_state(&state).unwrap();
    assert_eq!(
        store.load_commitment().unwrap().unwrap(),
        state.commitment()
    );
    assert_eq!(store.load_state().unwrap().unwrap(), state);
}

/// Kills a mutation of `Store::root`: it returns the directory the store was
/// opened at.
#[test]
fn store_root_is_the_opened_directory() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.root(), dir.path());
}

/// A truncated log frame is a malformed log, not a silent short read.
#[test]
fn a_truncated_log_frame_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store.append_tx(&tx(1, 1)).unwrap();
    let log = dir.path().join("transactions.log");
    let mut bytes = std::fs::read(&log).unwrap();
    bytes.pop();
    std::fs::write(&log, &bytes).unwrap();
    assert!(matches!(store.read_log(), Err(UvoError::Malformed(_))));
}
