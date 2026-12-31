//! Joining a world: one-hop signed discovery and synchronisation over the wire.
//!
//! [`crate::wire`] runs a world whose member list every node is **handed**. This
//! module is the other half of UVO-0008's discovery family: a node that holds
//! only its own key material, one **bootstrap address** and the bootstrap's
//! pinned identity learns the rest — where the members are and who they are —
//! from a signed directory, and then rebuilds the world's state by fetching and
//! replaying the round log (NR-13..NR-16 over a real socket).
//!
//! ## The two exchanges, both over the transport's frames
//!
//! 1. **Discovery.** The joiner asks for the directory and verifies it in steps
//!    that never trust the wire: the bootstrap authenticates with the pinned
//!    identity's challenge-response (so it proves possession of the key that
//!    hashes to the pinned root), its directory entry must satisfy the same
//!    root binding (R-11: `derive_identity_root(device_key)` must equal the
//!    authenticated root), and the directory's signature must verify under that
//!    entry's key. Only then are the other members' identities and addresses
//!    believed.
//! 2. **Synchronisation.** The joiner asks for the round log, replays it from
//!    genesis through `uvo_transport::sync::replay_log` (each transaction
//!    re-checked: domain, replay, the caller's auth report, then
//!    `uvo_execution::apply`), and compares the commitment it **computed** with
//!    the head the bootstrap declared. A mismatch is refused — the joiner never
//!    accepts a head on trust.
//!
//! ## What this anchor is, and is not (stated, not implied)
//!
//! The trust anchor is **one hop**: the bootstrap, pinned by address and
//! identity out of band. A bootstrap can lie about *other* members (that is the
//! eclipse surface UVO-0008 §10 names, and it is why the directory is signed
//! and permissioned rather than open); what it cannot do is forge a directory
//! not signed by its own pinned key, or present a state whose commitment does
//! not recompute from the log the joiner replays itself. There is no DHT, no
//! multi-hop gossip and no address rewriting protection beyond TLS-less TCP —
//! this is a permissioned, one-hop directory, the family UVO-0008 §10 allows.

use std::thread;

use uvo_crypto::{Signature, SignatureVerifier, SUITE_HYBRID_ED25519_ML_DSA_65};
use uvo_format::{to_canonical, Decode, Encode, Encoder, MapReader};
use uvo_hide::{DeviceSigner, HybridVerifier};
use uvo_state::State;
use uvo_transaction::Transaction;
use uvo_transport::auth::{AuthenticatedPeer, Authenticator, NodeId as AuthId};
use uvo_transport::derive_identity_root;
use uvo_transport::frame;
use uvo_transport::stream::{mutual_handshake, Connection, HandshakeError, LinkError, Listener};
use uvo_transport::sync::replay_log;
use uvo_types::{Hash32, UvoError};

use crate::sim::fixture::auth_for;
use crate::wire::{Member, WirePlan};

/// Domain separation for the signed join world.
pub const JOIN_CONTEXT: &[u8] = b"UVO/1.0 net join world";

/// What the join layer can fail with.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum JoinError {
    /// The byte stream failed.
    Link(LinkError),
    /// A handshake failed.
    Handshake(HandshakeError),
    /// The join protocol refused: a pinned identity that does not match, a
    /// directory whose anchor checks fail, a log that does not recompute the
    /// declared head, or a malformed exchange.
    Refused(&'static str),
    /// A typed transport refusal: the canonical scanner refused a frame, or the
    /// synchronisation core refused the log (NR-13..NR-16).
    Refusal(uvo_transport::Refusal),
}

impl From<LinkError> for JoinError {
    fn from(error: LinkError) -> Self {
        JoinError::Link(error)
    }
}

impl From<HandshakeError> for JoinError {
    fn from(error: HandshakeError) -> Self {
        JoinError::Handshake(error)
    }
}

impl From<uvo_transport::Refusal> for JoinError {
    fn from(error: uvo_transport::Refusal) -> Self {
        JoinError::Refusal(error)
    }
}

impl core::fmt::Display for JoinError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            JoinError::Link(error) => write!(f, "the link failed: {error}"),
            JoinError::Handshake(error) => write!(f, "the handshake failed: {error}"),
            JoinError::Refused(reason) => write!(f, "the join was refused: {reason}"),
            JoinError::Refusal(refusal) => write!(f, "the transport refused: {refusal}"),
        }
    }
}

impl std::error::Error for JoinError {}

/// One member of the published world: **who** it is, how to check that, and
/// **where** it listens.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct JoinMember {
    /// The member's handshake identity root (the id the NR-5 exchange proves).
    pub auth_root: AuthId,
    /// The verifying key that root must derive from (R-11).
    pub device_key: Vec<u8>,
    /// The address where the member listens.
    pub addr: String,
}

impl Encode for JoinMember {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(3);
        encoder.uint(1);
        self.auth_root.encode(encoder);
        encoder.uint(2);
        encoder.bytes(&self.device_key);
        encoder.uint(3);
        encoder.text(&self.addr);
    }
}

impl Decode for JoinMember {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut auth_root = None;
        let mut device_key = None;
        let mut addr = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => auth_root = Some(AuthId::decode(decoder)?),
                2 => device_key = Some(decoder.bytes()?.to_vec()),
                3 => addr = Some(decoder.text()?.to_owned()),
                _ => return Err(UvoError::Malformed("unknown JoinMember field")),
            }
        }
        reader.finish()?;
        Ok(JoinMember {
            auth_root: auth_root.ok_or(UvoError::MissingField("JoinMember.auth_root"))?,
            device_key: device_key.ok_or(UvoError::MissingField("JoinMember.device_key"))?,
            addr: addr.ok_or(UvoError::MissingField("JoinMember.addr"))?,
        })
    }
}

/// The world a bootstrap publishes: every member's identity, key and address.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct JoinWorld {
    /// The members, in the order the bootstrap lists them.
    pub members: Vec<JoinMember>,
}

impl JoinWorld {
    /// The member with the given identity root, if the world names it.
    pub fn member(&self, root: &AuthId) -> Option<&JoinMember> {
        self.members.iter().find(|member| member.auth_root == *root)
    }

    /// The identity roots, in world order.
    pub fn roots(&self) -> Vec<AuthId> {
        self.members.iter().map(|member| member.auth_root).collect()
    }
}

impl Encode for JoinWorld {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.array(self.members.len() as u64);
        for member in &self.members {
            member.encode(encoder);
        }
    }
}

impl Decode for JoinWorld {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.array()?;
        let mut members = Vec::with_capacity(len as usize);
        for _ in 0..len {
            members.push(JoinMember::decode(decoder)?);
        }
        Ok(JoinWorld { members })
    }
}

/// A [`JoinWorld`] with a signature over its canonical bytes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SignedJoinWorld {
    /// The world that was signed.
    pub world: JoinWorld,
    /// The signature over `to_canonical(&world)` under [`JOIN_CONTEXT`].
    pub signature: Signature,
}

impl SignedJoinWorld {
    /// Publish a world: sign it with the bootstrap's device.
    pub fn publish(world: JoinWorld, signer: &dyn DeviceSigner) -> SignedJoinWorld {
        let bytes = to_canonical(&world);
        let signature = signer.sign(JOIN_CONTEXT, &bytes);
        SignedJoinWorld { world, signature }
    }

    /// True when the signature verifies under `trusted_key` and is the hybrid
    /// suite. A false result means the world must not be trusted.
    pub fn verify(&self, trusted_key: &[u8]) -> bool {
        if self.signature.algorithm != SUITE_HYBRID_ED25519_ML_DSA_65 {
            return false;
        }
        HybridVerifier
            .verify(
                JOIN_CONTEXT,
                &to_canonical(&self.world),
                trusted_key,
                &self.signature.bytes,
            )
            .is_ok()
    }
}

/// The two exchanges, as one frame type.
#[derive(Clone, PartialEq, Eq, Debug)]
enum JoinFrame {
    DirectoryRequest,
    DirectoryReply(SignedJoinWorld),
    LogRequest,
    LogReply {
        head: Hash32,
        height: u64,
        rounds: Vec<Vec<Transaction>>,
    },
}

impl Encode for JoinFrame {
    fn encode(&self, encoder: &mut Encoder) {
        match self {
            // A request is one field: its kind.
            JoinFrame::DirectoryRequest => {
                encoder.map(1);
                encoder.uint(1);
                encoder.uint(0);
            }
            JoinFrame::LogRequest => {
                encoder.map(1);
                encoder.uint(1);
                encoder.uint(2);
            }
            // An answer is the kind plus its value.
            JoinFrame::DirectoryReply(world) => {
                encoder.map(2);
                encoder.uint(1);
                encoder.uint(1);
                encoder.uint(2);
                world.encode(encoder);
            }
            JoinFrame::LogReply {
                head,
                height,
                rounds,
            } => {
                encoder.map(2);
                encoder.uint(1);
                encoder.uint(3);
                encoder.uint(2);
                encoder.map(3);
                encoder.uint(1);
                head.encode(encoder);
                encoder.uint(2);
                encoder.uint(*height);
                encoder.uint(3);
                rounds.encode(encoder);
            }
        }
    }
}

impl Decode for JoinFrame {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut kind: Option<u64> = None;
        let mut answer: Option<JoinFrame> = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => kind = Some(decoder.uint()?),
                2 => {
                    let kind = kind.ok_or(UvoError::MissingField("JoinFrame.kind"))?;
                    answer = Some(match kind {
                        1 => JoinFrame::DirectoryReply(SignedJoinWorld::decode(decoder)?),
                        3 => {
                            let len = decoder.map()?;
                            let mut inner = MapReader::begin(decoder, len)?;
                            let mut head = None;
                            let mut height = None;
                            let mut rounds = None;
                            while let Some(field) = inner.key(decoder)? {
                                match field {
                                    1 => head = Some(Hash32::decode(decoder)?),
                                    2 => height = Some(decoder.uint()?),
                                    3 => rounds = Some(Vec::<Vec<Transaction>>::decode(decoder)?),
                                    _ => {
                                        return Err(UvoError::Malformed(
                                            "unknown JoinFrame log field",
                                        ))
                                    }
                                }
                            }
                            inner.finish()?;
                            JoinFrame::LogReply {
                                head: head.ok_or(UvoError::MissingField("LogReply.head"))?,
                                height: height.ok_or(UvoError::MissingField("LogReply.height"))?,
                                rounds: rounds.ok_or(UvoError::MissingField("LogReply.rounds"))?,
                            }
                        }
                        _ => return Err(UvoError::Malformed("an answer for a request kind")),
                    });
                }
                _ => return Err(UvoError::Malformed("unknown JoinFrame field")),
            }
        }
        reader.finish()?;
        if let Some(answer) = answer {
            return Ok(answer);
        }
        // A request carries no value field: its kind IS the frame.
        match kind {
            Some(0) => Ok(JoinFrame::DirectoryRequest),
            Some(2) => Ok(JoinFrame::LogRequest),
            Some(_) => Err(UvoError::Malformed("an answer kind without its value")),
            None => Err(UvoError::MissingField("JoinFrame.kind")),
        }
    }
}

impl Encode for SignedJoinWorld {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(2);
        encoder.uint(1);
        self.world.encode(encoder);
        encoder.uint(2);
        self.signature.encode(encoder);
    }
}

impl Decode for SignedJoinWorld {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut world = None;
        let mut signature = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => world = Some(JoinWorld::decode(decoder)?),
                2 => signature = Some(Signature::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown SignedJoinWorld field")),
            }
        }
        reader.finish()?;
        Ok(SignedJoinWorld {
            world: world.ok_or(UvoError::MissingField("SignedJoinWorld.world"))?,
            signature: signature.ok_or(UvoError::MissingField("SignedJoinWorld.signature"))?,
        })
    }
}

/// What a bootstrap serves.
pub struct JoinService<'a> {
    /// The listener the bootstrap answers on.
    pub listener: Listener,
    /// The world, as the bootstrap's own node knows it (index → member).
    pub members: &'a [Member],
    /// The address of each member, in the same order (the world it publishes).
    pub addrs: &'a [String],
    /// Which member is serving (its device signs the world and the handshake).
    pub index: usize,
    /// The head the bootstrap declares with the log.
    pub head: Hash32,
    /// The height that head stands at.
    pub height: u64,
    /// The rounds the bootstrap applied, in order.
    pub rounds: &'a [Vec<Transaction>],
    /// How many connections to serve before returning.
    pub accepts: usize,
    /// Per-message deadline in milliseconds (the liveness bound).
    pub deadline_ms: u64,
    /// A nonce for the serving side of each handshake, one per connection.
    pub nonces: &'a [[u8; 32]],
}

/// Serve join requests: one connection per accept, `accepts` in total.
///
/// Each connection: the NR-5 handshake as the acceptor, then one request and
/// its reply. A peer that authenticates as an identity the world does not name
/// is refused before any answer, and a request that is not a request is refused
/// with [`JoinError::Refused`].
pub fn serve_join(service: &JoinService<'_>) -> Result<usize, JoinError> {
    if service.nonces.len() < service.accepts {
        return Err(JoinError::Refused(
            "the service needs one nonce per accepted connection",
        ));
    }
    let me = service
        .members
        .get(service.index)
        .ok_or(JoinError::Refused("the serving index is outside the world"))?;
    if service.addrs.len() != service.members.len() {
        return Err(JoinError::Refused(
            "the service's address list does not match its world",
        ));
    }
    // The world names the addresses the bootstrap's own configuration holds —
    // they are handed in, never guessed.
    let world = world_of(service.members, service.addrs);
    let signed = SignedJoinWorld::publish(world, &me.device());

    let mut served = 0usize;
    for nonce in service.nonces.iter().take(service.accepts) {
        let mut connection = service.listener.accept()?;
        connection.set_deadline_ms(service.deadline_ms)?;
        let mut authenticator = Authenticator::new();
        let peer: AuthenticatedPeer = mutual_handshake(
            &mut connection,
            &mut authenticator,
            &me.device(),
            me.auth_id,
            false,
            *nonce,
        )?;
        if service
            .members
            .iter()
            .position(|member| member.auth_id == peer.id)
            .is_none()
        {
            return Err(JoinError::Refused("the peer is not a member of this world"));
        }
        // Answer request after request on the same connection, until the peer
        // closes or its deadline expires: a joiner asks for the directory and
        // then for the log, in that order, over one link.
        loop {
            let request = match recv_frame(&mut connection) {
                Ok(request) => request,
                Err(JoinError::Link(LinkError::Closed | LinkError::Timeout)) => break,
                Err(error) => return Err(error),
            };
            let reply = match request {
                JoinFrame::DirectoryRequest => JoinFrame::DirectoryReply(signed.clone()),
                JoinFrame::LogRequest => JoinFrame::LogReply {
                    head: service.head,
                    height: service.height,
                    rounds: service.rounds.to_vec(),
                },
                _ => {
                    return Err(JoinError::Refused(
                        "a joined peer sent an answer, not a request",
                    ))
                }
            };
            send_frame(&mut connection, &reply)?;
        }
        served += 1;
    }
    Ok(served)
}

/// Serve the join requests in a thread — the shape the tests use.
///
/// The thread owns the listener and returns the number of connections it
/// served, so a caller can join the handle and see the count.
#[allow(clippy::too_many_arguments)]
pub fn serve_join_in_thread(
    listener: Listener,
    members: Vec<Member>,
    addrs: Vec<String>,
    index: usize,
    head: Hash32,
    height: u64,
    rounds: Vec<Vec<Transaction>>,
    accepts: usize,
    deadline_ms: u64,
    nonces: Vec<[u8; 32]>,
) -> thread::JoinHandle<Result<usize, JoinError>> {
    thread::spawn(move || {
        let service = JoinService {
            listener,
            members: &members,
            addrs: &addrs,
            index,
            head,
            height,
            rounds: &rounds,
            accepts,
            deadline_ms,
            nonces: &nonces,
        };
        serve_join(&service)
    })
}

/// What a joiner learned and rebuilt.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Joined {
    /// The world the bootstrap published, verified against its pinned key.
    pub world: JoinWorld,
    /// The head the bootstrap declared alongside the log.
    pub declared_head: Hash32,
    /// The height the bootstrap declared for that head.
    pub height: u64,
    /// The commitment the joiner **computed** by replaying the log — equal to
    /// `declared_head` or the join was refused.
    pub state: Hash32,
}

/// Join a world through a pinned bootstrap: discover, then synchronise.
///
/// The joiner holds its own key material, the bootstrap's address and the
/// bootstrap's expected identity root. It returns only after the world's
/// signature verifies against the bootstrap's key **and** the replay of the
/// fetched log recomputes the declared head.
pub fn join(
    plan: &WirePlan,
    me: &Member,
    bootstrap_addr: &str,
    bootstrap_root: AuthId,
    nonce: [u8; 32],
    deadline_ms: u64,
) -> Result<Joined, JoinError> {
    let mut connection = Connection::connect(bootstrap_addr)?;
    connection.set_deadline_ms(deadline_ms)?;
    let mut authenticator = Authenticator::new();
    let peer = mutual_handshake(
        &mut connection,
        &mut authenticator,
        &me.device(),
        me.auth_id,
        true,
        nonce,
    )?;
    if peer.id != bootstrap_root {
        return Err(JoinError::Refused(
            "the peer is not the pinned bootstrap identity",
        ));
    }

    send_frame(&mut connection, &JoinFrame::DirectoryRequest)?;
    let JoinFrame::DirectoryReply(signed) = recv_frame(&mut connection)? else {
        return Err(JoinError::Refused(
            "the bootstrap did not answer the directory request",
        ));
    };
    verify_world_anchor(&signed, bootstrap_root)?;

    send_frame(&mut connection, &JoinFrame::LogRequest)?;
    let JoinFrame::LogReply {
        head,
        height,
        rounds,
    } = recv_frame(&mut connection)?
    else {
        return Err(JoinError::Refused(
            "the bootstrap did not answer the log request",
        ));
    };

    // Replay the log from genesis, re-checking every transaction, and compare
    // the commitment this side COMPUTED with the declared head.
    let genesis =
        crate::sim::fixture::initial_state(crate::sim::fixture::world_domain(), plan.nodes + 2);
    let log: Vec<Transaction> = rounds.iter().flatten().cloned().collect();
    // `replay_log` re-checks the domain, the applied set and the auth report of
    // every transaction before applying it; the prototype marks a transaction's
    // declared signers verified, exactly as the simulator's world does.
    let replayed: State = replay_log(&genesis, &log, |tx| Ok(auth_for(std::slice::from_ref(tx))))
        .map_err(JoinError::Refusal)?;
    let computed = replayed.commitment();
    if computed != head {
        return Err(JoinError::Refused(
            "the replayed log does not recompute the declared head",
        ));
    }

    Ok(Joined {
        world: signed.world,
        declared_head: head,
        height,
        state: computed,
    })
}

fn send_frame(connection: &mut Connection, frame_value: &JoinFrame) -> Result<(), JoinError> {
    let encoded = frame::encode(frame_value);
    connection.send_frame(&encoded)?;
    Ok(())
}

fn recv_frame(connection: &mut Connection) -> Result<JoinFrame, JoinError> {
    let bytes = connection.recv_bytes()?;
    Ok(frame::decode::<JoinFrame>(&bytes)?)
}

/// The anchor checks a joiner performs on a published world, in order.
///
/// The world must name the pinned bootstrap; the key it names for it must
/// derive that identity (R-11, the same binding the NR-5 handshake proves); and
/// the signature must verify under that key. Only then is the world believed -
/// and even then, only the bootstrap's word is being taken about *other*
/// members, which is the one-hop trust this module documents.
pub(crate) fn verify_world_anchor(
    signed: &SignedJoinWorld,
    bootstrap_root: AuthId,
) -> Result<(), JoinError> {
    let anchor = signed
        .world
        .member(&bootstrap_root)
        .ok_or(JoinError::Refused("the world does not name the bootstrap"))?;
    let derived = AuthId::from_hash(derive_identity_root(&anchor.device_key));
    if derived != bootstrap_root {
        return Err(JoinError::Refused(
            "the bootstrap's key does not derive the pinned identity",
        ));
    }
    if !signed.verify(&anchor.device_key) {
        return Err(JoinError::Refused("the world's signature does not verify"));
    }
    Ok(())
}

/// A helper for tests and callers: the world a member list implies, with the
/// addresses the caller supplies (one per member, in member order).
pub fn world_of(members: &[Member], addrs: &[String]) -> JoinWorld {
    JoinWorld {
        members: members
            .iter()
            .zip(addrs.iter())
            .map(|(member, addr)| JoinMember {
                auth_root: member.auth_id,
                device_key: member.key.clone(),
                addr: addr.clone(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(seed: u8) -> Member {
        Member::from_seed([seed; 32])
    }

    fn addrs(n: usize) -> Vec<String> {
        (0..n)
            .map(|index| format!("127.0.0.1:9{index}00"))
            .collect()
    }

    fn rounds() -> Vec<Vec<Transaction>> {
        // Two concrete rounds; the content does not matter for the frame
        // round-trip, only that both are carried and stay distinct.
        let plan = WirePlan::honest(7, 4, 1, 100);
        crate::wire::plan_rounds(&plan)
    }

    #[test]
    fn every_join_frame_round_trips_through_the_canonical_frame() {
        let members = vec![member(1), member(2)];
        let world = world_of(&members, &addrs(2));
        let signed = SignedJoinWorld::publish(world, &members[0].device());
        let frames = [
            JoinFrame::DirectoryRequest,
            JoinFrame::LogRequest,
            JoinFrame::DirectoryReply(signed),
            JoinFrame::LogReply {
                head: Hash32::from_bytes([9; 32]),
                height: 3,
                rounds: rounds(),
            },
        ];
        for frame_value in frames {
            let encoded = frame::encode(&frame_value);
            let decoded =
                frame::decode::<JoinFrame>(encoded.as_bytes()).expect("a canonical frame");
            assert_eq!(decoded, frame_value, "one frame, one round trip");
        }
    }

    #[test]
    fn a_world_round_trips_and_names_its_members() {
        let members = vec![member(1), member(2)];
        let world = world_of(&members, &addrs(2));
        let decoded = uvo_format::from_canonical::<JoinWorld>(&to_canonical(&world))
            .expect("a canonical world");
        assert_eq!(decoded, world);
        assert_eq!(
            decoded.roots(),
            vec![members[0].auth_id, members[1].auth_id]
        );
        assert!(decoded.member(&members[1].auth_id).is_some());
        assert!(decoded.member(&member(9).auth_id).is_none());
    }

    #[test]
    fn the_anchor_checks_pass_for_the_bootstrap_and_fail_for_everything_else() {
        let members = vec![member(1), member(2), member(3)];
        let world = world_of(&members, &addrs(3));
        let honest = SignedJoinWorld::publish(world.clone(), &members[0].device());
        assert!(verify_world_anchor(&honest, members[0].auth_id).is_ok());

        // Signed by somebody who is not the claimed bootstrap.
        let forged = SignedJoinWorld::publish(world.clone(), &members[1].device());
        assert!(matches!(
            verify_world_anchor(&forged, members[0].auth_id),
            Err(JoinError::Refused("the world's signature does not verify"))
        ));

        // A world that does not name the pinned identity at all.
        let elsewhere = world_of(&members[1..], &addrs(2));
        let elsewhere = SignedJoinWorld::publish(elsewhere, &members[1].device());
        assert!(matches!(
            verify_world_anchor(&elsewhere, members[0].auth_id),
            Err(JoinError::Refused("the world does not name the bootstrap"))
        ));

        // A world that names the identity but with a key that does not derive
        // it (R-11): the binding, not the signature, is what refuses.
        let mut confused = world.clone();
        confused.members[0].device_key = members[1].key.clone();
        let confused = SignedJoinWorld::publish(confused, &members[1].device());
        assert!(matches!(
            verify_world_anchor(&confused, members[0].auth_id),
            Err(JoinError::Refused(
                "the bootstrap's key does not derive the pinned identity"
            ))
        ));
    }

    #[test]
    fn every_refusal_reads_like_a_sentence() {
        let refusals = [
            JoinError::Refused("the directory was empty"),
            JoinError::Link(LinkError::Closed),
            JoinError::Link(LinkError::Timeout),
            JoinError::Refusal(uvo_transport::Refusal::R4NotCanonical { offset: 3 }),
        ];
        for refusal in refusals {
            let text = refusal.to_string();
            assert!(!text.is_empty(), "a refusal with no message");
            assert!(
                text.contains("failed") || text.contains("refused"),
                "a refusal that does not say what happened: {text}"
            );
        }
    }

    /// The service needs one nonce per accepted connection: asking for more
    /// connections than there are nonces is refused before any socket is
    /// touched.
    ///
    /// The service is built inside a detached worker and the verdict is taken
    /// with a bound, because the property under test is "the call returns at
    /// once, without touching a socket": a variant that lets the call through
    /// blocks in `accept()` instead of refusing, and a test that simply waited
    /// for the return would record that as a timeout rather than as a failure.
    #[test]
    fn a_service_with_fewer_nonces_than_connections_is_refused() {
        let (sender, verdict) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let members = vec![member(1), member(2)];
            let addrs = addrs(2);
            let listener = uvo_transport::Listener::bind("127.0.0.1:0").expect("bind");
            let nonces = [[7u8; 32]];
            let service = JoinService {
                listener,
                members: &members,
                addrs: &addrs,
                index: 0,
                head: Hash32::from_bytes([1; 32]),
                height: 1,
                rounds: &[],
                accepts: 2,
                deadline_ms: 1_000,
                nonces: &nonces,
            };
            let _ = sender.send(serve_join(&service));
        });
        match verdict.recv_timeout(std::time::Duration::from_secs(5)) {
            Ok(Err(JoinError::Refused("the service needs one nonce per accepted connection"))) => {}
            Ok(other) => panic!("the service did not refuse: {other:?}"),
            Err(_) => panic!("the service did not refuse: it blocked waiting for a connection"),
        }
    }
}
