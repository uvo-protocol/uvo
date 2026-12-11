//! Frozen-body tests: bind the FROZEN conformance vector bytes to the Rust
//! codec.
//!
//! `conformance/vectors/encoding-bodies.json` freezes the canonical bytes of
//! the nine `TxBody` maps added to UVO-0005 (kinds 7..=15). The CLI and the
//! differential harness check those bytes, but nothing in Rust *decodes* them:
//! a decoder regression that still round-trips the in-memory values (what
//! `mutation_coverage.rs`'s `every_tx_body_variant_round_trips` pins) would slip
//! through here. These tests close that gap by driving the frozen bytes through
//! [`uvo_format::from_canonical`] and [`uvo_format::to_canonical`] directly, so
//! drift in the decoder of any of the nine kinds fails a test.
//!
//! The instruction kind is read out of the canonical CBOR map itself (key 1),
//! not inferred from the case id, so the file names cannot make a broken case
//! pass.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::Value;
use uvo_format::{decode_value, from_canonical, to_canonical, CborValue};
use uvo_transaction::TxBody;

/// One frozen case: its id and its frozen canonical bytes.
struct Case {
    id: String,
    bytes: Vec<u8>,
}

/// Absolute path to the frozen vector file, independent of the working
/// directory and without an `include_str!` that would reach outside the crate.
fn vector_path() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../conformance/vectors/encoding-bodies.json"
    ))
}

/// Load every case from the frozen vector file.
fn load_cases() -> Vec<Case> {
    let path = vector_path();
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let doc: Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
    let cases = doc["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("{}: `cases` is not an array", path.display()));
    cases
        .iter()
        .map(|case| {
            let id = case["id"].as_str().expect("case id is a string").to_owned();
            let hex = case["canonical_hex"]
                .as_str()
                .expect("case canonical_hex is a string");
            let bytes =
                hex::decode(hex).unwrap_or_else(|e| panic!("{id}: canonical_hex is not hex: {e}"));
            Case { id, bytes }
        })
        .collect()
}

/// Read the instruction kind (key 1) out of a frozen body by decoding the
/// canonical CBOR ourselves, independently of the case id.
fn kind_of(bytes: &[u8]) -> u64 {
    match decode_value(bytes).expect("frozen body is canonical CBOR") {
        CborValue::Map(pairs) => pairs
            .into_iter()
            .find_map(|(key, value)| match (key, value) {
                (CborValue::Uint(1), CborValue::Uint(kind)) => Some(kind as u64),
                _ => None,
            })
            .expect("frozen body has an integer kind at key 1"),
        other => panic!("frozen body must be a map, got {other:?}"),
    }
}

/// Each frozen body decodes with the Rust codec and re-encodes to the identical
/// bytes. This byte-identity is the property that pins the transaction id.
#[test]
fn every_frozen_body_re_encodes_byte_identically() {
    let cases = load_cases();
    assert!(!cases.is_empty(), "the frozen vector file has no cases");
    for case in &cases {
        let body = from_canonical::<TxBody>(&case.bytes)
            .unwrap_or_else(|e| panic!("{}: from_canonical failed: {e}", case.id));
        let re_encoded = to_canonical(&body);
        assert_eq!(
            re_encoded, case.bytes,
            "{}: canonical bytes are not stable across decode/encode",
            case.id
        );
    }
}

/// The kind the decoder produces matches the kind encoded at key 1 of the
/// frozen map, read independently of the file name.
#[test]
fn the_frozen_body_kind_key_matches_the_decoded_body() {
    for case in &load_cases() {
        let body = from_canonical::<TxBody>(&case.bytes)
            .unwrap_or_else(|e| panic!("{}: from_canonical failed: {e}", case.id));
        let key_kind = kind_of(&case.bytes);
        assert_eq!(
            key_kind,
            u64::from(body.instruction() as u8),
            "{}: key-1 kind disagrees with the decoded body's instruction",
            case.id
        );
    }
}

/// The nine cases cover exactly the kinds 7..=15, once each. A missing or extra
/// kind is named in the failure.
#[test]
fn the_frozen_bodies_cover_kinds_7_to_15_once_each() {
    let cases = load_cases();
    let kinds: Vec<u64> = cases.iter().map(|case| kind_of(&case.bytes)).collect();

    let present: BTreeSet<u64> = kinds.iter().copied().collect();
    let expected: BTreeSet<u64> = (7u64..=15).collect();
    let missing: Vec<u64> = expected.difference(&present).copied().collect();
    let extra: Vec<u64> = present.difference(&expected).copied().collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "frozen bodies must cover kinds 7..=15 exactly once each; \
         missing {missing:?}, extra {extra:?}"
    );

    let mut sorted = kinds.clone();
    sorted.sort_unstable();
    assert_eq!(
        sorted,
        (7u64..=15).collect::<Vec<_>>(),
        "frozen bodies must cover kinds 7..=15 exactly once each"
    );
}

/// A deliberately corrupted frozen body is rejected. Flipping the CBOR map
/// header (byte 0) makes every case structurally invalid -- a taller-than-
/// declared map is left short, a shorter one leaves trailing bytes -- so the
/// decoder must refuse it. Without this, the suite above could only prove that
/// *some* bytes decode.
#[test]
fn a_corrupted_frozen_body_is_rejected() {
    for case in &load_cases() {
        let mut corrupted = case.bytes.clone();
        corrupted[0] ^= 0x01; // flip the map header's low bit
        assert_ne!(
            corrupted, case.bytes,
            "{}: corruption must change the bytes",
            case.id
        );
        let result = from_canonical::<TxBody>(&corrupted);
        assert!(
            result.is_err(),
            "{}: a corrupted frozen body must be rejected, but it decoded",
            case.id
        );
    }
}
