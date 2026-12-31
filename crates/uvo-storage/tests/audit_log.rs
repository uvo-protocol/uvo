//! Properties of the append-only audit log: the chain links from the zero
//! root, its bytes round-trip through a file, and every class of damage —
//! a flipped byte, a swapped or removed entry, a wrong `prev`, a backwards
//! sequence, a truncated frame — is reported as the FIRST break, named by the
//! sequence number where the walk stopped and the reason.

use std::path::{Path, PathBuf};
use uvo_storage::audit_log::{
    verify_bytes, AuditEntry, AuditError, AuditKind, AuditLog, Break, BreakReason, Verified,
};
use uvo_types::Hash32;

fn scratch(label: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/audit-log-tests")
        .join(label);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// The body range `(start, end)` of every frame in a serialized log. The
/// frame's four length bytes precede `start`.
fn frame_bodies(bytes: &[u8]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while cursor < bytes.len() {
        let len =
            u32::from_be_bytes(bytes[cursor..cursor + 4].try_into().expect("4 bytes")) as usize;
        out.push((cursor + 4, cursor + 4 + len));
        cursor += 4 + len;
    }
    out
}

fn entry_at(bytes: &[u8], (start, end): (usize, usize)) -> AuditEntry {
    uvo_format::from_canonical(&bytes[start..end]).expect("a framed entry")
}

/// Serialize crafted entries exactly as the log frames them, so a test can
/// present bytes no writer would have produced.
fn serialize(entries: &[AuditEntry]) -> Vec<u8> {
    let mut out = Vec::new();
    for entry in entries {
        let body = uvo_format::to_canonical(entry);
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(&body);
    }
    out
}

fn payload(byte: u8) -> Hash32 {
    Hash32::from_bytes([byte; 32])
}

/// Three appended entries verify as one chain from the zero root: each entry
/// names its predecessor, carries its position, and its payload hash is the
/// SHA-256 of the bytes the caller supplied.
#[test]
fn appended_entries_form_one_chain_from_the_zero_root() {
    let mut log = AuditLog::new();
    let h1 = log
        .append(AuditKind::Transaction, b"first", "one")
        .expect("append");
    let h2 = log
        .append(AuditKind::Transaction, b"second", "two")
        .expect("append");
    let h3 = log
        .append(AuditKind::Transaction, b"third", "three")
        .expect("append");

    assert_eq!(
        log.verify(),
        Ok(Verified {
            entries: 3,
            head: h3
        })
    );

    let bytes = log.bytes();
    let bodies = frame_bodies(bytes);
    assert_eq!(bodies.len(), 3);
    let first = entry_at(bytes, bodies[0]);
    let second = entry_at(bytes, bodies[1]);
    let third = entry_at(bytes, bodies[2]);
    assert_eq!(first.seq, 0);
    assert_eq!(first.prev, Hash32::ZERO);
    assert_eq!(first.kind, AuditKind::Transaction);
    assert_eq!(first.payload, uvo_crypto::sha256(b"first"));
    assert_eq!(first.label, "one");
    assert_eq!(first.hash, h1);
    assert_eq!(second.seq, 1);
    assert_eq!(second.prev, h1);
    assert_eq!(second.hash, h2);
    assert_eq!(third.seq, 2);
    assert_eq!(third.prev, h2);
    assert_eq!(third.label, "three");
    assert_eq!(third.hash, h3);
}

/// The entry hash is a pure function of the entry's fields: an identical
/// rebuild hashes identically, and changing the sequence, the `prev`, the
/// payload or the label each changes it.
#[test]
fn the_entry_hash_covers_sequence_previous_payload_and_label() {
    let base = || {
        AuditEntry::new(
            2,
            payload(7),
            AuditKind::Transaction,
            payload(9),
            "l".into(),
        )
    };
    assert_eq!(base().digest(), base().digest());

    let mut seq = base();
    seq.seq = 3;
    assert_ne!(base().digest(), seq.digest());

    let mut prev = base();
    prev.prev = payload(8);
    assert_ne!(base().digest(), prev.digest());

    let mut payload_changed = base();
    payload_changed.payload = payload(10);
    assert_ne!(base().digest(), payload_changed.digest());

    let mut label = base();
    label.label = "m".into();
    assert_ne!(base().digest(), label.digest());
}

/// An empty log verifies trivially: zero entries and the zero head.
#[test]
fn an_empty_log_verifies_as_zero_entries() {
    assert_eq!(
        verify_bytes(&[]),
        Ok(Verified {
            entries: 0,
            head: Hash32::ZERO
        })
    );
    assert_eq!(AuditLog::new().verify(), verify_bytes(&[]));
}

/// A file-backed log holds on disk exactly the bytes it reports in memory,
/// and those bytes verify to the same head.
#[test]
fn a_file_backed_log_writes_the_same_bytes_it_chains() {
    let dir = scratch("roundtrip");
    let path = dir.join("log.audit");
    let _ = std::fs::remove_file(&path);
    let mut log = AuditLog::create(&path).expect("create");
    log.append(AuditKind::Transaction, b"a", "one")
        .expect("append");
    log.append(AuditKind::Transaction, b"b", "two")
        .expect("append");
    let on_disk = std::fs::read(&path).expect("read back");
    assert_eq!(on_disk, log.bytes());
    assert_eq!(
        verify_bytes(&on_disk),
        Ok(Verified {
            entries: 2,
            head: log.head()
        })
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Creating a log never overwrites an existing file: the second create is
/// refused by name and the first log's bytes are untouched.
#[test]
fn creating_a_log_refuses_to_overwrite_an_existing_file() {
    let dir = scratch("exists");
    let path = dir.join("log.audit");
    let _ = std::fs::remove_file(&path);
    let mut log = AuditLog::create(&path).expect("create");
    log.append(AuditKind::Transaction, b"kept", "one")
        .expect("append");
    let before = std::fs::read(&path).expect("read back");
    match AuditLog::create(&path) {
        Err(AuditError::Exists { path: refused }) => assert_eq!(refused, path),
        other => panic!("a second create must be refused, got {other:?}"),
    }
    assert_eq!(std::fs::read(&path).expect("read back"), before);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Flipping one byte anywhere inside an entry — in its stored hash or in its
/// label — is reported as a hash mismatch AT that entry's sequence number.
#[test]
fn flipping_one_byte_in_an_entry_is_reported_as_a_hash_mismatch_at_that_entry() {
    let mut log = AuditLog::new();
    log.append(AuditKind::Transaction, b"a", "first")
        .expect("append");
    log.append(AuditKind::Transaction, b"b", "second")
        .expect("append");
    log.append(AuditKind::Transaction, b"c", "third")
        .expect("append");
    let pristine = log.bytes().to_vec();
    let bodies = frame_bodies(&pristine);
    let (start, end) = bodies[1];

    // The entry's last field is its own hash; its last byte is the stored
    // hash's last byte.
    let mut flipped_hash = pristine.clone();
    flipped_hash[end - 1] ^= 0x01;
    match verify_bytes(&flipped_hash) {
        Err(Break {
            seq: 1,
            reason: BreakReason::HashMismatch { .. },
        }) => {}
        other => panic!("a flipped hash byte must be a mismatch at entry 1, got {other:?}"),
    }

    // A byte flipped inside the label keeps the encoding readable and still
    // fails the entry's own hash.
    let mut flipped_label = pristine.clone();
    let at = flipped_label[start..end]
        .windows(b"second".len())
        .position(|window| window == b"second")
        .expect("the label is in the frame")
        + start;
    flipped_label[at] ^= 0x01;
    match verify_bytes(&flipped_label) {
        Err(Break {
            seq: 1,
            reason: BreakReason::HashMismatch { .. },
        }) => {}
        other => panic!("a flipped label byte must be a mismatch at entry 1, got {other:?}"),
    }
}

/// Swapping two serialized entries is reported at the first swapped position:
/// the entry there carries a sequence number ahead of its slot.
#[test]
fn swapping_two_serialized_entries_is_reported_at_the_first_swapped_position() {
    let mut log = AuditLog::new();
    log.append(AuditKind::Transaction, b"a", "first")
        .expect("append");
    log.append(AuditKind::Transaction, b"b", "second")
        .expect("append");
    log.append(AuditKind::Transaction, b"c", "third")
        .expect("append");
    let bytes = log.bytes();
    let bodies = frame_bodies(bytes);
    let (mut one_start, one_end) = bodies[1];
    let (two_start, two_end) = bodies[2];
    one_start -= 4; // include the frame's length prefix in the swap
    let mut swapped = Vec::new();
    swapped.extend_from_slice(&bytes[..one_start]);
    swapped.extend_from_slice(&bytes[two_start - 4..two_end]);
    swapped.extend_from_slice(&bytes[one_start..one_end]);
    swapped.extend_from_slice(&bytes[two_end..]);
    assert_eq!(
        verify_bytes(&swapped),
        Err(Break {
            seq: 1,
            reason: BreakReason::MissingEntry {
                expected: 1,
                found: 2
            }
        })
    );
}

/// Removing one frame leaves a hole: the first entry after it carries a
/// sequence number further ahead, reported as a missing entry.
#[test]
fn removing_an_entry_is_reported_as_a_missing_entry_at_the_hole() {
    let mut log = AuditLog::new();
    log.append(AuditKind::Transaction, b"a", "first")
        .expect("append");
    log.append(AuditKind::Transaction, b"b", "second")
        .expect("append");
    log.append(AuditKind::Transaction, b"c", "third")
        .expect("append");
    let bytes = log.bytes();
    let bodies = frame_bodies(bytes);
    let (start, end) = bodies[1];
    let mut removed = Vec::new();
    removed.extend_from_slice(&bytes[..start - 4]);
    removed.extend_from_slice(&bytes[end..]);
    assert_eq!(
        verify_bytes(&removed),
        Err(Break {
            seq: 1,
            reason: BreakReason::MissingEntry {
                expected: 1,
                found: 2
            }
        })
    );
}

/// An entry whose `prev` names the wrong predecessor — with its own hash
/// recomputed so only the link is wrong — is reported as a broken link.
#[test]
fn a_prev_link_that_names_the_wrong_entry_is_reported_as_a_broken_link() {
    let first = AuditEntry::new(
        0,
        Hash32::ZERO,
        AuditKind::Transaction,
        payload(1),
        "a".into(),
    );
    let wrong = AuditEntry::new(
        1,
        payload(3),
        AuditKind::Transaction,
        payload(2),
        "b".into(),
    );
    let bytes = serialize(&[first.clone(), wrong]);
    assert_eq!(
        verify_bytes(&bytes),
        Err(Break {
            seq: 1,
            reason: BreakReason::BrokenPrevLink {
                expected: first.hash,
                found: payload(3)
            }
        })
    );
}

/// A chain whose first entry does not start from the zero root is reported at
/// entry zero.
#[test]
fn a_chain_that_does_not_start_at_the_root_is_reported_at_the_first_entry() {
    let entry = AuditEntry::new(
        0,
        payload(5),
        AuditKind::Transaction,
        payload(1),
        "a".into(),
    );
    let bytes = serialize(&[entry]);
    assert_eq!(
        verify_bytes(&bytes),
        Err(Break {
            seq: 0,
            reason: BreakReason::BrokenPrevLink {
                expected: Hash32::ZERO,
                found: payload(5)
            }
        })
    );
}

/// A sequence that steps backwards (an entry renumbering itself behind its
/// slot, which no append can produce) is reported as reordered entries.
#[test]
fn a_sequence_that_goes_backwards_is_reported_as_a_reorder() {
    let first = AuditEntry::new(
        0,
        Hash32::ZERO,
        AuditKind::Transaction,
        payload(1),
        "a".into(),
    );
    let second = AuditEntry::new(
        1,
        first.hash,
        AuditKind::Transaction,
        payload(2),
        "b".into(),
    );
    let repeated = AuditEntry::new(
        1,
        second.hash,
        AuditKind::Transaction,
        payload(3),
        "c".into(),
    );
    let bytes = serialize(&[first, second, repeated]);
    assert_eq!(
        verify_bytes(&bytes),
        Err(Break {
            seq: 2,
            reason: BreakReason::Reorder {
                expected: 2,
                found: 1
            }
        })
    );
}

/// A frame cut short — in its length header or inside its body — is reported
/// as malformed at the position it occupies.
#[test]
fn a_truncated_frame_is_reported_as_malformed_at_that_entry() {
    let mut log = AuditLog::new();
    log.append(AuditKind::Transaction, b"a", "first")
        .expect("append");
    log.append(AuditKind::Transaction, b"b", "second")
        .expect("append");
    let bytes = log.bytes();
    let bodies = frame_bodies(bytes);
    let (second_start, second_end) = bodies[1];

    // Two bytes of the second frame's length header.
    match verify_bytes(&bytes[..second_start - 2]) {
        Err(Break {
            seq: 1,
            reason: BreakReason::Malformed(_),
        }) => {}
        other => panic!("a cut header must be malformed at entry 1, got {other:?}"),
    }

    // A cut inside the second frame's body.
    match verify_bytes(&bytes[..second_end - 3]) {
        Err(Break {
            seq: 1,
            reason: BreakReason::Malformed(_),
        }) => {}
        other => panic!("a cut body must be malformed at entry 1, got {other:?}"),
    }

    // The header PRESENT and the body absent: remaining bytes equal exactly
    // the header length. The header is read (its length names a non-empty
    // body that is not there), so the break is a truncated FRAME, not a
    // truncated header; only the message separates the two, so it is pinned.
    match verify_bytes(&bytes[..second_start]) {
        Err(Break {
            seq: 1,
            reason: BreakReason::Malformed(message),
        }) => assert_eq!(message, "truncated frame"),
        other => panic!("a frame cut after its header must be a truncated frame, got {other:?}"),
    }
}

/// The log reports what it holds: an in-memory log has no path and counts its
/// entries from zero; a file-backed log names the file it was created at.
#[test]
fn the_log_reports_its_own_count_and_path() {
    let mut log = AuditLog::new();
    assert_eq!(log.count(), 0, "a fresh log holds no entries");
    assert!(log.path().is_none(), "an in-memory log has no file");
    log.append(AuditKind::Transaction, b"a", "first")
        .expect("append");
    assert_eq!(log.count(), 1);
    log.append(AuditKind::Transaction, b"b", "second")
        .expect("append");
    assert_eq!(log.count(), 2);

    let dir = scratch("count-and-path");
    let path = dir.join("audit.log");
    let _ = std::fs::remove_file(&path);
    let file_log = AuditLog::create(&path).expect("create");
    assert_eq!(
        file_log.path(),
        Some(path.as_path()),
        "the file-backed log names the file it was created at"
    );
}

/// A create whose PARENT directory is missing fails as an I/O error, not as
/// "a log is already there": the two name different operator actions, and
/// only the error kind separates them.
#[test]
fn create_with_a_missing_parent_is_an_io_error_not_an_existing_log() {
    let dir = scratch("missing-parent");
    let path = dir.join("no-such-directory").join("audit.log");
    let _ = std::fs::remove_dir_all(dir.join("no-such-directory"));
    match AuditLog::create(&path) {
        Err(AuditError::Io { .. }) => {}
        other => panic!("a missing parent must be an I/O error, got {other:?}"),
    }
}

/// The Display impls render the operator-visible text: a formatter replaced by
/// "write nothing" passes every variant-matching test, so the exact wording an
/// operator reads is pinned here.
#[test]
fn the_display_impls_render_their_text() {
    let path = PathBuf::from("some/log.bin");
    assert_eq!(
        format!("{}", AuditError::Exists { path: path.clone() }),
        "the audit log already exists: some/log.bin"
    );
    assert_eq!(
        format!(
            "{}",
            AuditError::Io {
                op: "append the audit entry"
            }
        ),
        "cannot append the audit entry"
    );

    assert_eq!(
        format!("{}", BreakReason::Malformed("truncated frame".to_owned())),
        "malformed frame: truncated frame"
    );
    assert_eq!(
        format!(
            "{}",
            BreakReason::MissingEntry {
                expected: 1,
                found: 3
            }
        ),
        "missing entry: expected sequence 1, found 3"
    );
    assert_eq!(
        format!(
            "{}",
            BreakReason::Reorder {
                expected: 2,
                found: 0
            }
        ),
        "reordered entries: expected sequence 2, found 0"
    );

    let break_at = Break {
        seq: 7,
        reason: BreakReason::Reorder {
            expected: 2,
            found: 0,
        },
    };
    assert_eq!(
        format!("{break_at}"),
        "entry 7: reordered entries: expected sequence 2, found 0"
    );
}

/// A kind number outside the registry is refused by the decoder rather than
/// guessed, and surfaces as a malformed frame at that entry.
#[test]
fn an_unknown_audit_kind_is_refused() {
    let mut encoder = uvo_format::Encoder::new();
    encoder.map(6);
    encoder.uint(1);
    encoder.uint(0);
    encoder.uint(2);
    encoder.bytes(Hash32::ZERO.as_bytes());
    encoder.uint(3);
    encoder.uint(9); // no such kind
    encoder.uint(4);
    encoder.bytes(Hash32::ZERO.as_bytes());
    encoder.uint(5);
    encoder.text("label");
    encoder.uint(6);
    encoder.bytes(Hash32::ZERO.as_bytes());
    let body = encoder.into_bytes();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(body.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&body);
    match verify_bytes(&bytes) {
        Err(Break {
            seq: 0,
            reason: BreakReason::Malformed(detail),
        }) => assert!(detail.contains("unknown audit kind"), "{detail}"),
        other => panic!("an unknown kind must be malformed at entry 0, got {other:?}"),
    }
}
