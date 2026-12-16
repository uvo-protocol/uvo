//! An append-only, hash-chained audit log of applied transactions.
//!
//! This is the operator's record: every transaction a local tool applied is
//! appended once, in order, and the entries are chained so a later reader can
//! prove that nothing was edited, removed or reordered between the first entry
//! and the last. It is deliberately separate from [`crate::Store`]: a store
//! holds the state, the audit log holds the *history*, and it can be verified
//! from its bytes alone, wherever the operator keeps them.
//!
//! ## What the log does not do
//!
//! * **It invents no crypto.** The chain reuses the hashes the workspace
//!   already has: an entry's own hash is [`uvo_crypto::tagged_hash`] over its
//!   fields (domain-separated and length-prefixed, so two fields can never be
//!   confused), and the payload hash is [`uvo_crypto::sha256`] — the same hash
//!   UVO uses for a transaction id and a state commitment. No new primitive.
//! * **It reads no clock and no randomness.** Every value in the log comes
//!   from its caller; the same appends produce byte-identical logs on every
//!   machine.
//! * **[`AuditLog::append`] is the only write.** There is deliberately no API
//!   to edit, remove, reorder or truncate an entry — not even a private one —
//!   and [`AuditLog::create`] never overwrites an existing file. A log whose
//!   contents its writer could revise after the fact would be an alibi, not an
//!   audit trail.
//! * It is a **local artifact, not a wire object**: the framing and encoding
//!   follow the canonical CBOR conventions of this crate, but no conformance
//!   vector and no protocol rule depends on it.
//!
//! ## What [`verify_bytes`] proves, and what it does not
//!
//! It walks the frames in order and reports the FIRST break, with the sequence
//! number where the walk could not continue and the reason: a malformed frame,
//! a missing entry, a sequence that stepped backwards (reordered entries), a
//! broken `prev` link, or an entry whose content does not hash to the hash
//! stored with it. A byte flipped anywhere in a stored log is refused, and so
//! is a naive edit, deletion or swap of entries.
//!
//! It does **not** stop a rewriter who recomputes the hashes of every entry
//! from the tampered one onward — a hash chain without a key cannot, and this
//! module may not invent one. The defence is an *anchor*: the head hash
//! reported by [`Verified`] (and returned by every [`AuditLog::append`]) is
//! what an operator pins outside the log — a signed record, a witness, a
//! printout — so a rewritten log no longer reaches the pinned anchor.
//!
//! ## Format
//!
//! Each entry is one canonical CBOR map ([`Encode`]/[`Decode`]) framed the
//! same way the store's transaction log frames its records: a big-endian
//! `u32` length, then that many bytes. The map has six fields: `seq` (key 1),
//! `prev` (2), `kind` (3), `payload` (4), `label` (5) and the entry's own
//! `hash` (6).

use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use uvo_format::{Decode, Encode, MapReader};
use uvo_types::{Hash32, UvoError};

/// Domain tag of an entry's hash, so an audit hash can never be replayed as
/// any other UVO hash and vice versa.
const ENTRY_DOMAIN: &[u8] = b"UVO/1.0 audit entry";

/// Width of a frame's length prefix, matching the store's transaction log.
const FRAME_LEN_BYTES: usize = 4;

/// What an audit entry records.
///
/// A kind is a number on the wire. A future kind gets a **new** number;
/// numbers are never reused, the same rule the instruction registry follows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AuditKind {
    /// A transaction the engine accepted and applied to the state.
    Transaction = 1,
}

impl AuditKind {
    /// The kind's number on the wire.
    pub fn code(self) -> u64 {
        match self {
            AuditKind::Transaction => 1,
        }
    }

    /// Parse a wire number; an unknown kind is refused rather than guessed.
    fn from_code(code: u64) -> Result<AuditKind, UvoError> {
        match code {
            1 => Ok(AuditKind::Transaction),
            _ => Err(UvoError::Malformed("unknown audit kind")),
        }
    }
}

impl Encode for AuditKind {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.uint(self.code());
    }
}

impl Decode for AuditKind {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        AuditKind::from_code(decoder.uint()?)
    }
}

/// One link of the chain: a sequence number, the previous entry's hash, the
/// kind, the hash of the canonical bytes the caller supplied, a caller-chosen
/// label, and the entry's own hash over all of that.
///
/// The `payload` hash is [`uvo_crypto::sha256`] of the bytes the caller
/// passes to [`AuditLog::append`]. That convention is what makes the entry
/// *checkable against the thing it records*: append a transaction's canonical
/// bytes and the payload hash equals the transaction id.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AuditEntry {
    /// Position in the chain, from zero.
    pub seq: u64,
    /// The hash of the entry before this one ([`Hash32::ZERO`] for the first).
    pub prev: Hash32,
    /// What this entry records.
    pub kind: AuditKind,
    /// The hash of the canonical bytes the caller supplied.
    pub payload: Hash32,
    /// The caller's human-readable label for the recorded action.
    pub label: String,
    /// The entry's own hash: [`AuditEntry::digest`] over every other field.
    pub hash: Hash32,
}

impl AuditEntry {
    /// Build an entry and seal it: `hash` is computed from every other field.
    pub fn new(
        seq: u64,
        prev: Hash32,
        kind: AuditKind,
        payload: Hash32,
        label: String,
    ) -> AuditEntry {
        let mut entry = AuditEntry {
            seq,
            prev,
            kind,
            payload,
            label,
            hash: Hash32::ZERO,
        };
        entry.hash = entry.digest();
        entry
    }

    /// The hash over the entry's content — `seq`, `prev`, `kind`, `payload`
    /// and `label` — domain-separated and unambiguous: every part is
    /// length-prefixed by [`uvo_crypto::tagged_hash`], so no two contents can
    /// produce the same hash.
    pub fn digest(&self) -> Hash32 {
        let seq = self.seq.to_be_bytes();
        let kind = self.kind.code().to_be_bytes();
        uvo_crypto::tagged_hash(
            ENTRY_DOMAIN,
            &[
                &seq,
                self.prev.as_bytes(),
                &kind,
                self.payload.as_bytes(),
                self.label.as_bytes(),
            ],
        )
    }
}

impl Encode for AuditEntry {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(6);
        encoder.uint(1);
        encoder.uint(self.seq);
        encoder.uint(2);
        self.prev.encode(encoder);
        encoder.uint(3);
        self.kind.encode(encoder);
        encoder.uint(4);
        self.payload.encode(encoder);
        encoder.uint(5);
        self.label.encode(encoder);
        encoder.uint(6);
        self.hash.encode(encoder);
    }
}

impl Decode for AuditEntry {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut seq = None;
        let mut prev = None;
        let mut kind = None;
        let mut payload = None;
        let mut label = None;
        let mut hash = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => seq = Some(decoder.uint()?),
                2 => prev = Some(Hash32::decode(decoder)?),
                3 => kind = Some(AuditKind::decode(decoder)?),
                4 => payload = Some(Hash32::decode(decoder)?),
                5 => label = Some(String::decode(decoder)?),
                6 => hash = Some(Hash32::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown audit entry field")),
            }
        }
        reader.finish()?;
        Ok(AuditEntry {
            seq: seq.ok_or(UvoError::MissingField("AuditEntry.seq"))?,
            prev: prev.ok_or(UvoError::MissingField("AuditEntry.prev"))?,
            kind: kind.ok_or(UvoError::MissingField("AuditEntry.kind"))?,
            payload: payload.ok_or(UvoError::MissingField("AuditEntry.payload"))?,
            label: label.ok_or(UvoError::MissingField("AuditEntry.label"))?,
            hash: hash.ok_or(UvoError::MissingField("AuditEntry.hash"))?,
        })
    }
}

/// Serialize one entry to its framed form: a big-endian `u32` length followed
/// by the entry's canonical bytes.
fn frame_bytes(entry: &AuditEntry) -> Vec<u8> {
    let body = uvo_format::to_canonical(entry);
    let mut frame = Vec::with_capacity(FRAME_LEN_BYTES + body.len());
    frame.extend_from_slice(&(body.len() as u32).to_be_bytes());
    frame.extend_from_slice(&body);
    frame
}

/// A failure while creating or appending to an audit log.
///
/// Only the filesystem fails this way. A chain that verifies is [`Verified`];
/// a chain that does not is a [`Break`]. Both are reports, not errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditError {
    /// The log file already exists. An audit log is never overwritten, so the
    /// caller must choose a new path (or remove the old file deliberately).
    Exists {
        /// The path that already exists.
        path: PathBuf,
    },
    /// The filesystem refused the operation.
    Io {
        /// What was being attempted.
        op: &'static str,
    },
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuditError::Exists { path } => {
                write!(f, "the audit log already exists: {}", path.display())
            }
            AuditError::Io { op } => write!(f, "cannot {op}"),
        }
    }
}

impl std::error::Error for AuditError {}

/// A chain that verified from its first entry to its last.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Verified {
    /// How many entries were verified (zero for an empty log).
    pub entries: u64,
    /// The hash of the last entry — the chain's head, the value an operator
    /// pins outside the log. [`Hash32::ZERO`] when the log is empty.
    pub head: Hash32,
}

/// The first entry at which a chain did not verify.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Break {
    /// The sequence number the breaking entry should have carried: the number
    /// of entries that verified before it. This is the entry's position in the
    /// log, which stays meaningful even when the entry's own `seq` field is
    /// the thing that is wrong.
    pub seq: u64,
    /// What was wrong with it.
    pub reason: BreakReason,
}

/// Why a chain did not verify.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BreakReason {
    /// The bytes at this position are not one framed canonical entry: a
    /// truncated frame, or bytes the canonical decoder refuses. The string is
    /// the decoder's own explanation.
    Malformed(String),
    /// No entry carries this sequence number: the entry that should sit at
    /// this position is gone, and the entry here is further ahead.
    MissingEntry {
        /// The sequence number expected at this position.
        expected: u64,
        /// The sequence number the entry actually carries.
        found: u64,
    },
    /// Entries are not in their recorded order: the sequence stepped
    /// backwards, which swapping or reordering entries produces.
    Reorder {
        /// The sequence number expected at this position.
        expected: u64,
        /// The sequence number the entry actually carries.
        found: u64,
    },
    /// The entry does not continue the chain: its `prev` is not the hash of
    /// the entry before it (for the first entry: not the zero root).
    BrokenPrevLink {
        /// The hash of the entry before this one (zero for the first entry).
        expected: Hash32,
        /// The hash this entry names.
        found: Hash32,
    },
    /// The entry's content does not hash to the hash stored with it: a byte
    /// somewhere in the entry was altered.
    HashMismatch {
        /// The hash stored inside the entry.
        stored: Hash32,
        /// The hash recomputed from the entry's content.
        recomputed: Hash32,
    },
}

impl fmt::Display for BreakReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BreakReason::Malformed(detail) => write!(f, "malformed frame: {detail}"),
            BreakReason::MissingEntry { expected, found } => write!(
                f,
                "missing entry: expected sequence {expected}, found {found}"
            ),
            BreakReason::Reorder { expected, found } => write!(
                f,
                "reordered entries: expected sequence {expected}, found {found}"
            ),
            BreakReason::BrokenPrevLink { expected, found } => {
                write!(f, "broken prev link: expected {expected}, found {found}")
            }
            BreakReason::HashMismatch { stored, recomputed } => {
                write!(f, "hash mismatch: stored {stored}, recomputed {recomputed}")
            }
        }
    }
}

impl fmt::Display for Break {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "entry {}: {}", self.seq, self.reason)
    }
}

/// Verify a serialized audit log. The FIRST break wins, named by the sequence
/// number at which the walk could not continue and its reason; an intact chain
/// reports how many entries were verified and the head hash to anchor.
///
/// An empty log verifies trivially as zero entries — there is nothing to
/// check, and nothing checked. A log that must be non-empty is enforced by
/// comparing the head against an externally pinned hash, which is the
/// anchor's job (see the module docs).
pub fn verify_bytes(bytes: &[u8]) -> Result<Verified, Break> {
    let mut entries: Vec<AuditEntry> = Vec::new();
    let mut cursor = 0usize;
    while cursor < bytes.len() {
        let expected_seq = entries.len() as u64;
        if bytes.len() - cursor < FRAME_LEN_BYTES {
            return Err(Break {
                seq: expected_seq,
                reason: BreakReason::Malformed("truncated frame header".to_owned()),
            });
        }
        let mut len_bytes = [0u8; FRAME_LEN_BYTES];
        len_bytes.copy_from_slice(&bytes[cursor..cursor + FRAME_LEN_BYTES]);
        cursor += FRAME_LEN_BYTES;
        let len = u32::from_be_bytes(len_bytes) as usize;
        let end = match cursor.checked_add(len) {
            Some(end) => end,
            None => {
                return Err(Break {
                    seq: expected_seq,
                    reason: BreakReason::Malformed("frame length overflow".to_owned()),
                })
            }
        };
        let frame = match bytes.get(cursor..end) {
            Some(frame) => frame,
            None => {
                return Err(Break {
                    seq: expected_seq,
                    reason: BreakReason::Malformed("truncated frame".to_owned()),
                })
            }
        };
        match uvo_format::from_canonical::<AuditEntry>(frame) {
            Ok(entry) => entries.push(entry),
            Err(error) => {
                return Err(Break {
                    seq: expected_seq,
                    reason: BreakReason::Malformed(error.to_string()),
                })
            }
        }
        cursor = end;
    }

    let mut head = Hash32::ZERO;
    for (position, entry) in entries.iter().enumerate() {
        let expected_seq = position as u64;
        let recomputed = entry.digest();
        if recomputed != entry.hash {
            return Err(Break {
                seq: expected_seq,
                reason: BreakReason::HashMismatch {
                    stored: entry.hash,
                    recomputed,
                },
            });
        }
        if entry.seq != expected_seq {
            let reason = if entry.seq > expected_seq {
                BreakReason::MissingEntry {
                    expected: expected_seq,
                    found: entry.seq,
                }
            } else {
                BreakReason::Reorder {
                    expected: expected_seq,
                    found: entry.seq,
                }
            };
            return Err(Break {
                seq: expected_seq,
                reason,
            });
        }
        if entry.prev != head {
            return Err(Break {
                seq: expected_seq,
                reason: BreakReason::BrokenPrevLink {
                    expected: head,
                    found: entry.prev,
                },
            });
        }
        head = entry.hash;
    }
    Ok(Verified {
        entries: entries.len() as u64,
        head,
    })
}

/// An append-only audit log, optionally backed by a file.
///
/// The in-memory chain and the file are written together: [`AuditLog::append`]
/// writes the frame to the file (and flushes it) first and only then records
/// it in memory, so a failed write never leaves the in-memory log claiming an
/// entry the file does not have.
#[derive(Debug)]
pub struct AuditLog {
    file: Option<File>,
    path: Option<PathBuf>,
    bytes: Vec<u8>,
    head: Hash32,
    count: u64,
}

impl AuditLog {
    /// An empty, in-memory log with no file. [`AuditLog::append`] still chains
    /// and returns each entry's hash, and [`AuditLog::bytes`] hands out the
    /// serialized log.
    pub fn new() -> AuditLog {
        AuditLog {
            file: None,
            path: None,
            bytes: Vec::new(),
            head: Hash32::ZERO,
            count: 0,
        }
    }

    /// Create a log backed by a new file at `path`.
    ///
    /// The file is created only if it does not exist (`create_new`); an
    /// existing file is refused as [`AuditError::Exists`] rather than
    /// truncated, because an audit log is never overwritten. The parent
    /// directory must already exist.
    pub fn create(path: impl AsRef<Path>) -> Result<AuditLog, AuditError> {
        let path = path.as_ref().to_path_buf();
        let file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(AuditError::Exists { path })
            }
            Err(_) => {
                return Err(AuditError::Io {
                    op: "create the audit log",
                })
            }
        };
        Ok(AuditLog {
            file: Some(file),
            path: Some(path),
            bytes: Vec::new(),
            head: Hash32::ZERO,
            count: 0,
        })
    }

    /// Append one entry: the hash of `payload` under `kind`, labelled `label`,
    /// chained to the current head. Returns the new entry's hash.
    ///
    /// This is the only write this type offers: there is no method that edits,
    /// removes, reorders or truncates an entry, so the chain can only grow.
    /// `payload` must be the canonical bytes of the thing being recorded (a
    /// transaction, say); they are hashed as supplied.
    pub fn append(
        &mut self,
        kind: AuditKind,
        payload: &[u8],
        label: &str,
    ) -> Result<Hash32, AuditError> {
        let entry = AuditEntry::new(
            self.count,
            self.head,
            kind,
            uvo_crypto::sha256(payload),
            label.to_owned(),
        );
        let frame = frame_bytes(&entry);
        if let Some(file) = self.file.as_mut() {
            file.write_all(&frame).map_err(|_| AuditError::Io {
                op: "append the audit entry",
            })?;
            file.sync_data().map_err(|_| AuditError::Io {
                op: "flush the audit entry",
            })?;
        }
        self.bytes.extend_from_slice(&frame);
        self.head = entry.hash;
        self.count += 1;
        Ok(self.head)
    }

    /// How many entries the log holds.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// The hash of the last entry — the chain's head, the value to pin
    /// outside the log. [`Hash32::ZERO`] while the log is empty.
    pub fn head(&self) -> Hash32 {
        self.head
    }

    /// The serialized log, exactly the bytes a file-backed log has on disk.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The path of the backing file, if this log has one.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Verify this log's chain by running [`verify_bytes`] over its own
    /// serialized form, so the in-memory and on-disk representations are
    /// checked by exactly one implementation.
    pub fn verify(&self) -> Result<Verified, Break> {
        verify_bytes(&self.bytes)
    }
}

impl Default for AuditLog {
    fn default() -> AuditLog {
        AuditLog::new()
    }
}
