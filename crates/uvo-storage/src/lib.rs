//! Local persistence for the Genesis phase.
//!
//! A [`Store`] is a directory holding a canonical state snapshot and an
//! append-only log of the transactions that produced it. There is no database,
//! no server and no network: the file format is the same canonical CBOR the
//! wire uses, so a state written here can be read by any UVO implementation.
//!
//! The store is intentionally minimal — it snapshots and appends. Recovery of
//! the in-memory state from the log (replay) lives with the caller, which is
//! where the verification belongs.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use uvo_state::State;
use uvo_transaction::Transaction;
use uvo_types::UvoError;

const STATE_FILE: &str = "state.cbor";
const COMMIT_FILE: &str = "state.commit";
const LOG_FILE: &str = "transactions.log";

/// A directory-backed store.
pub struct Store {
    root: PathBuf,
}

impl Store {
    /// Open (creating if needed) a store at `root`.
    pub fn open(root: impl AsRef<Path>) -> Result<Store, UvoError> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root).map_err(|_| UvoError::Malformed("cannot create the store dir"))?;
        Ok(Store { root })
    }

    fn state_path(&self) -> PathBuf {
        self.root.join(STATE_FILE)
    }

    fn commit_path(&self) -> PathBuf {
        self.root.join(COMMIT_FILE)
    }

    fn log_path(&self) -> PathBuf {
        self.root.join(LOG_FILE)
    }

    /// Write the state snapshot and its commitment.
    pub fn save_state(&self, state: &State) -> Result<(), UvoError> {
        fs::write(self.state_path(), state.to_bytes())
            .map_err(|_| UvoError::Malformed("cannot write the state"))?;
        fs::write(self.commit_path(), state.commitment().to_hex())
            .map_err(|_| UvoError::Malformed("cannot write the commitment"))?;
        Ok(())
    }

    /// Read the state snapshot, if one exists.
    pub fn load_state(&self) -> Result<Option<State>, UvoError> {
        match fs::read(self.state_path()) {
            Ok(bytes) => Ok(Some(State::from_bytes(&bytes)?)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(UvoError::Malformed("cannot read the state")),
        }
    }

    /// Read the stored commitment, if one exists.
    pub fn load_commitment(&self) -> Result<Option<uvo_types::Hash32>, UvoError> {
        match fs::read_to_string(self.commit_path()) {
            Ok(text) => Ok(Some(uvo_types::Hash32::from_hex(text.trim())?)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(UvoError::Malformed("cannot read the commitment")),
        }
    }

    /// Append a transaction to the log. Each entry is length-prefixed so the
    /// log can be parsed without a schema.
    pub fn append_tx(&self, tx: &Transaction) -> Result<(), UvoError> {
        use std::io::Write as _;
        let bytes = uvo_format::to_canonical(tx);
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.log_path())
            .map_err(|_| UvoError::Malformed("cannot open the log"))?;
        let len = bytes.len() as u32;
        file.write_all(&len.to_be_bytes())
            .and_then(|()| file.write_all(&bytes))
            .map_err(|_| UvoError::Malformed("cannot append to the log"))?;
        Ok(())
    }

    /// Read every transaction from the log.
    pub fn read_log(&self) -> Result<Vec<Transaction>, UvoError> {
        let bytes = match fs::read(self.log_path()) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(UvoError::Malformed("cannot read the log")),
        };
        let mut out = Vec::new();
        let mut cursor = 0usize;
        while cursor + 4 <= bytes.len() {
            let mut len_bytes = [0u8; 4];
            len_bytes.copy_from_slice(&bytes[cursor..cursor + 4]);
            cursor += 4;
            let len = u32::from_be_bytes(len_bytes) as usize;
            let end = cursor
                .checked_add(len)
                .ok_or(UvoError::Malformed("log length overflow"))?;
            let frame = bytes
                .get(cursor..end)
                .ok_or(UvoError::Malformed("truncated log frame"))?;
            out.push(uvo_format::from_canonical::<Transaction>(frame)?);
            cursor = end;
        }
        Ok(out)
    }

    /// The store directory.
    pub fn root(&self) -> &Path {
        &self.root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uvo_transaction::TxBody;
    use uvo_types::{ChainId, DomainId, LockId};

    fn sample_tx() -> Transaction {
        Transaction {
            domain: DomainId::from_bytes([9u8; 32]),
            chain: ChainId::from_bytes([1u8; 32]),
            timestamp: 5,
            nonce: 1,
            body: TxBody::Unlock {
                lock: LockId::from_bytes([2u8; 32]),
            },
            signers: vec![],
        }
    }

    #[test]
    fn state_and_log_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let state = State::new(DomainId::from_bytes([9u8; 32]));
        store.save_state(&state).unwrap();
        let loaded = store.load_state().unwrap().unwrap();
        assert_eq!(state, loaded);
        assert_eq!(store.load_commitment().unwrap().unwrap(), state.commitment());

        store.append_tx(&sample_tx()).unwrap();
        store.append_tx(&sample_tx()).unwrap();
        assert_eq!(store.read_log().unwrap().len(), 2);
    }
}
