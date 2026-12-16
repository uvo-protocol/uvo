//! Cross-domain import over a real socket.
//!
//! The in-process prototype hands the [`SourceView`] its state and log by
//! reference. Here the **log travels**: the relayer sends the finality proof
//! and the source's applied transactions over a loopback TCP connection, and
//! the destination **re-executes the log** to rebuild the committed head
//! itself — so the proof verifies only against a head the destination
//! reconstructed, never against bytes the relayer vouches for. A second claim
//! for the same source object is refused as a Duplicate, and a log with the
//! consuming transaction removed rebuilds a head in which the object was never
//! spent, so the import is refused.

use std::thread;

use uvo_execution::{apply, AuthReport};
use uvo_format::{Decode, Encode, Encoder, MapReader};
use uvo_hide::Device;
use uvo_net::{
    CrossDomainRefusal, Destination, FinalityProof, FinalityRule, GuardScope, SourceView,
};
use uvo_state::IdentitySnapshot;
use uvo_state::State;
use uvo_transaction::{Output, SignerRef, Transaction, TxBody};
use uvo_transport::auth::{Authenticator, NodeId};
use uvo_transport::frame;
use uvo_transport::stream::{mutual_handshake, Connection, Listener};
use uvo_types::{AssetClassId, ChainId, DeviceId, DomainId, EntityId, ObjectId, Quantity};
use uvo_value::{derive_object_id, AssetClass};

/// The message the relayer sends: the proof, and the source's applied log.
struct Claim {
    proof: FinalityProof,
    log: Vec<Transaction>,
}

impl Encode for Claim {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(2);
        encoder.uint(1);
        self.proof.encode(encoder);
        encoder.uint(2);
        self.log.encode(encoder);
    }
}

impl Decode for Claim {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, uvo_types::UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut proof = None;
        let mut log = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => proof = Some(FinalityProof::decode(decoder)?),
                2 => log = Some(Vec::<Transaction>::decode(decoder)?),
                _ => return Err(uvo_types::UvoError::Malformed("unknown Claim field")),
            }
        }
        reader.finish()?;
        Ok(Claim {
            proof: proof.ok_or(uvo_types::UvoError::MissingField("Claim.proof"))?,
            log: log.ok_or(uvo_types::UvoError::MissingField("Claim.log"))?,
        })
    }
}

/// The source domain and the world its log builds.
struct Source {
    state: State,
    log: Vec<Transaction>,
    consumed: ObjectId,
}

fn domain_a() -> DomainId {
    DomainId::from_bytes([0x0a; 32])
}

fn domain_b() -> DomainId {
    DomainId::from_bytes([0x0b; 32])
}

fn chain_a() -> ChainId {
    ChainId::from_bytes([0x11; 32])
}

fn issuer() -> EntityId {
    EntityId::from_bytes([1; 32])
}

fn alice() -> EntityId {
    EntityId::from_bytes([2; 32])
}

fn bob() -> EntityId {
    EntityId::from_bytes([3; 32])
}

fn device_of(n: u8) -> DeviceId {
    DeviceId::from_bytes([n.wrapping_add(200); 32])
}

/// Re-execute a log: signature *validity* is the caller's job (the engine's
/// own split), so every declared signer is marked verified, exactly as the
/// simulator's world does.
fn replay(log: &[Transaction], domain: DomainId) -> State {
    let mut state = State::new(domain);
    // The known identities of the source world: the issuer, alice and bob,
    // each with the one device this test trusts for it.
    for index in 1..=3u8 {
        let id = EntityId::from_bytes([index; 32]);
        state.identities.insert(
            id,
            IdentitySnapshot {
                root: uvo_crypto::tagged_hash(b"UVO/1.0 net identity root", &[id.as_bytes()]),
                devices: vec![device_of(index)],
                epoch: 0,
            },
        );
    }
    let class = AssetClass::new("NET", 0, Some(issuer()), domain);
    state.register_asset(class);
    for tx in log {
        let mut auth = AuthReport::new();
        for signer in &tx.signers {
            auth.mark_verified(signer.identity, signer.device);
        }
        state = apply(&state, tx, &auth).expect("the log re-executes");
    }
    state
}

/// Build the source world: an issue to alice, then a transfer that spends it.
fn source_world() -> Source {
    let asset: AssetClassId = AssetClass::derive_id("NET", 0, Some(issuer()), domain_a());
    let issue = Transaction {
        domain: domain_a(),
        chain: chain_a(),
        timestamp: 1,
        nonce: 1,
        body: TxBody::Issue {
            asset,
            to: alice(),
            amount: Quantity::new(1_000),
        },
        signers: vec![SignerRef {
            identity: issuer(),
            device: device_of(1),
        }],
    };
    let object = derive_object_id(asset, Quantity::new(1_000), alice(), issue.id(), 0);
    let consume = Transaction {
        domain: domain_a(),
        chain: chain_a(),
        timestamp: 2,
        nonce: 2,
        body: TxBody::Transfer {
            inputs: vec![object],
            outputs: vec![Output {
                to: bob(),
                amount: Quantity::new(1_000),
            }],
            memo: None,
        },
        signers: vec![SignerRef {
            identity: alice(),
            device: device_of(2),
        }],
    };
    let log = vec![issue, consume];
    let state = replay(&log, domain_a());
    Source {
        state,
        log,
        consumed: object,
    }
}

/// The device a handshake side uses (both sides authenticate; their identities
/// are not this test's subject).
fn device(seed: u8) -> Device {
    Device::from_seed(&[seed; 32]).expect("a device from a fixed seed")
}

fn root_of(device: &Device) -> NodeId {
    NodeId::from_hash(uvo_transport::derive_identity_root(
        &device.verifying().to_bytes(),
    ))
}

/// One destination decision, as a word the relayer can assert on.
fn verdict(result: Result<uvo_net::Credit, CrossDomainRefusal>) -> String {
    match result {
        Ok(_) => "IMPORTED".to_owned(),
        Err(CrossDomainRefusal::Duplicate { .. }) => "DUPLICATE".to_owned(),
        Err(_) => "REFUSED".to_owned(),
    }
}

/// The destination: authenticate, receive one claim, rebuild the head by
/// re-executing the transferred log, then import the proof twice.
fn run_destination(connection: &mut Connection) -> (String, String, usize) {
    let mut authenticator = Authenticator::new();
    let me = device(9);
    let root = root_of(&me);
    mutual_handshake(connection, &mut authenticator, &me, root, false, [3u8; 32])
        .expect("the destination handshake");

    let bytes = connection.recv_bytes().expect("the claim bytes");
    let claim = frame::decode::<Claim>(&bytes).expect("a canonical claim");

    // The destination does NOT trust the relayer's state: the head is the
    // commitment of the state it rebuilt from the transferred log.
    let rebuilt = replay(&claim.log, domain_a());
    let view = SourceView {
        chain: chain_a(),
        rule: FinalityRule::LocalRegistry,
        head: rebuilt.commitment(),
        state: &rebuilt,
        log: &claim.log,
    };
    let mut guard = GuardScope::new();
    let mut destination = Destination::new(domain_b(), &mut guard);
    let first = destination.import(&claim.proof, &view);
    let second = destination.import(&claim.proof, &view);
    let guarded = guard.len();

    let outcome = format!("{}|{}|{guarded}", verdict(first), verdict(second));
    let reply = frame::encode(&outcome);
    connection.send_frame(&reply).expect("the verdict frame");
    let fields: Vec<&str> = outcome.split('|').collect();
    (fields[0].to_owned(), fields[1].to_owned(), guarded)
}

/// Drive one claim across a real connection and return the destination's two
/// decisions plus the guard size.
fn exchange(claim: Claim, seed: u8) -> (String, String, usize) {
    let listener = Listener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let destination = thread::spawn(move || {
        let mut connection = listener.accept().expect("accept");
        connection.set_deadline_ms(10_000).expect("deadline");
        run_destination(&mut connection)
    });

    let mut connection = Connection::connect(&addr).expect("connect");
    connection.set_deadline_ms(10_000).expect("deadline");
    let mut authenticator = Authenticator::new();
    let me = device(seed);
    let root = root_of(&me);
    mutual_handshake(
        &mut connection,
        &mut authenticator,
        &me,
        root,
        true,
        [seed; 32],
    )
    .expect("the relayer handshake");
    connection
        .send_frame(&frame::encode(&claim))
        .expect("the claim");
    let ack = connection.recv_bytes().expect("the verdict bytes");
    let outcome = frame::decode::<String>(&ack).expect("the verdict frame");

    let (first, second, guarded) = destination.join().expect("the destination thread");
    assert_eq!(
        outcome,
        format!("{first}|{second}|{guarded}"),
        "the wire carried the destination's own verdict"
    );
    (first, second, guarded)
}

/// A proof and its log cross a socket, the destination rebuilds the head and
/// imports once; the second claim is refused as a duplicate.
#[test]
fn a_proof_and_its_log_cross_a_socket_and_import_once() {
    let source = source_world();
    let view = SourceView {
        chain: chain_a(),
        rule: FinalityRule::LocalRegistry,
        head: source.state.commitment(),
        state: &source.state,
        log: &source.log,
    };
    let proof = view.prove(source.consumed).expect("the source proves");
    let claim = Claim {
        proof,
        log: source.log.clone(),
    };

    let (first, second, guarded) = exchange(claim, 1);
    assert_eq!(first, "IMPORTED", "the first claim imports");
    assert_eq!(second, "DUPLICATE", "the second claim is a duplicate");
    assert_eq!(guarded, 1, "exactly one credit was written");
}

/// A relayer that ships the proof but strips the consuming transaction out of
/// the log rebuilds a head in which the object was never spent: refused.
#[test]
fn a_log_without_the_consuming_transaction_is_refused() {
    let source = source_world();
    let view = SourceView {
        chain: chain_a(),
        rule: FinalityRule::LocalRegistry,
        head: source.state.commitment(),
        state: &source.state,
        log: &source.log,
    };
    let proof = view.prove(source.consumed).expect("the source proves");
    let truncated = Claim {
        proof,
        log: vec![source.log[0].clone()],
    };

    let (first, second, guarded) = exchange(truncated, 2);
    assert_eq!(
        first, "REFUSED",
        "the truncated log cannot support the proof"
    );
    assert_eq!(
        second, "REFUSED",
        "nothing was written, so nothing is a duplicate"
    );
    assert_eq!(guarded, 0, "the guard stayed empty");
}
