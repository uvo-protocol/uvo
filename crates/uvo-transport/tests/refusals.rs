//! WP-7 Done-means: **one test per row** of the UVO-0008 §3 refusal table
//! (R-1..R-11), each asserting the **exact** [`Refusal`] variant the peer
//! returns — not merely "an error" — plus a positive test per area (a framed
//! message authenticated and accepted, a clean log replayed, a good snapshot
//! committed, two peers agreeing on a commitment) and the two §5 properties
//! (frame equality and message identity).
//!
//! The tests drive the crate's public API through the in-process loopback seam,
//! so no test binds a socket.

use uvo_execution::AuthReport;
use uvo_hide::Device;
use uvo_state::{IdentitySnapshot, State};
use uvo_transaction::{SignerRef, Transaction, TxBody};
use uvo_types::{AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, LockId, Quantity};
use uvo_value::AssetClass;

use uvo_transport::auth::{NodeId, Proof};
use uvo_transport::frame;
use uvo_transport::{
    accept_snapshot, agrees_on, loopback_handshake, replay_log, Peer, PeerDirectory, Refusal,
    SignedDirectory,
};

/// The canonical encoding of the UVO-0008 §4 worked-example transaction (an
/// `Unlock`), 116 bytes.
const UNLOCK_FRAME_HEX: &str = "a6015820010101010101010101010101010101010101010101010101010101010101010102582001010101010101010101010101010101010101010101010101010101010101010300040005a2010602582001010101010101010101010101010101010101010101010101010101010101010680";

/// The `Transaction::id` of the §4 worked example.
const UNLOCK_FRAME_ID: &str = "211e0b6e479a584c280a20eda1dc4b49fdf013cf196874852221e2263e80cbbd";

// --- fixtures -----------------------------------------------------------

fn device(seed: u8) -> Device {
    Device::from_seed(&[seed; 32]).expect("a deterministic device seed")
}

fn peer(seed: u8) -> Peer {
    Peer::new(device(seed), PeerDirectory::new())
}

fn asset_id() -> AssetClassId {
    AssetClass::new(
        "NET",
        0,
        Some(EntityId::from_bytes([1u8; 32])),
        DomainId::from_bytes([1u8; 32]),
    )
    .id
}

fn world() -> State {
    let domain = DomainId::from_bytes([1u8; 32]);
    let mut state = State::new(domain);
    for index in 1..=3u8 {
        state.identities.insert(
            EntityId::from_bytes([index; 32]),
            IdentitySnapshot {
                root: uvo_crypto::tagged_hash(b"UVO/1.0 test identity root", &[&[index; 32]]),
                devices: vec![DeviceId::from_bytes([index.wrapping_add(200); 32])],
                epoch: 0,
            },
        );
    }
    state.register_asset(AssetClass::new(
        "NET",
        0,
        Some(EntityId::from_bytes([1u8; 32])),
        domain,
    ));
    state
}

fn issue_tx() -> Transaction {
    Transaction {
        domain: DomainId::from_bytes([1u8; 32]),
        chain: ChainId::from_bytes([1u8; 32]),
        timestamp: 0,
        nonce: 0,
        body: TxBody::Issue {
            asset: asset_id(),
            to: EntityId::from_bytes([2u8; 32]),
            amount: Quantity::new(100),
        },
        signers: vec![SignerRef {
            identity: EntityId::from_bytes([1u8; 32]),
            device: DeviceId::from_bytes([201u8; 32]),
        }],
    }
}

fn unlock_tx() -> Transaction {
    Transaction {
        domain: DomainId::from_bytes([1u8; 32]),
        chain: ChainId::from_bytes([1u8; 32]),
        timestamp: 0,
        nonce: 0,
        body: TxBody::Unlock {
            lock: LockId::from_bytes([1u8; 32]),
        },
        signers: Vec::new(),
    }
}

fn auth_for(tx: &Transaction) -> AuthReport {
    let mut report = AuthReport::new();
    for signer in &tx.signers {
        report.mark_verified(signer.identity, signer.device);
    }
    report
}

// --- §5 properties ------------------------------------------------------

#[test]
fn the_bytes_a_message_hashes_equal_the_bytes_it_sends() {
    let tx = unlock_tx();
    let sent = frame::encode(&tx);
    let hashed = uvo_format::to_canonical(&tx);
    assert_eq!(sent.as_bytes(), hashed.as_slice());
    assert_eq!(
        uvo_crypto::sha256(sent.as_bytes()).to_hex(),
        tx.id().to_hex()
    );
}

#[test]
fn the_worked_example_frame_and_id_match_the_specification() {
    let tx = unlock_tx();
    assert_eq!(
        frame::encode(&tx).as_bytes(),
        hex::decode(UNLOCK_FRAME_HEX).unwrap()
    );
    assert_eq!(tx.id().to_hex(), UNLOCK_FRAME_ID);
    assert_eq!(
        frame::decode::<Transaction>(&hex::decode(UNLOCK_FRAME_HEX).unwrap()).unwrap(),
        tx
    );
}

// --- R-1 .. R-11 --------------------------------------------------------

#[test]
fn r1_a_message_from_an_unauthenticated_peer_is_refused() {
    let mut peer = peer(1);
    let message = peer.send_application(&unlock_tx());
    let refusal = peer.receive_application(message.as_bytes()).unwrap_err();
    assert!(matches!(refusal, Refusal::R1Unauthenticated { .. }));
    assert_eq!(refusal.row(), "R-1");
}

#[test]
fn r2_a_half_suite_proof_is_refused() {
    let mut verifier = peer(1);
    let responder = peer(2);
    let challenge = verifier.issue_challenge([1u8; 32]);
    let mut response = responder.respond(&challenge);
    response.proof = Proof::Ed25519Only(vec![0u8; 64]);
    let refusal = verifier.verify_response(&response).unwrap_err();
    assert!(matches!(refusal, Refusal::R2OneHalfSuite { .. }));
    assert_eq!(refusal.row(), "R-2");
}

#[test]
fn r3_a_replayed_challenge_is_refused() {
    let mut verifier = peer(1);
    let responder = peer(2);
    let challenge = verifier.issue_challenge([1u8; 32]);
    let response = responder.respond(&challenge);
    verifier
        .verify_response(&response)
        .expect("the first authentication succeeds");
    let refusal = verifier.verify_response(&response).unwrap_err();
    assert!(matches!(refusal, Refusal::R3ReplayedChallenge { .. }));
    assert_eq!(refusal.row(), "R-3");
}

#[test]
fn r4_a_mutated_frame_is_not_canonical() {
    // Flip the leading map header 0xa6 -> 0xa7: the frame now claims seven pairs
    // where six follow.
    let mut mutated = UNLOCK_FRAME_HEX.to_owned();
    mutated.replace_range(0..2, "a7");
    let refusal = frame::decode::<Transaction>(&hex::decode(mutated).unwrap()).unwrap_err();
    assert!(matches!(refusal, Refusal::R4NotCanonical { .. }));
    assert_eq!(refusal.row(), "R-4");
}

#[test]
fn r5_a_non_shortest_integer_is_refused() {
    // 0x1800 encodes 24 with a one-byte argument: non-canonical.
    let refusal = frame::decode::<Transaction>(&[0x18, 0x00]).unwrap_err();
    assert!(matches!(refusal, Refusal::R5CodecRefused { .. }));
    assert_eq!(refusal.row(), "R-5");
}

#[test]
fn r5_an_indefinite_length_item_is_refused() {
    let refusal = frame::decode::<Transaction>(&[0x9f, 0xff]).unwrap_err();
    assert!(matches!(refusal, Refusal::R5CodecRefused { .. }));
    assert_eq!(refusal.row(), "R-5");
}

#[test]
fn r5_a_float_is_refused() {
    let refusal = frame::decode::<Transaction>(&[0xf9, 0x3c, 0x00]).unwrap_err();
    assert!(matches!(refusal, Refusal::R5CodecRefused { .. }));
    assert_eq!(refusal.row(), "R-5");
}

#[test]
fn r5_a_forbidden_tag_is_refused() {
    // 0xc3 is tag 3 (a negative bignum), which is not in the UVO profile.
    let refusal = frame::decode::<Transaction>(&[0xc3, 0x40]).unwrap_err();
    assert!(matches!(refusal, Refusal::R5CodecRefused { .. }));
    assert_eq!(refusal.row(), "R-5");
}

#[test]
fn r5_unsorted_map_keys_are_refused() {
    // a2 02 00 01 00 : a map whose keys descend (2 then 1).
    let refusal = frame::decode::<Transaction>(&hex::decode("a202000100").unwrap()).unwrap_err();
    assert!(matches!(refusal, Refusal::R5CodecRefused { .. }));
    assert_eq!(refusal.row(), "R-5");
}

#[test]
fn r6_a_declared_length_over_max_bytes_is_refused() {
    // 5a 00200000 : a byte string declaring 2_097_152 bytes, over MAX_BYTES.
    let refusal = frame::decode::<Transaction>(&hex::decode("5a00200000").unwrap()).unwrap_err();
    assert!(matches!(
        refusal,
        Refusal::R6ResourceBound {
            bound: uvo_transport::Bound::Bytes,
            ..
        }
    ));
    assert_eq!(refusal.row(), "R-6");
}

#[test]
fn r6_an_item_count_over_max_items_is_refused() {
    // 9a 00020000 : an array declaring 131_072 items, over MAX_ITEMS.
    let refusal = frame::decode::<Transaction>(&hex::decode("9a00020000").unwrap()).unwrap_err();
    assert!(matches!(
        refusal,
        Refusal::R6ResourceBound {
            bound: uvo_transport::Bound::Items,
            ..
        }
    ));
    assert_eq!(refusal.row(), "R-6");
}

#[test]
fn r6_nesting_over_the_depth_bound_is_refused() {
    let mut bytes = vec![0x81u8; 65];
    bytes.push(0x00);
    let refusal = frame::decode::<Transaction>(&bytes).unwrap_err();
    assert!(matches!(
        refusal,
        Refusal::R6ResourceBound {
            bound: uvo_transport::Bound::Depth,
            ..
        }
    ));
    assert_eq!(refusal.row(), "R-6");
}

#[test]
fn r7_a_frame_with_two_top_level_values_is_refused() {
    // a0 a0 : two empty maps in one frame.
    let refusal = frame::decode::<Transaction>(&hex::decode("a0a0").unwrap()).unwrap_err();
    assert!(matches!(refusal, Refusal::R7MultiValueFrame { .. }));
    assert_eq!(refusal.row(), "R-7");
}

#[test]
fn r8_a_replayed_transaction_is_refused() {
    let state = world();
    let tx = issue_tx();
    let applied = replay_log(&state, std::slice::from_ref(&tx), |tx| Ok(auth_for(tx)))
        .expect("the log replays");
    let refusal =
        replay_log(&applied, std::slice::from_ref(&tx), |tx| Ok(auth_for(tx))).unwrap_err();
    assert!(matches!(refusal, Refusal::R8ReplayedTransaction { .. }));
    assert_eq!(refusal.row(), "R-8");
}

#[test]
fn r9_a_snapshot_commitment_mismatch_is_refused() {
    let state = world();
    let refusal = accept_snapshot(&state.to_bytes(), Hash32::ZERO).unwrap_err();
    assert!(matches!(
        refusal,
        Refusal::R9SnapshotCommitmentMismatch { .. }
    ));
    assert_eq!(refusal.row(), "R-9");
}

#[test]
fn r10_a_transaction_from_another_domain_is_refused() {
    let state = world();
    let mut tx = issue_tx();
    tx.domain = DomainId::from_bytes([2u8; 32]);
    let refusal = replay_log(&state, std::slice::from_ref(&tx), |tx| Ok(auth_for(tx))).unwrap_err();
    assert!(matches!(refusal, Refusal::R10ForeignDomain { .. }));
    assert_eq!(refusal.row(), "R-10");
}

#[test]
fn r11_a_claimed_root_that_does_not_match_the_device_key_is_refused() {
    let mut verifier = peer(1);
    let responder = peer(2);
    let challenge = verifier.issue_challenge([1u8; 32]);
    let mut response = responder.respond(&challenge);
    response.identity.root = NodeId::from_bytes([0u8; 32]);
    let refusal = verifier.verify_response(&response).unwrap_err();
    assert!(matches!(refusal, Refusal::R11IdentityRootMismatch { .. }));
    assert_eq!(refusal.row(), "R-11");
}

// --- positives ----------------------------------------------------------

#[test]
fn a_framed_message_is_authenticated_and_accepted() {
    let mut alice = peer(1);
    let mut bob = peer(2);
    loopback_handshake(&mut alice, &mut bob, [1u8; 32], [2u8; 32]).expect("the handshake succeeds");
    assert!(alice.is_authenticated());
    assert!(bob.is_authenticated());
    assert_eq!(alice.authenticated_peer(), Some(bob.id()));
    let tx = unlock_tx();
    let message = bob.send_application(&tx).into_bytes();
    assert_eq!(alice.receive_application(&message).unwrap(), tx);
}

#[test]
fn a_clean_log_replays_and_reaches_a_new_state() {
    let state = world();
    let tx = issue_tx();
    let applied = replay_log(&state, std::slice::from_ref(&tx), |tx| Ok(auth_for(tx)))
        .expect("the clean log replays");
    assert!(applied.applied.contains(&tx.id()));
    assert_ne!(state.commitment(), applied.commitment());
}

#[test]
fn a_snapshot_whose_commitment_is_trusted_commits() {
    let applied = replay_log(&world(), std::slice::from_ref(&issue_tx()), |tx| {
        Ok(auth_for(tx))
    })
    .expect("the clean log replays");
    let snapshot = applied.to_bytes();
    assert_eq!(
        accept_snapshot(&snapshot, applied.commitment()).unwrap(),
        applied
    );
}

#[test]
fn two_peers_reach_the_same_commitment() {
    let state = world();
    let tx = issue_tx();
    let first = replay_log(&state, std::slice::from_ref(&tx), |tx| Ok(auth_for(tx))).unwrap();
    let second = replay_log(&state, std::slice::from_ref(&tx), |tx| Ok(auth_for(tx))).unwrap();
    assert!(agrees_on(&first, &second));
}

#[test]
fn a_signed_directory_verifies_and_a_tampered_one_does_not() {
    let authority = device(9);
    let mut directory = PeerDirectory::new();
    directory.insert(NodeId::from_bytes([1u8; 32]), vec![1, 2, 3]);
    directory.insert(NodeId::from_bytes([2u8; 32]), vec![4, 5, 6]);
    let signed = SignedDirectory::sign(directory.clone(), &authority);
    assert!(signed.verify(&authority.verifying().to_bytes()));
    let mut tampered = signed.clone();
    tampered
        .directory
        .insert(NodeId::from_bytes([3u8; 32]), vec![7]);
    assert!(!tampered.verify(&authority.verifying().to_bytes()));
}
