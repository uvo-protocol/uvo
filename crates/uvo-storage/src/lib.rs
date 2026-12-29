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
//!
//! The crate also carries [`audit_log`]: an append-only, hash-chained record
//! of the transactions a tool applied, written as its own file and verified on
//! its own, so operational behaviour is reviewable without opening a store.
//!
//! Two properties keep a written snapshot trustworthy:
//!
//! * **Crash atomicity.** The state pair is replaced as one unit. `state.cbor`
//!   is written to a temporary file in the same directory, flushed with
//!   `sync_all`, and the temporary file is renamed over the target — a single
//!   atomic `rename`. The commitment is *derived from the state bytes* rather
//!   than authored independently: it is produced in memory from the bytes that
//!   survive the rename, and the `state.commit` file on disk is a mirror that
//!   [`Store::open_checked`] verifies. A reader can therefore never observe the
//!   state and its commitment disagreeing because a crash landed between two
//!   writes.
//!
//! * **A recorded line of saves.** Every [`Store::save_state`] appends one
//!   entry to `state.lineage`: the commitment that save replaced and the
//!   commitment it wrote. [`Store::open_checked`] refuses a store whose line
//!   is not a single chain, or whose state does not continue the line's last
//!   recorded tip, with [`StorageError::LineageBreak`] - so a directory whose
//!   artefacts were half-replaced from another copy is refused instead of
//!   opened clean. What the line cannot see: a directory whose files were ALL
//!   replaced is another line entirely, and two copies that diverge without
//!   exchanging files cannot observe each other.
//! * **A single writer.** [`Store::open`] takes an exclusive claim on the
//!   directory by creating `store.lock` with `create_new`; a second opener is
//!   refused with [`StorageError::SecondWriter`], naming the holder. The claim
//!   records the holder's pid and an OS-supplied process-start marker, is
//!   released when the [`Store`] drops, and can be reclaimed for a genuinely
//!   stale lock with [`Store::break_lock`] — which refuses to break a lock
//!   whose holder process is still alive.

#![forbid(unsafe_code)]

pub mod audit_log;

use std::collections::BTreeSet;
use std::fmt;
use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use uvo_state::{AnchorError, CompactPlan, CompactedState, Snapshot, SnapshotAnchor, State};
use uvo_transaction::{Transaction, TxBody};
use uvo_types::{Hash32, UvoError};

const STATE_FILE: &str = "state.cbor";
const COMMIT_FILE: &str = "state.commit";
const SNAPSHOT_FILE: &str = "snapshot.cbor";
const ANCHOR_FILE: &str = "snapshot.anchor";
const LOG_FILE: &str = "transactions.log";
const LOCK_FILE: &str = "store.lock";
const LINEAGE_FILE: &str = "state.lineage";

/// The process that holds a store's exclusive claim.
///
/// The pid alone is not enough to identify a process for the lifetime of a
/// lock: operating systems reuse pids, so a lock whose holder is gone can be
/// mistaken for a live one once its pid is handed to a new process. The
/// `start_marker` is an opaque, OS-supplied value for the process's start time
/// that lets a reader tell "the same process" from "a different process that
/// inherited the pid". It is empty when the platform cannot supply one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Holder {
    /// The operating-system process identifier.
    pub pid: u32,
    /// An opaque, OS-supplied marker for the process's start (empty when the
    /// platform cannot provide one).
    pub start_marker: String,
}

impl Holder {
    /// A placeholder for a holder that could not be identified.
    fn unknown() -> Holder {
        Holder {
            pid: 0,
            start_marker: String::new(),
        }
    }
}

impl fmt::Display for Holder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.start_marker.is_empty() {
            write!(f, "pid {}", self.pid)
        } else {
            write!(f, "pid {} (process start {})", self.pid, self.start_marker)
        }
    }
}

/// A failure of local persistence, distinct from the codec taxonomy so a
/// commitment or lock failure is not flattened into "malformed".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageError {
    /// The canonical encoding or the filesystem failed.
    Codec(UvoError),
    /// The stored commitment does not match the state it must commit to.
    CommitmentMismatch {
        /// The commitment recomputed from the state bytes.
        expected: Hash32,
        /// The commitment found in `state.commit`.
        found: Hash32,
    },
    /// Another process already holds the store's claim.
    SecondWriter {
        /// The holder recorded in `store.lock`.
        holder: Holder,
    },
    /// The lock's holder process is still alive, so the lock must not be broken.
    LiveHolder {
        /// The live holder recorded in `store.lock`.
        holder: Holder,
    },
    /// The lock's holder could not be proven dead, so the lock must not be
    /// broken.
    LockUnverifiable {
        /// The holder that could not be verified.
        holder: Holder,
    },
    /// A stored snapshot does not verify against its anchor.
    Snapshot(AnchorError),
    /// The store's recorded line of saves is not a single chain: an entry
    /// does not continue the tip before it, or the stored state does not
    /// continue the line's last recorded tip.
    LineageBreak {
        /// The tip where the check stood.
        recorded: Option<Hash32>,
        /// What was found there instead: a forked entry's parent, a state's
        /// commitment, or nothing at all.
        found: Option<Hash32>,
    },
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StorageError::Codec(error) => write!(f, "{error}"),
            StorageError::CommitmentMismatch { expected, found } => write!(
                f,
                "commitment mismatch: the state commits to {expected} but state.commit says {found}"
            ),
            StorageError::SecondWriter { holder } => {
                write!(f, "the store is already open by another writer ({holder})")
            }
            StorageError::LiveHolder { holder } => {
                write!(f, "the store lock is held by a live process ({holder})")
            }
            StorageError::LockUnverifiable { holder } => write!(
                f,
                "the store lock holder could not be verified as dead ({holder})"
            ),
            StorageError::Snapshot(error) => write!(f, "{error}"),
            StorageError::LineageBreak { recorded, found } => {
                let name = |hash: &Option<Hash32>| match hash {
                    Some(hash) => hash.to_hex(),
                    None => "-".to_owned(),
                };
                write!(
                    f,
                    "lineage break: {} does not continue the recorded tip {}",
                    name(found),
                    name(recorded)
                )
            }
        }
    }
}

impl std::error::Error for StorageError {}

impl From<UvoError> for StorageError {
    fn from(error: UvoError) -> StorageError {
        StorageError::Codec(error)
    }
}

impl From<AnchorError> for StorageError {
    fn from(error: AnchorError) -> StorageError {
        StorageError::Snapshot(error)
    }
}

/// What a liveness probe could establish about a pid.
enum ProcessState {
    /// A process with the pid exists, carrying this start marker.
    Alive(String),
    /// No process with the pid exists.
    Gone,
    /// The probe could not decide (no `/proc`, no probe tool, or unreadable
    /// output). Treated as "not proven dead", never as "dead".
    Unknown,
}

/// What the platform probe produced for `pid`: the platform's liveness
/// source as text, or the I/O error that reading it returned.
type ProbeInput = std::io::Result<String>;

/// Read the platform's liveness source for `pid` (Linux: `/proc/<pid>/stat`).
///
/// This is the platform shell and nothing else: it reads, it does not decide.
/// Every decision lives in [`classify_probe`] and [`interpret_probe_text`],
/// which are compiled and tested on every platform; a mutant in this shell
/// cannot change what the store decides on the platform it does not serve,
/// so `probe_input` is excluded from the mutation scope (see
/// `.cargo/mutants.toml`).
#[cfg(target_os = "linux")]
fn probe_input(pid: u32) -> ProbeInput {
    fs::read_to_string(format!("/proc/{pid}/stat"))
}

/// Read the platform's liveness source for `pid` (Windows: `Get-Process`).
///
/// `Get-Process` throws when the pid does not exist, so the catch emits a
/// single `G`; a live process emits `A <start ticks>`; and a probe tool that
/// cannot run at all becomes an error, which is never read as "gone".
#[cfg(windows)]
fn probe_input(pid: u32) -> ProbeInput {
    let script = format!(
        "try {{ $p = Get-Process -Id {pid} -ErrorAction Stop; Write-Output ('A ' + $p.StartTime.Ticks) }} catch {{ Write-Output 'G' }}"
    );
    match std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
    {
        Ok(output) => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
        Err(error) => Err(error),
    }
}

/// Read the platform's liveness source for `pid` (no probe elsewhere).
#[cfg(not(any(target_os = "linux", windows)))]
fn probe_input(_pid: u32) -> ProbeInput {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "no liveness probe on this platform",
    ))
}

/// Probe whether the process `pid` is alive, and how it started.
///
/// Only Linux and Windows have a probe: on any other platform the result is
/// [`ProcessState::Unknown`], which refuses to break a lock rather than risk a
/// second writer.
fn probe_process(pid: u32) -> ProcessState {
    classify_probe(probe_input(pid))
}

/// Decide what a probe result means.
///
/// A `NotFound` is the only failure that proves the process is gone; every
/// other error - including a probe that could not run - is "not proven dead"
/// and leaves a lock in place.
fn classify_probe(result: ProbeInput) -> ProcessState {
    match result {
        Ok(text) => interpret_probe_text(&text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => ProcessState::Gone,
        Err(_) => ProcessState::Unknown,
    }
}

/// Interpret the text a probe produced, whichever platform produced it.
///
/// The two answers cannot be confused: the Windows probe answers exactly `G`
/// or `A <start ticks>`, while a `/proc/<pid>/stat` line starts with the pid
/// and its `comm` field in parentheses.
///
/// For `/proc/<pid>/stat`, field 3 onward follow the final `)`, and
/// `starttime` is field 22 overall - index 19 after the `comm` field.
fn interpret_probe_text(text: &str) -> ProcessState {
    let line = text.trim();
    if let Some(marker) = line.strip_prefix("A ") {
        let marker = marker.trim();
        if marker.is_empty() {
            ProcessState::Unknown
        } else {
            ProcessState::Alive(marker.to_string())
        }
    } else if line == "G" {
        ProcessState::Gone
    } else {
        match line.rfind(')') {
            Some(index) => match line[index + 1..].split_whitespace().nth(19) {
                Some(marker) => ProcessState::Alive(marker.to_string()),
                None => ProcessState::Unknown,
            },
            None => ProcessState::Unknown,
        }
    }
}
/// The start marker of the current process, resolved once per process.
fn self_marker() -> &'static Option<String> {
    static CACHE: OnceLock<Option<String>> = OnceLock::new();
    CACHE.get_or_init(|| match probe_process(std::process::id()) {
        ProcessState::Alive(marker) => Some(marker),
        ProcessState::Gone | ProcessState::Unknown => None,
    })
}

/// The holder identity of the current process.
fn current_holder() -> Holder {
    Holder {
        pid: std::process::id(),
        start_marker: self_marker().clone().unwrap_or_default(),
    }
}

/// Parse the holder recorded in a lock file. `None` means "no usable lock
/// content" — a missing file or an unparseable one.
fn read_holder(path: &Path) -> Option<Holder> {
    let text = fs::read_to_string(path).ok()?;
    let mut pid = None;
    let mut start_marker = String::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("pid ") {
            pid = rest.trim().parse::<u32>().ok();
        } else if let Some(rest) = line.strip_prefix("start ") {
            start_marker = rest.trim().to_string();
        }
    }
    Some(Holder {
        pid: pid?,
        start_marker,
    })
}

/// Write `bytes` to `path` through a temporary file in the same directory, so
/// the target is only ever observed as its old or its new content.
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), UvoError> {
    let dir = path
        .parent()
        .ok_or(UvoError::Malformed("store file has no parent directory"))?;
    let name = path
        .file_name()
        .ok_or(UvoError::Malformed("store file has no name"))?;
    let tmp = dir.join(format!("{}.tmp", name.to_string_lossy()));
    {
        let mut file =
            File::create(&tmp).map_err(|_| UvoError::Malformed("cannot create the temp file"))?;
        file.write_all(bytes)
            .map_err(|_| UvoError::Malformed("cannot write the temp file"))?;
        file.sync_all()
            .map_err(|_| UvoError::Malformed("cannot flush the temp file"))?;
    }
    fs::rename(&tmp, path).map_err(|_| UvoError::Malformed("cannot replace the store file"))?;
    sync_dir(dir);
    Ok(())
}

/// Flush a directory entry so a rename survives a power loss. Best-effort:
/// only Unix lets a directory be opened for this, and a failure here cannot
/// corrupt the file that was already renamed.
#[cfg(unix)]
fn sync_dir(dir: &Path) {
    if let Ok(handle) = File::open(dir) {
        let _ = handle.sync_all();
    }
}

/// Flush a directory entry so a rename survives a power loss (no-op off Unix).
#[cfg(not(unix))]
fn sync_dir(_dir: &Path) {}

/// A directory-backed store that holds an exclusive claim on it.
#[derive(Debug)]
pub struct Store {
    root: PathBuf,
    claim: LockClaim,
}

impl Store {
    /// Open (creating if needed) a store at `root`, taking the exclusive claim.
    ///
    /// A second opener is refused with [`StorageError::SecondWriter`], naming
    /// the process that holds the claim. The claim is released when the returned
    /// [`Store`] drops.
    pub fn open(root: impl AsRef<Path>) -> Result<Store, StorageError> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)
            .map_err(|_| StorageError::Codec(UvoError::Malformed("cannot create the store dir")))?;
        let claim = LockClaim::acquire(&root)?;
        Ok(Store { root, claim })
    }

    /// Open a store and verify its stored commitment against the state.
    ///
    /// The commitment is recomputed from the state bytes; when a `state.commit`
    /// file exists it must equal that value, or the open is refused with
    /// [`StorageError::CommitmentMismatch`]. The store's recorded line of
    /// saves is checked too: every entry must continue the tip before it, and
    /// the stored state must continue the line's last recorded tip, or the
    /// open is refused with [`StorageError::LineageBreak`] (a store from
    /// before the line existed carries none, and the check starts with its
    /// next save). This is the strict open a reader that trusts an externally
    /// pinned commitment should use; [`Store::open`] skips the checks.
    pub fn open_checked(root: impl AsRef<Path>) -> Result<Store, StorageError> {
        let store = Store::open(root)?;
        if let Some(state) = store.load_state()? {
            let expected = state.commitment();
            if let Some(found) = store.stored_commitment()? {
                if found != expected {
                    return Err(StorageError::CommitmentMismatch { expected, found });
                }
            }
            let mut tip: Option<Hash32> = None;
            for (parent, entry_tip) in store.read_lineage()? {
                if let Some(previous) = tip {
                    if parent != Some(previous) {
                        return Err(StorageError::LineageBreak {
                            recorded: Some(previous),
                            found: parent,
                        });
                    }
                }
                tip = Some(entry_tip);
            }
            if let Some(previous) = tip {
                if previous != expected {
                    return Err(StorageError::LineageBreak {
                        recorded: Some(previous),
                        found: Some(expected),
                    });
                }
            }
        }
        Ok(store)
    }

    /// Break a stale lock on the store at `root`.
    ///
    /// A lock is stale when its holder process no longer exists, or when its pid
    /// has been reused by a different process (detected by the start marker). If
    /// the holder is still alive — or cannot be proven dead, which includes a
    /// platform with no probe — the lock is left in place and an error names the
    /// holder. This is an explicit, deliberate action: nothing calls it
    /// automatically.
    pub fn break_lock(root: impl AsRef<Path>) -> Result<(), StorageError> {
        let path = root.as_ref().join(LOCK_FILE);
        let holder = match read_holder(&path) {
            Some(holder) => holder,
            None => {
                // No lock is fine; an unparseable lock is not "dead".
                if path.exists() {
                    return Err(StorageError::LockUnverifiable {
                        holder: Holder::unknown(),
                    });
                }
                return Ok(());
            }
        };
        let remove = |path: &Path| -> Result<(), StorageError> {
            fs::remove_file(path)
                .map_err(|_| StorageError::Codec(UvoError::Malformed("cannot remove the lock")))
        };
        match probe_process(holder.pid) {
            ProcessState::Gone => remove(&path),
            ProcessState::Alive(observed)
                if !holder.start_marker.is_empty() && observed != holder.start_marker =>
            {
                // The pid was reused, so the recorded holder is gone.
                remove(&path)
            }
            ProcessState::Alive(_) => Err(StorageError::LiveHolder { holder }),
            ProcessState::Unknown => Err(StorageError::LockUnverifiable { holder }),
        }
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
    ///
    /// The state is written atomically (temp file, `sync_all`, rename), and the
    /// commitment is then written the same way. The commitment is a *derived*
    /// mirror: readers recompute it from the state bytes ([`Store::load_commitment`]),
    /// so a crash between the two writes can never make a reader see them
    /// disagree. [`Store::open_checked`] verifies the mirror when it is present.
    ///
    /// One entry is then appended to `state.lineage`: the commitment this save
    /// replaced (none when the store was empty) and the commitment it wrote.
    /// The entry records what actually stood on disk, so a save over a state
    /// another copy left behind shows up as a break in the line rather than
    /// being papered over. This refuses to overwrite a state that cannot be
    /// read: the replaced tip has to be known before it is destroyed.
    pub fn save_state(&self, state: &State) -> Result<(), UvoError> {
        let parent = self.load_commitment()?;
        atomic_write(&self.state_path(), &state.to_bytes())?;
        atomic_write(&self.commit_path(), state.commitment().to_hex().as_bytes())?;
        self.append_lineage(parent, state.commitment())?;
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

    /// The commitment of the stored state, derived from the state bytes.
    ///
    /// The value is recomputed, not read from `state.commit`, so it always
    /// corresponds to the (atomically written) state that is on disk.
    pub fn load_commitment(&self) -> Result<Option<Hash32>, UvoError> {
        Ok(self.load_state()?.map(|state| state.commitment()))
    }

    /// The commitment recorded in the `state.commit` mirror, if it exists.
    fn stored_commitment(&self) -> Result<Option<Hash32>, UvoError> {
        match fs::read_to_string(self.commit_path()) {
            Ok(text) => Ok(Some(Hash32::from_hex(text.trim())?)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(UvoError::Malformed("cannot read the commitment")),
        }
    }

    /// The line of saves this store has recorded, in append order: one
    /// `(parent, tip)` pair per [`Store::save_state`]. A missing file is an
    /// empty line (a store from before the line existed); a malformed entry is
    /// an error, never skipped.
    fn read_lineage(&self) -> Result<Vec<(Option<Hash32>, Hash32)>, UvoError> {
        let text = match fs::read_to_string(self.root.join(LINEAGE_FILE)) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(UvoError::Malformed("cannot read the lineage")),
        };
        let mut line = Vec::new();
        for entry in text.lines() {
            let mut fields = entry.split_whitespace();
            let parent = match fields.next() {
                Some("-") => None,
                Some(token) => Some(Hash32::from_hex(token)?),
                None => return Err(UvoError::Malformed("lineage entry without a parent")),
            };
            let tip = fields
                .next()
                .ok_or(UvoError::Malformed("lineage entry without a tip"))?;
            if fields.next().is_some() {
                return Err(UvoError::Malformed("lineage entry with extra fields"));
            }
            line.push((parent, Hash32::from_hex(tip)?));
        }
        Ok(line)
    }

    /// Append one entry to the line: the commitment this save replaced (none
    /// when the store was empty) and the commitment it wrote.
    fn append_lineage(&self, parent: Option<Hash32>, tip: Hash32) -> Result<(), UvoError> {
        let parent = match parent {
            Some(hash) => hash.to_hex(),
            None => "-".to_owned(),
        };
        let entry = format!("{parent} {}\n", tip.to_hex());
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.root.join(LINEAGE_FILE))
            .map_err(|_| UvoError::Malformed("cannot open the lineage"))?;
        file.write_all(entry.as_bytes())
            .map_err(|_| UvoError::Malformed("cannot append to the lineage"))?;
        Ok(())
    }

    fn snapshot_path(&self) -> PathBuf {
        self.root.join(SNAPSHOT_FILE)
    }

    fn anchor_path(&self) -> PathBuf {
        self.root.join(ANCHOR_FILE)
    }

    /// Write a compacted snapshot and its anchor, each atomically.
    ///
    /// The pair is verified *before* it is written ([`Snapshot::verify`]): a
    /// compacted form that does not commit to its anchor is refused rather than
    /// stored, so a reader of this store never has to defend against a writer
    /// that lied.
    pub fn save_snapshot(&self, snapshot: &Snapshot) -> Result<(), StorageError> {
        snapshot.verify()?;
        atomic_write(&self.snapshot_path(), &snapshot.compacted.to_bytes())?;
        atomic_write(
            &self.anchor_path(),
            &uvo_format::to_canonical(&snapshot.anchor),
        )?;
        Ok(())
    }

    /// Read the stored snapshot, verifying it against its anchor.
    ///
    /// `Ok(None)` when no snapshot has been written. A compacted form without
    /// its anchor is an incomplete pair and is refused; a pair whose compacted
    /// form does not commit to the anchor is refused with
    /// [`StorageError::Snapshot`], naming the commitment that disagreed.
    pub fn load_snapshot(&self) -> Result<Option<Snapshot>, StorageError> {
        let compacted_bytes = match fs::read(self.snapshot_path()) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => {
                return Err(StorageError::Codec(UvoError::Malformed(
                    "cannot read the snapshot",
                )))
            }
        };
        let compacted = CompactedState::from_bytes(&compacted_bytes)?;
        let anchor_bytes = match fs::read(self.anchor_path()) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(StorageError::Codec(UvoError::MissingField(
                    "snapshot.anchor",
                )))
            }
            Err(_) => {
                return Err(StorageError::Codec(UvoError::Malformed(
                    "cannot read the snapshot anchor",
                )))
            }
        };
        let anchor: SnapshotAnchor = uvo_format::from_canonical(&anchor_bytes)?;
        anchor.verify_compacted(&compacted)?;
        Ok(Some(Snapshot { anchor, compacted }))
    }

    /// The compaction plan for the stored state, built from the store's own log
    /// (see [`plan_from_log`]).
    pub fn compact_plan(&self, state: &State) -> Result<CompactPlan, UvoError> {
        Ok(plan_from_log(state, &self.read_log()?))
    }

    /// Append a transaction to the log. Each entry is length-prefixed so the
    /// log can be parsed without a schema.
    pub fn append_tx(&self, tx: &Transaction) -> Result<(), UvoError> {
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

/// The exclusive claim on a store directory, released when dropped.
#[derive(Debug)]
struct LockClaim {
    path: PathBuf,
    holder: Holder,
}

impl LockClaim {
    /// Take the claim, or refuse because another process holds it.
    fn acquire(root: &Path) -> Result<LockClaim, StorageError> {
        let path = root.join(LOCK_FILE);
        let holder = current_holder();
        let open = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path);
        match open {
            Ok(mut file) => {
                let body = format!("pid {}\nstart {}\n", holder.pid, holder.start_marker);
                file.write_all(body.as_bytes()).map_err(|_| {
                    StorageError::Codec(UvoError::Malformed("cannot write the lock"))
                })?;
                file.sync_all().map_err(|_| {
                    StorageError::Codec(UvoError::Malformed("cannot flush the lock"))
                })?;
                Ok(LockClaim { path, holder })
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                let existing = read_holder(&path).unwrap_or_else(Holder::unknown);
                Err(StorageError::SecondWriter { holder: existing })
            }
            Err(_) => Err(StorageError::Codec(UvoError::Malformed(
                "cannot create the store lock",
            ))),
        }
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        // Remove the lock only while it is still ours: another process may have
        // broken a stale lock and claimed the store in the meantime, and its
        // lock must not be deleted by this one.
        if read_holder(&self.claim.path).as_ref() == Some(&self.claim.holder) {
            let _ = fs::remove_file(&self.claim.path);
        }
    }
}

/// Build the compaction plan for `state` from a transaction log.
///
/// The plan lists exactly the applied ids whose transaction is **spend-like**:
/// a `Transfer`, `Burn`, `Consume`, `Redeem` or `Exchange` that spends at least
/// one object and was accepted (its id is in `state.applied`). Those replays are
/// refused by the tombstone mechanism on a compacted state (`DoubleSpend` on the
/// first input), so carrying their ids in `applied` is redundant; every other
/// id — creation-like instructions, and ids whose transaction is not in the log
/// at all — is kept, because dropping one would let a replay be *accepted* (a
/// replayed `Issue` recreates the very object it created, `Spent` included).
///
/// This function is deliberately **fail-closed**: anything it cannot prove
/// spend-like from the log it does not drop. The log is only a witness for ids
/// in `state.applied`; a transaction in the log that was never applied (a
/// refused attempt) contributes nothing.
pub fn plan_from_log(state: &State, log: &[Transaction]) -> CompactPlan {
    let mut droppable = BTreeSet::new();
    for tx in log {
        let id = tx.id();
        if state.applied.contains(&id) && spends_objects(&tx.body) {
            droppable.insert(id);
        }
    }
    CompactPlan::drop_applied(droppable)
}

/// True when the instruction necessarily spends at least one object on its
/// success path, so every replay is refused by that object's tombstone.
fn spends_objects(body: &TxBody) -> bool {
    match body {
        TxBody::Transfer { inputs, .. } => !inputs.is_empty(),
        TxBody::Burn { objects } | TxBody::Consume { objects } | TxBody::Redeem { objects } => {
            !objects.is_empty()
        }
        TxBody::Exchange { leg_a, leg_b } => !leg_a.inputs.is_empty() && !leg_b.inputs.is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uvo_transaction::TxBody;
    use uvo_types::{AssetClassId, ChainId, DomainId, EntityId, LockId, ObjectId, Quantity, TxId};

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
        assert_eq!(
            store.load_commitment().unwrap().unwrap(),
            state.commitment()
        );

        store.append_tx(&sample_tx()).unwrap();
        store.append_tx(&sample_tx()).unwrap();
        assert_eq!(store.read_log().unwrap().len(), 2);
    }

    /// Kills the `spends_objects` arm mutants: each spend-like body with a
    /// non-empty input is droppable, its empty spelling is not, and every
    /// creation-like body is not.
    #[test]
    fn only_spend_like_bodies_with_inputs_are_spend_like() {
        let object = ObjectId::from_bytes([1u8; 32]);
        let with_input = vec![object];
        assert!(spends_objects(&TxBody::Transfer {
            inputs: with_input.clone(),
            outputs: vec![],
            memo: None,
        }));
        assert!(spends_objects(&TxBody::Burn {
            objects: with_input.clone(),
        }));
        assert!(spends_objects(&TxBody::Consume {
            objects: with_input.clone(),
        }));
        assert!(spends_objects(&TxBody::Redeem {
            objects: with_input.clone(),
        }));
        let non_empty_leg = uvo_transaction::Leg {
            inputs: with_input.clone(),
            outputs: vec![],
        };
        assert!(spends_objects(&TxBody::Exchange {
            leg_a: non_empty_leg.clone(),
            leg_b: non_empty_leg,
        }));
        // Empty spellings never applied, so they are never droppable.
        assert!(!spends_objects(&TxBody::Transfer {
            inputs: vec![],
            outputs: vec![],
            memo: None,
        }));
        assert!(!spends_objects(&TxBody::Burn { objects: vec![] }));
        assert!(!spends_objects(&TxBody::Consume { objects: vec![] }));
        assert!(!spends_objects(&TxBody::Redeem { objects: vec![] }));
        assert!(!spends_objects(&TxBody::Exchange {
            leg_a: uvo_transaction::Leg {
                inputs: vec![],
                outputs: vec![],
            },
            leg_b: uvo_transaction::Leg {
                inputs: with_input,
                outputs: vec![],
            },
        }));
        // Creation-like bodies are kept.
        assert!(!spends_objects(&TxBody::Unlock {
            lock: LockId::from_bytes([1u8; 32]),
        }));
        assert!(!spends_objects(&TxBody::Issue {
            asset: AssetClassId::from_bytes([1u8; 32]),
            to: EntityId::from_bytes([2u8; 32]),
            amount: Quantity::new(1),
        }));
    }

    /// Kills the `plan_from_log` filter mutants: only ids that are both in the
    /// applied set AND spend-like are dropped; a log entry that was never
    /// applied and an applied issue are both kept.
    #[test]
    fn the_plan_drops_only_applied_spend_like_ids() {
        let dir = tempfile::tempdir().unwrap();
        let _store = Store::open(dir.path()).unwrap();
        let object = ObjectId::from_bytes([1u8; 32]);
        let spend = Transaction {
            nonce: 1,
            body: TxBody::Transfer {
                inputs: vec![object],
                outputs: vec![uvo_transaction::Output {
                    to: EntityId::from_bytes([2u8; 32]),
                    amount: Quantity::new(1),
                }],
                memo: None,
            },
            ..sample_tx()
        };
        let issue = Transaction {
            nonce: 2,
            body: TxBody::Issue {
                asset: AssetClassId::from_bytes([3u8; 32]),
                to: EntityId::from_bytes([2u8; 32]),
                amount: Quantity::new(1),
            },
            ..sample_tx()
        };
        let refused_attempt = Transaction {
            nonce: 3,
            body: TxBody::Transfer {
                inputs: vec![object],
                outputs: vec![],
                memo: None,
            },
            ..sample_tx()
        };
        let unknown = TxId::from_bytes([9u8; 32]);

        let mut state = State::new(DomainId::from_bytes([9u8; 32]));
        state.applied.insert(spend.id());
        state.applied.insert(issue.id());
        state.applied.insert(unknown);
        // The log holds the accepted transfer, the accepted issue and a
        // transfer that was never applied (a refused attempt).
        let plan = plan_from_log(
            &state,
            &[spend.clone(), issue.clone(), refused_attempt.clone()],
        );
        assert!(plan.is_droppable(&spend.id()));
        assert!(!plan.is_droppable(&issue.id()));
        assert!(!plan.is_droppable(&unknown));
        assert!(!plan.is_droppable(&refused_attempt.id()));
        assert_eq!(plan.droppable().len(), 1);
        // Determinism: the same inputs produce the same set.
        assert_eq!(
            plan,
            plan_from_log(&state, &[refused_attempt, issue, spend])
        );
    }
}

/// Tests added for the mutation gate: each one pins behaviour that this
/// crate's durability work introduced and that the integration tests reached
/// but never READ (a rendered error, a probe classification, a getter). Every
/// one of them was written because a mutant in that line survived.
#[cfg(test)]
mod probe_and_lock_tests {
    use super::*;

    fn describe(state: ProcessState) -> String {
        match state {
            ProcessState::Alive(marker) => format!("Alive({marker})"),
            ProcessState::Gone => "Gone".to_owned(),
            ProcessState::Unknown => "Unknown".to_owned(),
        }
    }

    /// The marker of an `Alive` verdict, panicking on anything else.
    fn marker_of(text: &str) -> String {
        let state = interpret_probe_text(text);
        match state {
            ProcessState::Alive(marker) => marker,
            other => panic!("expected Alive, got {}", describe(other)),
        }
    }

    #[test]
    fn a_holder_renders_with_and_without_a_start_marker() {
        let bare = Holder {
            pid: 4242,
            start_marker: String::new(),
        };
        assert_eq!(bare.to_string(), "pid 4242");
        let marked = Holder {
            pid: 4242,
            start_marker: "133700000000000000".to_owned(),
        };
        assert_eq!(
            marked.to_string(),
            "pid 4242 (process start 133700000000000000)"
        );
    }

    #[test]
    fn a_storage_error_renders_a_message_naming_its_cause() {
        let holder = Holder {
            pid: 7,
            start_marker: "99".to_owned(),
        };
        let second = StorageError::SecondWriter {
            holder: holder.clone(),
        };
        assert_eq!(
            second.to_string(),
            format!("the store is already open by another writer ({holder})")
        );
        let live = StorageError::LiveHolder {
            holder: holder.clone(),
        };
        assert_eq!(
            live.to_string(),
            format!("the store lock is held by a live process ({holder})")
        );
        let unverifiable = StorageError::LockUnverifiable {
            holder: holder.clone(),
        };
        assert_eq!(
            unverifiable.to_string(),
            format!("the store lock holder could not be verified as dead ({holder})")
        );

        let expected = Hash32::from_bytes([1u8; 32]);
        let found = Hash32::from_bytes([2u8; 32]);
        let mismatch = StorageError::CommitmentMismatch { expected, found };
        assert_eq!(
            mismatch.to_string(),
            format!("commitment mismatch: the state commits to {expected} but state.commit says {found}")
        );

        let malformed = UvoError::Malformed("boom");
        assert_eq!(
            StorageError::Codec(malformed.clone()).to_string(),
            malformed.to_string()
        );

        let recorded = Hash32::from_bytes([3u8; 32]);
        let found = Hash32::from_bytes([4u8; 32]);
        let breakage = StorageError::LineageBreak {
            recorded: Some(recorded),
            found: Some(found),
        };
        assert_eq!(
            breakage.to_string(),
            format!("lineage break: {found} does not continue the recorded tip {recorded}")
        );
        let unknown_parent = StorageError::LineageBreak {
            recorded: Some(recorded),
            found: None,
        };
        assert_eq!(
            unknown_parent.to_string(),
            format!("lineage break: - does not continue the recorded tip {recorded}")
        );
    }

    #[test]
    fn only_a_not_found_probe_proves_that_a_process_is_gone() {
        // The guard is what decides; every other failure is "not proven dead".
        assert_eq!(
            describe(classify_probe(Err(std::io::Error::from(
                std::io::ErrorKind::NotFound
            )))),
            "Gone"
        );
        assert_eq!(
            describe(classify_probe(Err(std::io::Error::from(
                std::io::ErrorKind::PermissionDenied
            )))),
            "Unknown"
        );
        assert_eq!(describe(classify_probe(Ok("G".to_owned()))), "Gone");
        assert_eq!(
            describe(classify_probe(Ok("A 1337".to_owned()))),
            "Alive(1337)"
        );
    }

    #[test]
    fn the_windows_probe_text_is_interpreted_field_by_field() {
        assert_eq!(describe(interpret_probe_text("G")), "Gone");
        assert_eq!(describe(interpret_probe_text(" G \n")), "Gone");
        assert_eq!(marker_of("A 1337"), "1337");
        assert_eq!(marker_of(" A 1337\r\n"), "1337");
        // An answer with no marker, or with no recognisable shape, decides nothing.
        assert_eq!(describe(interpret_probe_text("A ")), "Unknown");
        assert_eq!(describe(interpret_probe_text("A")), "Unknown");
        assert_eq!(describe(interpret_probe_text("")), "Unknown");
        assert_eq!(describe(interpret_probe_text("something else")), "Unknown");
    }

    #[test]
    fn the_proc_stat_text_is_read_after_the_last_parenthesis() {
        // Field 3 onward follow the final ')'; `starttime` is index 19.
        let stat = "1234 (solve) R 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 424242";
        assert_eq!(marker_of(stat), "424242");
        // A `comm` field that itself contains a parenthesis: the LAST ')' wins.
        let nested = "1234 (so)lve) R 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 9999";
        assert_eq!(marker_of(nested), "9999");
        // Too few fields, or no parenthesis at all: nothing is decided.
        assert_eq!(
            describe(interpret_probe_text("1234 (solve) R 1 2")),
            "Unknown"
        );
        assert_eq!(describe(interpret_probe_text("not a stat line")), "Unknown");
    }

    #[test]
    fn the_current_process_probes_as_alive() {
        // The platform shell is exercised for real on the platform that runs
        // this test; the decision logic above is what the mutants live in.
        #[cfg(any(target_os = "linux", windows))]
        {
            let state = probe_process(std::process::id());
            match state {
                ProcessState::Alive(marker) => {
                    assert!(!marker.is_empty(), "a live process carries a marker")
                }
                other => panic!(
                    "the current process must probe as Alive, got {}",
                    describe(other)
                ),
            }
        }
    }

    #[test]
    fn the_self_marker_is_resolved_once_and_is_present() {
        let first = self_marker();
        let second = self_marker();
        assert!(
            std::ptr::eq(first, second),
            "the marker is cached, not recomputed"
        );
        #[cfg(any(target_os = "linux", windows))]
        {
            let marker = first
                .as_ref()
                .expect("a platform with a probe yields a marker");
            assert!(!marker.is_empty(), "the marker is never the empty string");
        }
    }

    #[test]
    fn a_store_without_a_commit_file_reports_none_and_an_unreadable_one_errors() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        assert!(store.stored_commitment().unwrap().is_none());
        drop(store);

        // A commit path that cannot be read is an error, never "no commitment".
        let commit = dir.path().join(COMMIT_FILE);
        std::fs::create_dir(&commit).unwrap();
        let store = Store::open(dir.path()).unwrap();
        assert!(
            store.stored_commitment().is_err(),
            "a commit path that cannot be read must be reported, not read as None"
        );
    }

    #[test]
    fn a_second_claim_on_a_store_is_refused_as_a_second_writer() {
        let dir = tempfile::tempdir().unwrap();
        let first = Store::open(dir.path()).unwrap();
        match Store::open(dir.path()) {
            Err(StorageError::SecondWriter { holder }) => {
                assert_eq!(holder.pid, std::process::id());
            }
            other => panic!("expected SecondWriter, got {other:?}"),
        }
        drop(first);
        // Once the claim is released the store opens again.
        Store::open(dir.path()).unwrap();
    }
}

/// The lock claim's own failure classification: an error that is not
/// `AlreadyExists` is a store the process cannot use, not a second writer.
#[cfg(test)]
mod lock_claim_tests {
    use super::*;

    #[test]
    fn a_claim_that_fails_for_another_reason_is_not_a_second_writer() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("not-a-directory");
        std::fs::write(&file, b"x").unwrap();
        match LockClaim::acquire(&file) {
            Err(StorageError::SecondWriter { .. }) => {
                panic!("a lock path that cannot be created is not a second writer")
            }
            Err(_) => {}
            Ok(_) => panic!("a lock cannot be claimed inside a file"),
        }
    }
}
