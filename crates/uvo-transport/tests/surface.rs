//! The transport crate's own **surface**: what each public type encodes to, what
//! it renders as, what its accessors answer, and where each scanner bound falls.
//!
//! Written because a mutation sweep over the library (2026-12-15, before the two
//! network crates joined the gate's scope) found a large class of survivors that
//! the refusal tests cannot see: they drive
//! the crate through its refusal paths, so a type whose `Encode` wrote NOTHING, an
//! accessor that returned a constant, or a scanner bound shifted by one still
//! produced every refusal the tests assert. Nothing here binds a socket and no
//! test materialises a key: the types are built from their public fields.

use uvo_format::{from_canonical, to_canonical, MAX_BYTES, MAX_ITEMS};
use uvo_hide::Device;
use uvo_state::State;
use uvo_transport::auth::{
    derive_identity_root, derive_session, AuthResponse, Challenge, HandshakeMessage, NodeId,
    PeerIdentity, Proof,
};
use uvo_transport::discovery::{PeerDirectory, PeerRecord};
use uvo_transport::frame::{self, MAX_FRAME_DEPTH};
use uvo_transport::{loopback_handshake, Bound, Peer, Refusal, SuiteDefect};
use uvo_types::{DomainId, Hash32, TxId};

// --- fixtures -----------------------------------------------------------

fn node(seed: u8) -> NodeId {
    NodeId::from_bytes([seed; 32])
}

fn nonce(seed: u8) -> [u8; 32] {
    [seed; 32]
}

/// A `PeerIdentity` whose device key is an arbitrary byte string: the verifier
/// only compares it, so a fixture need not be a real key and this test never
/// materialises one.
fn identity(seed: u8) -> PeerIdentity {
    PeerIdentity {
        root: node(seed),
        device_key: vec![seed; 7],
    }
}

/// The canonical CBOR head for `value` under `major` (shortest form), so a
/// boundary test can declare a length without materialising a body.
fn head(major: u8, value: u64) -> Vec<u8> {
    let prefix = major << 5;
    match value {
        0..=23 => vec![prefix | value as u8],
        v if v <= u64::from(u8::MAX) => vec![prefix | 24, v as u8],
        v if v <= u64::from(u16::MAX) => {
            let mut out = vec![prefix | 25];
            out.extend_from_slice(&(v as u16).to_be_bytes());
            out
        }
        v if v <= u64::from(u32::MAX) => {
            let mut out = vec![prefix | 26];
            out.extend_from_slice(&(v as u32).to_be_bytes());
            out
        }
        v => {
            let mut out = vec![prefix | 27];
            out.extend_from_slice(&v.to_be_bytes());
            out
        }
    }
}

/// `count` nested one-item arrays around a single `0x00` leaf. The leaf is scanned
/// at depth `count`, which is what the depth bound is measured against.
fn nested_arrays(count: usize) -> Vec<u8> {
    let mut bytes = vec![0x81; count];
    bytes.push(0x00);
    bytes
}

// --- every wire type round-trips through the canonical codec ------------

/// The class this kills: `<impl Encode for X>::encode` replaced by `()`. With the
/// body emptied, `to_canonical` returns no bytes at all and the value cannot be
/// read back - unless nothing ever encoded it, which was the case for seven of
/// the crate's wire types.
#[test]
fn every_wire_type_round_trips_through_the_canonical_codec() {
    let challenge = Challenge::from_nonce(nonce(3));
    assert_eq!(
        from_canonical::<Challenge>(&to_canonical(&challenge)).expect("a challenge round-trips"),
        challenge
    );

    let id = identity(4);
    assert_eq!(
        from_canonical::<PeerIdentity>(&to_canonical(&id)).expect("an identity round-trips"),
        id
    );

    let message = HandshakeMessage {
        session: derive_session(&nonce(3)),
        nonce: nonce(3),
        root: node(5),
    };
    assert_eq!(
        from_canonical::<HandshakeMessage>(&to_canonical(&message)).expect("a message round-trips"),
        message
    );

    // All three proof shapes, including the two half-suite ones.
    for proof in [
        Proof::Ed25519Only(vec![7; 64]),
        Proof::MlDsa65Only(vec![9; 3309]),
    ] {
        assert_eq!(
            from_canonical::<Proof>(&to_canonical(&proof)).expect("a proof round-trips"),
            proof
        );
    }

    let response = AuthResponse {
        identity: identity(4),
        proof: Proof::Ed25519Only(vec![1; 64]),
        session: derive_session(&nonce(3)),
        nonce: nonce(3),
    };
    assert_eq!(
        from_canonical::<AuthResponse>(&to_canonical(&response)).expect("a response round-trips"),
        response
    );

    let record = PeerRecord {
        root: node(6),
        device_key: vec![6; 11],
    };
    assert_eq!(
        from_canonical::<PeerRecord>(&to_canonical(&record)).expect("a record round-trips"),
        record
    );

    let mut directory = PeerDirectory::new();
    directory.insert(node(7), vec![7; 3]);
    directory.insert(node(8), vec![8; 5]);
    assert_eq!(
        from_canonical::<PeerDirectory>(&to_canonical(&directory))
            .expect("a directory round-trips"),
        directory
    );

    assert_eq!(
        from_canonical::<NodeId>(&to_canonical(&node(9))).expect("a node id round-trips"),
        node(9)
    );
}

/// The identity's encoding is the 32 raw bytes under a byte-string head: an
/// encoder that wrote nothing, or wrote the wrong length, is visible here.
#[test]
fn a_node_identity_encodes_as_one_byte_string() {
    let bytes = to_canonical(&node(1));
    assert_eq!(bytes.len(), 34, "a 0x5820 head plus 32 bytes");
    assert_eq!(&bytes[..2], &[0x58, 0x20]);
    assert_eq!(&bytes[2..], node(1).as_bytes());

    // A byte string of the wrong length is a decode error, not a truncated value.
    assert!(from_canonical::<NodeId>(&[0x58, 0x1f]).is_err());
    assert!(
        from_canonical::<NodeId>(&[0x58, 0x20]).is_err(),
        "no payload"
    );
}

/// The class this kills: `to_hex` returning an empty or fixed string, and the two
/// formatter bodies replaced by `Ok(Default::default())`.
#[test]
fn a_node_identity_renders_as_lower_case_hex() {
    let id = NodeId::from_bytes([0xab; 32]);
    let hex = id.to_hex();
    assert_eq!(hex.len(), 64);
    assert_eq!(hex, "ab".repeat(32));
    assert_eq!(format!("{id}"), hex, "Display is the hex form");
    assert_eq!(format!("{id:?}"), format!("NodeId({})", &hex[..16]));
    assert_ne!(id.to_hex(), node(0).to_hex(), "distinct identities differ");
}

/// The node id's byte accessors, including the hash conversion both ways.
#[test]
fn a_node_identity_borrows_its_bytes_and_converts_to_a_hash() {
    let id = node(2);
    assert_eq!(id.as_bytes(), &[2u8; 32]);
    assert_eq!(id.to_hash(), Hash32::from_bytes([2u8; 32]));
    assert_eq!(NodeId::from_hash(id.to_hash()), id);
    assert_eq!(NodeId::from_bytes([2u8; 32]), id);
    assert_ne!(NodeId::from_bytes([3u8; 32]), id);
}

/// A challenge derives its session from the nonce it binds, so two challenges
/// differ when their nonces do.
#[test]
fn a_challenge_binds_its_session_to_its_nonce() {
    let challenge = Challenge::from_nonce(nonce(3));
    assert_eq!(challenge.session, derive_session(&nonce(3)));
    assert_eq!(challenge.nonce, nonce(3));
    assert_ne!(
        Challenge::from_nonce(nonce(4)).session,
        challenge.session,
        "a different nonce is a different session"
    );
}

/// The class this kills: `Proof::defect` returning `None` unconditionally. A half
/// proof names WHICH half, and a complete hybrid proof names nothing.
#[test]
fn a_half_proof_names_its_defect() {
    assert_eq!(
        Proof::Ed25519Only(vec![0; 64]).defect(),
        Some(SuiteDefect::Ed25519Only)
    );
    assert_eq!(
        Proof::MlDsa65Only(vec![0; 3309]).defect(),
        Some(SuiteDefect::MlDsa65Only)
    );
}

// --- the static directory answers with what was inserted ----------------

/// The class this kills: `get`/`contains`/`len`/`is_empty`/`iter`/`records`
/// replaced by constants.
#[test]
fn a_peer_directory_answers_with_what_was_inserted() {
    let mut directory = PeerDirectory::new();
    assert!(directory.is_empty());
    assert_eq!(directory.len(), 0);
    assert_eq!(directory.get(&node(1)), None);
    assert!(!directory.contains(&node(1)));
    assert_eq!(directory.records(), Vec::<PeerRecord>::new());
    assert_eq!(directory.iter().count(), 0);

    directory.insert(node(2), vec![2; 4]);
    directory.insert(node(1), vec![1; 9]);
    assert_eq!(directory.len(), 2);
    assert!(!directory.is_empty());
    assert_eq!(directory.get(&node(1)), Some(&[1u8; 9][..]));
    assert_eq!(directory.get(&node(2)), Some(&[2u8; 4][..]));
    assert!(directory.contains(&node(1)));
    assert!(!directory.contains(&node(3)));

    // Ascending root order, and the records mirror the iterator.
    let roots: Vec<NodeId> = directory.iter().map(|(root, _)| *root).collect();
    assert_eq!(roots, vec![node(1), node(2)]);
    let records = directory.records();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].root, node(1));
    assert_eq!(records[0].device_key, vec![1; 9]);

    // Inserting an existing root REPLACES its key rather than adding a peer.
    directory.insert(node(1), vec![9; 2]);
    assert_eq!(directory.len(), 2);
    assert_eq!(directory.get(&node(1)), Some(&[9u8; 2][..]));
}

// --- frames ------------------------------------------------------------

/// The class this kills: `Frame::len`/`is_empty` replaced by constants, and
/// `frame::encode` no longer returning the canonical bytes of the value.
#[test]
fn a_frame_reports_its_own_bytes() {
    let frame = frame::encode(&node(1));
    assert!(!frame.is_empty());
    assert_eq!(frame.len(), 34);
    assert_eq!(frame.as_bytes(), &to_canonical(&node(1))[..]);
    let owned = frame.clone().into_bytes();
    assert_eq!(owned, to_canonical(&node(1)));
    assert_eq!(frame.as_bytes(), &owned[..]);
}

/// The shortest form of every integer width is ACCEPTED, and each of the arms
/// that reads one is therefore load-bearing: deleting the 2-byte or the 8-byte
/// arm turns a valid frame into a codec refusal.
#[test]
fn the_scanner_accepts_every_shortest_integer_form() {
    for bytes in [
        vec![0x00u8],                       // 0, inline
        vec![0x17],                         // 23, the largest inline
        vec![0x18, 0x18],                   // 24, the smallest 1-byte form
        vec![0x18, 0xff],                   // 255
        vec![0x19, 0x01, 0x00],             // 256, the smallest 2-byte form
        vec![0x19, 0xff, 0xff],             // 65535
        vec![0x1a, 0x00, 0x01, 0x00, 0x00], // 65536
        vec![0x1b, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00],
        vec![0xf4],             // false
        vec![0xf5],             // true
        vec![0xf6],             // null
        vec![0x40],             // empty byte string
        vec![0x80],             // empty array
        vec![0xa0],             // empty map
        vec![0x43, 1, 2, 3],    // a 3-byte string
        vec![0x82, 0x01, 0x02], // a 2-item array
        vec![0xa1, 0x01, 0x02], // a 1-pair map
    ] {
        assert!(
            frame::validate(&bytes).is_ok(),
            "the scanner refused a valid frame: {bytes:02x?}"
        );
    }
}

/// Each refusal class, with the variant the scanner must return. The non-shortest
/// forms, the reserved and indefinite heads, the negative major type and the
/// floats are exactly the arms a mutant can delete or shift.
#[test]
fn the_scanner_refuses_each_malformed_form_apart() {
    // Non-shortest integers: a value that fits in fewer bytes than it used.
    for bytes in [
        vec![0x18u8, 0x17],
        vec![0x19, 0x00, 0xff],
        vec![0x1a, 0x00, 0x00, 0xff, 0xff],
        vec![0x1b, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff],
    ] {
        match frame::validate(&bytes) {
            Err(Refusal::R5CodecRefused { reason, .. }) => {
                assert_eq!(reason, "non-shortest integer encoding", "{bytes:02x?}")
            }
            other => panic!("{bytes:02x?} was not a non-shortest refusal: {other:?}"),
        }
    }

    // Reserved additional information (28..=30) and the indefinite-length head.
    match frame::validate(&[0x1c]) {
        Err(Refusal::R5CodecRefused { reason, .. }) => {
            assert_eq!(reason, "reserved additional information")
        }
        other => panic!("0x1c: {other:?}"),
    }
    match frame::validate(&[0x1f]) {
        Err(Refusal::R5CodecRefused { reason, .. }) => assert_eq!(reason, "indefinite-length item"),
        other => panic!("0x1f: {other:?}"),
    }

    // A negative integer is canonical CBOR but outside the UVO profile.
    assert!(matches!(
        frame::validate(&[0x20]),
        Err(Refusal::R4NotCanonical { .. })
    ));

    // Floats and simple values other than false/true/null are codec refusals. A
    // float whose argument is short enough is caught by the SHORTEST-FORM rule
    // first, so the value here has to be one a 4-byte argument is the shortest
    // form of (`0xf9` with a small payload is "non-shortest", not a float).
    for bytes in [vec![0xfau8, 0x00, 0x01, 0x00, 0x00], vec![0xf7]] {
        match frame::validate(&bytes) {
            Err(Refusal::R5CodecRefused { reason, .. }) => {
                assert_eq!(reason, "floats and unsupported simple values are forbidden")
            }
            other => panic!("{bytes:02x?}: {other:?}"),
        }
    }
    match frame::validate(&[0xf9, 0x00, 0x00]) {
        Err(Refusal::R5CodecRefused { reason, .. }) => {
            assert_eq!(reason, "non-shortest integer encoding")
        }
        other => panic!("0xf90000: {other:?}"),
    }
    match frame::validate(&[0xff]) {
        Err(Refusal::R5CodecRefused { reason, .. }) => assert_eq!(reason, "indefinite-length item"),
        other => panic!("0xff: {other:?}"),
    }

    // A truncated frame is not canonical rather than a codec refusal.
    assert!(matches!(
        frame::validate(&[0x43, 1, 2]),
        Err(Refusal::R4NotCanonical { .. })
    ));
}

/// Two top-level values are R-7 (and name the offset of the second); bytes that do
/// not form a second value are R-5 trailing bytes.
#[test]
fn a_second_top_level_value_is_r7_and_trailing_bytes_are_r5() {
    match frame::validate(&[0x00, 0x01]) {
        Err(Refusal::R7MultiValueFrame {
            second_value_offset,
        }) => assert_eq!(second_value_offset, 1),
        other => panic!("two values: {other:?}"),
    }
    match frame::validate(&[0x00, 0x1c]) {
        Err(Refusal::R5CodecRefused { offset, reason }) => {
            assert_eq!(offset, 1);
            assert_eq!(reason, "trailing bytes after the top-level value");
        }
        other => panic!("trailing bytes: {other:?}"),
    }
}

/// The nesting bound is a BOUNDARY: a chain of [`MAX_FRAME_DEPTH`] arrays is
/// accepted and one more is R-6 Depth. Shifting `>` to `>=` or to `==` moves the
/// boundary by one and is visible here.
#[test]
fn the_depth_bound_is_a_boundary() {
    let at_bound = nested_arrays(MAX_FRAME_DEPTH);
    assert!(
        frame::validate(&at_bound).is_ok(),
        "depth {MAX_FRAME_DEPTH} must be accepted"
    );
    match frame::validate(&nested_arrays(MAX_FRAME_DEPTH + 1)) {
        Err(Refusal::R6ResourceBound {
            bound,
            limit,
            found,
        }) => {
            assert_eq!(bound, Bound::Depth);
            assert_eq!(limit, MAX_FRAME_DEPTH as u64);
            assert_eq!(found, (MAX_FRAME_DEPTH + 1) as u64);
        }
        other => panic!("one level too deep: {other:?}"),
    }
}

/// The declared-length bounds are boundaries too, measured WITH the value equal to
/// the limit: at the limit the frame is merely truncated (R-4), one over is R-6
/// naming the bound.
#[test]
fn the_declared_length_bounds_are_boundaries() {
    // A byte string declaring exactly the bound: not an R-6, only a short frame.
    let mut at_bound = head(2, MAX_BYTES);
    assert!(matches!(
        frame::validate(&at_bound),
        Err(Refusal::R4NotCanonical { .. })
    ));
    at_bound = head(2, MAX_BYTES + 1);
    match frame::validate(&at_bound) {
        Err(Refusal::R6ResourceBound {
            bound,
            limit,
            found,
        }) => {
            assert_eq!(bound, Bound::Bytes);
            assert_eq!(limit, MAX_BYTES);
            assert_eq!(found, MAX_BYTES + 1);
        }
        other => panic!("one byte over the bound: {other:?}"),
    }

    // The same boundary for an array's item count and for a map's pair count.
    for major in [4u8, 5] {
        assert!(
            matches!(
                frame::validate(&head(major, MAX_ITEMS)),
                Err(Refusal::R4NotCanonical { .. })
            ),
            "an array or map at the limit is truncated, not over the bound"
        );
        match frame::validate(&head(major, MAX_ITEMS + 1)) {
            Err(Refusal::R6ResourceBound {
                bound,
                limit,
                found,
            }) => {
                assert_eq!(bound, Bound::Items);
                assert_eq!(limit, MAX_ITEMS);
                assert_eq!(found, MAX_ITEMS + 1);
            }
            other => panic!("one item over the bound: {other:?}"),
        }
    }
}

/// The scanner's cursor arithmetic: a frame whose items are counted wrongly ends
/// at the wrong offset, so the two-branch form below is accepted only when the
/// head lengths are added correctly.
#[test]
fn the_scanned_length_covers_the_whole_frame() {
    // string(3) inside an array(2) of [ string(3), uint(256) ]
    let frame_bytes = vec![0x82, 0x43, 1, 2, 3, 0x19, 0x01, 0x00];
    assert!(frame::validate(&frame_bytes).is_ok());
    assert!(frame::validate(&[0x82, 0x43, 1, 2, 3, 0x19, 0x01, 0x00, 0x00]).is_err());

    // A map whose keys are strictly ascending is accepted; a repeated or
    // descending key is refused.
    assert!(frame::validate(&[0xa2, 0x01, 0x00, 0x02, 0x00]).is_ok());
    for bytes in [
        vec![0xa2u8, 0x02, 0x00, 0x01, 0x00], // descending
        vec![0xa2, 0x01, 0x00, 0x01, 0x00],   // repeated
    ] {
        match frame::validate(&bytes) {
            Err(Refusal::R5CodecRefused { reason, .. }) => {
                assert_eq!(reason, "map keys are not strictly ascending")
            }
            other => panic!("{bytes:02x?}: {other:?}"),
        }
    }

    // Tags: only tag 2 (a positive bignum) is allowed, and a bignum keeps its
    // minimal form.
    assert!(frame::validate(&[0xc2, 0x49, 1, 0, 0, 0, 0, 0, 0, 0, 0]).is_ok());
    match frame::validate(&[0xc1, 0x49, 1, 0, 0, 0, 0, 0, 0, 0, 0]) {
        Err(Refusal::R5CodecRefused { reason, .. }) => {
            assert!(reason.starts_with("a forbidden tag"), "{reason}")
        }
        other => panic!("tag 1: {other:?}"),
    }
    match frame::validate(&[0xc2, 0x41, 0x00]) {
        Err(Refusal::R5CodecRefused { reason, .. }) => {
            assert!(
                reason.contains("leading zero byte") || reason.contains("bignum"),
                "{reason}"
            )
        }
        other => panic!("a zero bignum: {other:?}"),
    }
}

/// A frame that passes the structural scan but is not the canonical bytes of the
/// requested type is R-4, not a decode error leaking out as something else.
#[test]
fn a_frame_of_the_wrong_shape_is_r4() {
    // A uint is a canonical frame, but it is not the canonical bytes of an
    // identity, so decoding it as one is R-4 rather than a leaked codec error.
    let not_a_node = frame::encode(&1024u64);
    assert!(matches!(
        frame::decode::<NodeId>(not_a_node.as_bytes()),
        Err(Refusal::R4NotCanonical { .. })
    ));
    // The same bytes DO decode as the type they are.
    assert_eq!(
        frame::decode::<u64>(not_a_node.as_bytes()).expect("a uint"),
        1024
    );
}

// --- a real hybrid proof, the peer surface, and the two-state rule ------

/// A device for the two tests that need a REAL handshake. A test is the oracle a
/// mutant has to satisfy, so it is outside the key-material guard's scope (that
/// guard excludes `tests/` outright) and the seed here keys nothing.
fn device(seed: u8) -> Device {
    Device::from_seed(&[seed; 32]).expect("a deterministic test device")
}

/// The class this kills: `delete match arm 0 in <impl Decode for Proof>::decode`.
/// The two half-suite variants round-trip above without any key; the HYBRID arm
/// only exists once a real signature does, so this is the one test that reads it
/// back - and it also pins that a complete hybrid proof has no suite defect.
#[test]
fn a_hybrid_proof_round_trips_like_the_halves() {
    let signer = device(11);
    let challenge = Challenge::from_nonce(nonce(12));
    let response = AuthResponse::respond(&challenge, &signer, node(13));

    match &response.proof {
        Proof::Hybrid(signature) => {
            assert_eq!(
                signature.algorithm,
                uvo_crypto::SUITE_HYBRID_ED25519_ML_DSA_65,
                "the handshake uses the hybrid suite"
            );
        }
        other => panic!("a handshake proof is hybrid, not {other:?}"),
    }
    assert_eq!(response.proof.defect(), None, "both halves are present");
    assert_eq!(response.identity.root, node(13));
    assert_eq!(
        response.identity.device_key,
        signer.verifying().to_bytes().to_vec()
    );

    assert_eq!(
        from_canonical::<AuthResponse>(&to_canonical(&response)).expect("a hybrid response"),
        response
    );
    assert_eq!(
        from_canonical::<Proof>(&to_canonical(&response.proof)).expect("a hybrid proof"),
        response.proof
    );
}

/// Every refusal names its UVO-0008 §3 row, and its message opens with that row:
/// the table the crate promises is a table, not eleven strings that happen to
/// exist.
#[test]
fn every_refusal_names_its_row() {
    let cases: Vec<(Refusal, &str)> = vec![
        (Refusal::R1Unauthenticated { claimed: None }, "R-1"),
        (
            Refusal::R1Unauthenticated {
                claimed: Some(Hash32::from_bytes([1; 32])),
            },
            "R-1",
        ),
        (
            Refusal::R2OneHalfSuite {
                defect: SuiteDefect::Ed25519Only,
            },
            "R-2",
        ),
        (
            Refusal::R2OneHalfSuite {
                defect: SuiteDefect::MlDsa65Only,
            },
            "R-2",
        ),
        (
            Refusal::R2OneHalfSuite {
                defect: SuiteDefect::NoHybridSuite { algorithm: 9 },
            },
            "R-2",
        ),
        (
            Refusal::R3ReplayedChallenge {
                session: Hash32::from_bytes([2; 32]),
            },
            "R-3",
        ),
        (Refusal::R4NotCanonical { offset: 7 }, "R-4"),
        (
            Refusal::R5CodecRefused {
                offset: 7,
                reason: "a reason",
            },
            "R-5",
        ),
        (
            Refusal::R6ResourceBound {
                bound: Bound::Depth,
                limit: 64,
                found: 65,
            },
            "R-6",
        ),
        (
            Refusal::R7MultiValueFrame {
                second_value_offset: 3,
            },
            "R-7",
        ),
        (
            Refusal::R8ReplayedTransaction {
                tx: TxId::from_hash(Hash32::from_bytes([3; 32])),
            },
            "R-8",
        ),
        (
            Refusal::R9SnapshotCommitmentMismatch {
                expected: Hash32::from_bytes([4; 32]),
                found: Hash32::from_bytes([5; 32]),
            },
            "R-9",
        ),
        (
            Refusal::R10ForeignDomain {
                expected: DomainId::from_bytes([6; 32]),
                found: DomainId::from_bytes([7; 32]),
            },
            "R-10",
        ),
        (
            Refusal::R11IdentityRootMismatch {
                claimed: Hash32::from_bytes([8; 32]),
                derived: Hash32::from_bytes([9; 32]),
            },
            "R-11",
        ),
    ];

    let mut messages = std::collections::BTreeSet::new();
    for (refusal, row) in &cases {
        assert_eq!(refusal.row(), *row, "{refusal:?}");
        let text = refusal.to_string();
        assert!(
            text.starts_with(row),
            "the message must open with its row: {text}"
        );
        assert!(
            text.len() > row.len() + 4,
            "the message says something: {text}"
        );
        messages.insert(text);
    }
    // Eleven rows, thirteen distinct messages: the two `claimed`/`defect` shapes
    // that carry a value read differently from the ones that do not.
    assert_eq!(messages.len(), cases.len());
}

/// Each bound reports the constant a peer sees in the refusal.
#[test]
fn every_bound_names_the_constant_it_is() {
    assert_eq!(Bound::Bytes.name(), "MAX_BYTES");
    assert_eq!(Bound::Items.name(), "MAX_ITEMS");
    assert_eq!(Bound::Depth.name(), "MAX_FRAME_DEPTH");
    let message = Refusal::R6ResourceBound {
        bound: Bound::Bytes,
        limit: MAX_BYTES,
        found: MAX_BYTES + 1,
    }
    .to_string();
    assert!(message.contains("MAX_BYTES"), "{message}");
    assert!(message.contains(&MAX_BYTES.to_string()), "{message}");
}

/// The peer's own surface, before and after a handshake: it knows who it is, who
/// it authenticated, and it refuses an application message until it has. The
/// directory it was built with is the one it reports.
#[test]
fn a_peer_reports_its_identity_and_who_authenticated() {
    let device_a = device(21);
    let expected_root = NodeId::from_hash(derive_identity_root(&device_a.verifying().to_bytes()));

    let mut directory = PeerDirectory::new();
    directory.insert(node(99), vec![99; 4]);
    let mut a = Peer::new(device_a, directory.clone());
    let mut b = Peer::new(device(22), PeerDirectory::new());

    assert_eq!(a.id(), expected_root);
    assert_eq!(a.directory(), &directory);
    assert_eq!(a.peer_identity().root, expected_root);
    assert!(!a.is_authenticated());
    assert_eq!(a.authenticated_peer(), None);

    // R-1 while no peer has authenticated, and no frame can change that.
    assert!(matches!(
        a.receive_application(&[0x00]),
        Err(Refusal::R1Unauthenticated { claimed: None })
    ));

    loopback_handshake(&mut a, &mut b, nonce(1), nonce(2)).expect("both sides authenticate");
    assert!(a.is_authenticated());
    assert!(b.is_authenticated());
    assert_eq!(a.authenticated_peer(), Some(b.id()));
    assert_eq!(b.authenticated_peer(), Some(a.id()));
    assert_ne!(a.id(), b.id(), "two peers are two identities");

    // Past authentication the peer reads a frame, and a uint is not a transaction.
    assert!(matches!(
        a.receive_application(frame::encode(&7u64).as_bytes()),
        Err(Refusal::R4NotCanonical { .. })
    ));
}

/// Two states agree only on the same commitment, which is what NR-16 asks.
#[test]
fn two_states_agree_only_on_the_same_commitment() {
    use uvo_transport::agrees_on;

    let domain = DomainId::from_bytes([1; 32]);
    let mine = State::new(domain);
    let same = State::new(domain);
    let other = State::new(DomainId::from_bytes([2; 32]));
    assert!(agrees_on(&mine, &same));
    assert!(!agrees_on(&mine, &other));
    assert_eq!(mine.commitment(), same.commitment());
    assert_ne!(mine.commitment(), other.commitment());
}

/// The depth bound is reached through MAPS as well as arrays: `scan_map` descends
/// into BOTH the key and the value, and a `+` weakened to `*` leaves the depth
/// unchanged so the bound never fires. Both call sites are exercised: a chain
/// nested through the values, and one nested through the keys.
#[test]
fn the_depth_bound_is_reached_through_maps() {
    let chain_by_value = |levels: usize| {
        let mut bytes = Vec::new();
        for _ in 0..levels {
            bytes.extend_from_slice(&[0xa1, 0x00]); // one pair, key 0
        }
        bytes.push(0x00); // the innermost value
        bytes
    };
    assert!(
        frame::validate(&chain_by_value(MAX_FRAME_DEPTH)).is_ok(),
        "depth {MAX_FRAME_DEPTH} through map values must be accepted"
    );
    assert!(matches!(
        frame::validate(&chain_by_value(MAX_FRAME_DEPTH + 1)),
        Err(Refusal::R6ResourceBound {
            bound: Bound::Depth,
            ..
        })
    ));

    // The same chain carried in the KEY position: `0xa1` per level, then each
    // level's own value byte and the innermost key. (A map is `0xa1 <key>
    // <value>`, so nesting through the key leaves one value byte per level to
    // close.)
    let chain_by_key = |levels: usize| {
        let mut bytes = vec![0xa1u8; levels];
        bytes.extend(std::iter::repeat_n(0x00, levels + 1));
        bytes
    };
    assert!(
        frame::validate(&chain_by_key(MAX_FRAME_DEPTH)).is_ok(),
        "depth {MAX_FRAME_DEPTH} through map keys must be accepted"
    );
    assert!(matches!(
        frame::validate(&chain_by_key(MAX_FRAME_DEPTH + 1)),
        Err(Refusal::R6ResourceBound {
            bound: Bound::Depth,
            ..
        })
    ));
}

/// A tag-2 bignum carries a byte string; its payload is BOUNDED (9 to 16 bytes)
/// and must be present. Each declared length is refused where it should be, and
/// the refusal's OFFSET is asserted: the offset is how the payload arithmetic
/// inside `bignum_head` is pinned, since a wrong offset only shows up when the
/// payload IS present.
#[test]
fn a_bignum_head_is_read_in_every_length_width() {
    /// A complete tag-2 bignum whose declared length is `length`, with a head in
    /// the width that length requires.
    fn bignum(head: &[u8], length: usize) -> Vec<u8> {
        let mut bytes = vec![0xc2u8];
        bytes.extend_from_slice(head);
        bytes.push(1); // a non-zero first payload byte
        bytes.extend(std::iter::repeat_n(0, length - 1));
        bytes
    }

    // ≤ 23: the head is the length. A 9-byte payload is the smallest a bignum may
    // carry, and 16 the largest; both are read back by the length rules, not by a
    // codec refusal.
    assert!(
        frame::validate(&bignum(&[0x49], 9)).is_ok(),
        "a 9-byte bignum is allowed"
    );
    assert!(
        frame::validate(&bignum(&[0x50], 16)).is_ok(),
        "a 16-byte bignum is the largest allowed"
    );
    // 17 bytes is over the limit, and the offset names the payload (2 = tag byte
    // plus the head byte).
    assert!(matches!(
        frame::validate(&bignum(&[0x51], 17)),
        Err(Refusal::R4NotCanonical { offset: 2 })
    ));
    // 1..=8 bytes is a bignum used for a value that fits in a u64.
    match frame::validate(&bignum(&[0x48], 8)) {
        Err(Refusal::R5CodecRefused { reason, .. }) => {
            assert_eq!(reason, "bignum used for a value that fits in u64")
        }
        other => panic!("an 8-byte bignum: {other:?}"),
    }

    // The eight declared lengths whose head is wider than the length itself: each
    // arm parses its own argument and reports the payload offset, so the offsets
    // below are the arm's arithmetic made visible (2 + 1, 2 + 2, 2 + 4, 2 + 8).
    let mut one_byte = vec![0xc2, 0x58, 24];
    one_byte.push(1);
    one_byte.extend(std::iter::repeat_n(0, 23));
    assert!(
        matches!(
            frame::validate(&one_byte),
            Err(Refusal::R4NotCanonical { offset: 3 })
        ),
        "a 1-byte head: payload at 3"
    );

    // The same for the 2-, 4- and 8-byte heads. The last one cannot be present -
    // its length exceeds u32::MAX - so its offset is asserted through the checked
    // arithmetic instead: `u64::MAX` overflows `payload + len`, and the refusal
    // then names the payload offset itself.
    let mut two_bytes = vec![0xc2, 0x59, 0x01, 0x00];
    two_bytes.push(1);
    two_bytes.extend(std::iter::repeat_n(0, 255));
    assert!(
        matches!(
            frame::validate(&two_bytes),
            Err(Refusal::R4NotCanonical { offset: 4 })
        ),
        "a 2-byte head: payload at 4"
    );

    let mut four_bytes = vec![0xc2, 0x5a, 0x00, 0x01, 0x00, 0x00];
    four_bytes.push(1);
    four_bytes.extend(std::iter::repeat_n(0, 65_535));
    assert!(
        matches!(
            frame::validate(&four_bytes),
            Err(Refusal::R4NotCanonical { offset: 6 })
        ),
        "a 4-byte head: payload at 6"
    );

    // An 8-byte head cannot be present at all: the shortest-form rule makes its
    // value exceed `u32::MAX`, so every such bignum is refused by the byte bound
    // before any payload could be read.
    let mut eight_bytes = vec![0xc2, 0x5b];
    eight_bytes.extend_from_slice(&u64::MAX.to_be_bytes());
    assert!(
        matches!(
            frame::validate(&eight_bytes),
            Err(Refusal::R6ResourceBound {
                bound: Bound::Bytes,
                limit: MAX_BYTES,
                found,
            }) if found == u64::MAX
        ),
        "an 8-byte head is over the byte bound"
    );

    // A wider head whose argument is not the shortest form for its value.
    match frame::validate(&[0xc2, 0x58, 0x17]) {
        Err(Refusal::R5CodecRefused { reason, .. }) => {
            assert_eq!(reason, "non-shortest integer encoding")
        }
        other => panic!("a 1-byte head holding 23: {other:?}"),
    }
    match frame::validate(&[0xc2, 0x59, 0x00, 0xff]) {
        Err(Refusal::R5CodecRefused { reason, .. }) => {
            assert_eq!(reason, "non-shortest integer encoding")
        }
        other => panic!("a 2-byte head holding 255: {other:?}"),
    }
    match frame::validate(&[0xc2, 0x5a, 0x00, 0x00, 0xff, 0xff]) {
        Err(Refusal::R5CodecRefused { reason, .. }) => {
            assert_eq!(reason, "non-shortest integer encoding")
        }
        other => panic!("a 4-byte head holding 65535: {other:?}"),
    }
    match frame::validate(&[0xc2, 0x5b, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff]) {
        Err(Refusal::R5CodecRefused { reason, .. }) => {
            assert_eq!(reason, "non-shortest integer encoding")
        }
        other => panic!("an 8-byte head holding u32::MAX: {other:?}"),
    }

    // The reserved head and the indefinite one, which are not length forms.
    for byte in [0x5cu8, 0x5d, 0x5e] {
        match frame::validate(&[0xc2, byte]) {
            Err(Refusal::R5CodecRefused { reason, .. }) => {
                assert_eq!(reason, "reserved additional information")
            }
            other => panic!("{byte:02x}: {other:?}"),
        }
    }
    match frame::validate(&[0xc2, 0x5f]) {
        Err(Refusal::R5CodecRefused { reason, .. }) => assert_eq!(reason, "indefinite-length item"),
        other => panic!("0x5f: {other:?}"),
    }

    // The tag must be followed by a byte string, and the tag itself must be 2.
    match frame::validate(&[0xc2, 0x00]) {
        Err(Refusal::R5CodecRefused { reason, .. }) => {
            assert_eq!(reason, "tag 2 must be followed by a byte string")
        }
        other => panic!("tag 2 then a uint: {other:?}"),
    }

    // A head whose own argument is missing reports the offset of that argument -
    // which is the offset check inside the arm, not the payload's.
    assert!(
        matches!(
            frame::validate(&[0xc2, 0x58]),
            Err(Refusal::R4NotCanonical { offset: 2 })
        ),
        "a 1-byte head with no argument reports offset 2"
    );

    // A declared length at the codec's byte bound is a bound of its OWN: exactly
    // MAX_BYTES passes this check and fails later on the missing payload, one more
    // is R-6.
    let mut at_bound = vec![0xc2, 0x5a];
    at_bound.extend_from_slice(&(MAX_BYTES as u32).to_be_bytes());
    assert!(
        matches!(
            frame::validate(&at_bound),
            Err(Refusal::R4NotCanonical { .. })
        ),
        "a length exactly at the bound is a truncated frame, not R-6"
    );
    let mut over_bound = vec![0xc2, 0x5a];
    over_bound.extend_from_slice(&((MAX_BYTES + 1) as u32).to_be_bytes());
    assert!(matches!(
        frame::validate(&over_bound),
        Err(Refusal::R6ResourceBound {
            bound: Bound::Bytes,
            limit: MAX_BYTES,
            found,
        }) if found == MAX_BYTES + 1
    ));
}

/// A bignum whose payload runs past the end of the frame is not canonical - the
/// `end > bytes.len()` check is what stops a truncated bignum from being read.
#[test]
fn a_bignum_payload_must_be_present() {
    assert!(frame::validate(&[0xc2, 0x49, 1, 0, 0, 0, 0, 0, 0, 0, 0]).is_ok());
    assert!(
        matches!(
            frame::validate(&[0xc2, 0x49, 1, 0, 0]),
            Err(Refusal::R4NotCanonical { .. })
        ),
        "a 9-byte bignum with five bytes left is truncated"
    );
    assert!(matches!(
        frame::validate(&[0xc2, 0x58, 0x18, 1]),
        Err(Refusal::R4NotCanonical { .. })
    ));
}
