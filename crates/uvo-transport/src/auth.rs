//! Peer authentication (UVO-0008 NR-1..NR-8).
//!
//! A peer authenticates as a **HIDE identity log root** — a 32-byte,
//! `EntityId`-shaped value ([`NodeId`], NR-1) — by proving possession of a device
//! key with the HIDE **hybrid** suite (Ed25519 **and** ML-DSA-65, suite 1; NR-2)
//! in a mutual challenge–response (NR-5).
//!
//! ## Honest status
//!
//! The identity root here is a **stand-in**: [`derive_identity_root`] derives a
//! stable 32-byte value from the device's verifying key with a domain-separated
//! hash, the same approach `crates/uvo-net` uses. It is **not** a HIDE identity
//! log root — the hash-linked device log UVO-0008 §8 specifies is not built here,
//! and nothing in this crate builds one. A peer that presented a bare raw key as
//! its identity would fail [`derive_identity_root`]'s check and be refused
//! ([`Refusal::R11IdentityRootMismatch`]), which is the NR-1 prohibition made
//! executable.
//!
//! The challenge is **bound to the session** (the signed message carries the
//! session id and the nonce) and **single-use** (the verifier keeps a consumed
//! set; NR-7). Both properties are caller-visible and tested.

use std::collections::{BTreeMap, BTreeSet};

use uvo_crypto::{tagged_hash, Signature, SignatureVerifier, SUITE_HYBRID_ED25519_ML_DSA_65};
use uvo_format::{to_canonical, Decode, Encode, Encoder, MapReader};
use uvo_hide::{DeviceSigner, HybridVerifier};
use uvo_types::{Hash32, UvoError};

use crate::refusal::{Refusal, SuiteDefect};

/// Domain separation for the transport handshake signature. Distinct from the
/// transaction, mandate and envelope contexts elsewhere in UVO, so a handshake
/// signature can never be mistaken for any other.
pub const HANDSHAKE_CONTEXT: &[u8] = b"UVO/1.0 transport handshake";

/// Domain separation for the (stand-in) identity-root derivation.
pub const IDENTITY_ROOT_TAG: &[u8] = b"UVO/1.0 transport identity root";

/// Domain separation for the session id.
pub const SESSION_TAG: &[u8] = b"UVO/1.0 transport session";

/// A node identity: a 32-byte, HIDE-log-root-shaped value (NR-1).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId([u8; 32]);

impl NodeId {
    /// Construct from raw bytes.
    pub fn from_bytes(bytes: [u8; 32]) -> NodeId {
        NodeId(bytes)
    }

    /// Construct from a full hash.
    pub fn from_hash(hash: Hash32) -> NodeId {
        NodeId(*hash.as_bytes())
    }

    /// Borrow the raw bytes.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// The value as a [`Hash32`].
    pub fn to_hash(self) -> Hash32 {
        Hash32::from_bytes(self.0)
    }

    /// Lower-case hexadecimal.
    pub fn to_hex(&self) -> String {
        Hash32::from_bytes(self.0).to_hex()
    }
}

impl Encode for NodeId {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.bytes(&self.0);
    }
}

impl Decode for NodeId {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let bytes = decoder.bytes()?;
        if bytes.len() != 32 {
            return Err(UvoError::InvalidLength {
                expected: 32,
                actual: bytes.len(),
            });
        }
        let mut out = [0u8; 32];
        out.copy_from_slice(bytes);
        Ok(NodeId(out))
    }
}

impl core::fmt::Display for NodeId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl core::fmt::Debug for NodeId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "NodeId({})", &self.to_hex()[..16])
    }
}

/// Derive the (stand-in) identity root for a device's verifying key.
///
/// A domain-separated hash of the verifying-key bytes. This is what
/// `crates/uvo-net` does for its node identity and this crate mirrors it; the
/// real construction is a HIDE identity log root, which is not built.
pub fn derive_identity_root(device_key: &[u8]) -> Hash32 {
    tagged_hash(IDENTITY_ROOT_TAG, &[device_key])
}

/// Derive the session id a challenge nonce binds to.
pub fn derive_session(nonce: &[u8; 32]) -> Hash32 {
    tagged_hash(SESSION_TAG, &[nonce])
}

/// A challenge a verifier issues to a peer: a session id and the nonce it binds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Challenge {
    /// The session the challenge belongs to.
    pub session: Hash32,
    /// The single-use nonce.
    pub nonce: [u8; 32],
}

impl Challenge {
    /// Issue a challenge from a nonce.
    pub fn from_nonce(nonce: [u8; 32]) -> Challenge {
        Challenge {
            session: derive_session(&nonce),
            nonce,
        }
    }
}

impl Encode for Challenge {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(2);
        encoder.uint(1);
        self.session.encode(encoder);
        encoder.uint(2);
        encoder.bytes(&self.nonce);
    }
}

impl Decode for Challenge {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut session = None;
        let mut nonce = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => session = Some(Hash32::decode(decoder)?),
                2 => nonce = Some(fixed32(decoder.bytes()?)?),
                _ => return Err(UvoError::Malformed("unknown Challenge field")),
            }
        }
        reader.finish()?;
        Ok(Challenge {
            session: session.ok_or(UvoError::MissingField("Challenge.session"))?,
            nonce: nonce.ok_or(UvoError::MissingField("Challenge.nonce"))?,
        })
    }
}

/// The identity a peer claims: its root and the device key it presents.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PeerIdentity {
    /// The claimed identity root.
    pub root: NodeId,
    /// The verifying key of the device the peer proved possession of.
    pub device_key: Vec<u8>,
}

impl Encode for PeerIdentity {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(2);
        encoder.uint(1);
        self.root.encode(encoder);
        encoder.uint(2);
        encoder.bytes(&self.device_key);
    }
}

impl Decode for PeerIdentity {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut root = None;
        let mut device_key = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => root = Some(NodeId::decode(decoder)?),
                2 => device_key = Some(decoder.bytes()?.to_vec()),
                _ => return Err(UvoError::Malformed("unknown PeerIdentity field")),
            }
        }
        reader.finish()?;
        Ok(PeerIdentity {
            root: root.ok_or(UvoError::MissingField("PeerIdentity.root"))?,
            device_key: device_key.ok_or(UvoError::MissingField("PeerIdentity.device_key"))?,
        })
    }
}

/// An authentication proof: the full hybrid signature, or only one half.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Proof {
    /// Both halves: the HIDE hybrid signature (suite 1).
    Hybrid(Signature),
    /// Only the classical half (Ed25519).
    Ed25519Only(Vec<u8>),
    /// Only the post-quantum half (ML-DSA-65).
    MlDsa65Only(Vec<u8>),
}

impl Proof {
    /// The suite defect, when the proof is not the complete hybrid suite.
    pub fn defect(&self) -> Option<SuiteDefect> {
        match self {
            Proof::Hybrid(signature) => {
                if signature.algorithm == SUITE_HYBRID_ED25519_ML_DSA_65 {
                    None
                } else {
                    Some(SuiteDefect::NoHybridSuite {
                        algorithm: signature.algorithm,
                    })
                }
            }
            Proof::Ed25519Only(_) => Some(SuiteDefect::Ed25519Only),
            Proof::MlDsa65Only(_) => Some(SuiteDefect::MlDsa65Only),
        }
    }
}

impl Encode for Proof {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(2);
        encoder.uint(1);
        match self {
            Proof::Hybrid(_) => encoder.uint(0),
            Proof::Ed25519Only(_) => encoder.uint(1),
            Proof::MlDsa65Only(_) => encoder.uint(2),
        }
        encoder.uint(2);
        match self {
            Proof::Hybrid(signature) => signature.encode(encoder),
            Proof::Ed25519Only(bytes) | Proof::MlDsa65Only(bytes) => encoder.bytes(bytes),
        }
    }
}

impl Decode for Proof {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut kind = None;
        let mut proof = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => kind = Some(decoder.uint()?),
                2 => {
                    let kind = kind.ok_or(UvoError::MissingField("Proof.kind"))?;
                    proof = Some(match kind {
                        0 => Proof::Hybrid(Signature::decode(decoder)?),
                        1 => Proof::Ed25519Only(decoder.bytes()?.to_vec()),
                        2 => Proof::MlDsa65Only(decoder.bytes()?.to_vec()),
                        _ => return Err(UvoError::Malformed("unknown Proof kind")),
                    });
                }
                _ => return Err(UvoError::Malformed("unknown Proof field")),
            }
        }
        reader.finish()?;
        proof.ok_or(UvoError::MissingField("Proof"))
    }
}

/// A peer's response to a challenge: its claimed identity, the proof, and the
/// challenge it echoes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AuthResponse {
    /// The identity the peer claims.
    pub identity: PeerIdentity,
    /// The proof of possession.
    pub proof: Proof,
    /// The session the response is bound to (echoed from the challenge).
    pub session: Hash32,
    /// The nonce the response is bound to (echoed from the challenge).
    pub nonce: [u8; 32],
}

impl AuthResponse {
    /// Build and sign a response to `challenge` with `signer`.
    ///
    /// The signature covers the canonical bytes of the [`HandshakeMessage`] —
    /// which binds the session and the nonce — under [`HANDSHAKE_CONTEXT`], so a
    /// response is not transferable to another session (NR-7).
    pub fn respond(challenge: &Challenge, signer: &dyn DeviceSigner, root: NodeId) -> AuthResponse {
        let message = HandshakeMessage {
            session: challenge.session,
            nonce: challenge.nonce,
            root,
        };
        let bytes = to_canonical(&message);
        let signature = signer.sign(HANDSHAKE_CONTEXT, &bytes);
        AuthResponse {
            identity: PeerIdentity {
                root,
                device_key: signer.verifying().to_bytes().to_vec(),
            },
            proof: Proof::Hybrid(signature),
            session: challenge.session,
            nonce: challenge.nonce,
        }
    }
}

impl Encode for AuthResponse {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(4);
        encoder.uint(1);
        self.identity.encode(encoder);
        encoder.uint(2);
        self.proof.encode(encoder);
        encoder.uint(3);
        self.session.encode(encoder);
        encoder.uint(4);
        encoder.bytes(&self.nonce);
    }
}

impl Decode for AuthResponse {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut identity = None;
        let mut proof = None;
        let mut session = None;
        let mut nonce = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => identity = Some(PeerIdentity::decode(decoder)?),
                2 => proof = Some(Proof::decode(decoder)?),
                3 => session = Some(Hash32::decode(decoder)?),
                4 => nonce = Some(fixed32(decoder.bytes()?)?),
                _ => return Err(UvoError::Malformed("unknown AuthResponse field")),
            }
        }
        reader.finish()?;
        Ok(AuthResponse {
            identity: identity.ok_or(UvoError::MissingField("AuthResponse.identity"))?,
            proof: proof.ok_or(UvoError::MissingField("AuthResponse.proof"))?,
            session: session.ok_or(UvoError::MissingField("AuthResponse.session"))?,
            nonce: nonce.ok_or(UvoError::MissingField("AuthResponse.nonce"))?,
        })
    }
}

/// The message a handshake signature covers: the session, the nonce and the
/// claimed root.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HandshakeMessage {
    /// The session the handshake belongs to.
    pub session: Hash32,
    /// The single-use nonce.
    pub nonce: [u8; 32],
    /// The claimed identity root.
    pub root: NodeId,
}

impl Encode for HandshakeMessage {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(3);
        encoder.uint(1);
        self.session.encode(encoder);
        encoder.uint(2);
        encoder.bytes(&self.nonce);
        encoder.uint(3);
        self.root.encode(encoder);
    }
}

impl Decode for HandshakeMessage {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut session = None;
        let mut nonce = None;
        let mut root = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => session = Some(Hash32::decode(decoder)?),
                2 => nonce = Some(fixed32(decoder.bytes()?)?),
                3 => root = Some(NodeId::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown HandshakeMessage field")),
            }
        }
        reader.finish()?;
        Ok(HandshakeMessage {
            session: session.ok_or(UvoError::MissingField("HandshakeMessage.session"))?,
            nonce: nonce.ok_or(UvoError::MissingField("HandshakeMessage.nonce"))?,
            root: root.ok_or(UvoError::MissingField("HandshakeMessage.root"))?,
        })
    }
}

/// The peer a verifier authenticated.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AuthenticatedPeer {
    /// The authenticated identity root.
    pub id: NodeId,
}

/// The verifier side of the challenge–response: the challenges it issued and the
/// single-use consumed set (NR-7).
#[derive(Default)]
pub struct Authenticator {
    issued: BTreeMap<Hash32, [u8; 32]>,
    consumed: BTreeSet<Hash32>,
}

impl Authenticator {
    /// A new, empty authenticator.
    pub fn new() -> Authenticator {
        Authenticator::default()
    }

    /// Issue a challenge for a nonce, recording it as outstanding.
    pub fn issue(&mut self, nonce: [u8; 32]) -> Challenge {
        let challenge = Challenge::from_nonce(nonce);
        self.issued.insert(challenge.session, challenge.nonce);
        challenge
    }

    /// Verify a peer's response.
    ///
    /// The checks, in order: the proof must be the complete hybrid suite (R-2);
    /// the session must be an outstanding, unconsumed challenge (R-3); the
    /// claimed root must equal the one derived from the presented device key
    /// (R-11); and the signature must verify (otherwise the peer is
    /// unauthenticated, R-1). On success the challenge is consumed and cannot be
    /// reused.
    pub fn verify(&mut self, response: &AuthResponse) -> Result<AuthenticatedPeer, Refusal> {
        if let Some(defect) = response.proof.defect() {
            return Err(Refusal::R2OneHalfSuite { defect });
        }
        let session = response.session;
        match self.issued.get(&session) {
            None => return Err(Refusal::R3ReplayedChallenge { session }),
            Some(nonce) => {
                if self.consumed.contains(&session) || *nonce != response.nonce {
                    return Err(Refusal::R3ReplayedChallenge { session });
                }
            }
        }
        let derived = derive_identity_root(&response.identity.device_key);
        if derived.as_bytes() != response.identity.root.as_bytes() {
            return Err(Refusal::R11IdentityRootMismatch {
                claimed: response.identity.root.to_hash(),
                derived,
            });
        }
        let message = HandshakeMessage {
            session,
            nonce: response.nonce,
            root: response.identity.root,
        };
        let bytes = to_canonical(&message);
        let Proof::Hybrid(signature) = &response.proof else {
            // `Proof::defect` already refused every non-hybrid proof above.
            return Err(Refusal::R2OneHalfSuite {
                defect: SuiteDefect::Ed25519Only,
            });
        };
        HybridVerifier
            .verify(
                HANDSHAKE_CONTEXT,
                &bytes,
                &response.identity.device_key,
                &signature.bytes,
            )
            .map_err(|_| Refusal::R1Unauthenticated {
                claimed: Some(response.identity.root.to_hash()),
            })?;
        self.consumed.insert(session);
        Ok(AuthenticatedPeer {
            id: response.identity.root,
        })
    }
}

/// Read a fixed 32-byte value, refusing any other length.
fn fixed32(bytes: &[u8]) -> Result<[u8; 32], UvoError> {
    if bytes.len() != 32 {
        return Err(UvoError::InvalidLength {
            expected: 32,
            actual: bytes.len(),
        });
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(bytes);
    Ok(out)
}

/// The identity root a device key will present, so a caller can name it before
/// the handshake.
pub fn identity_root_of(device_key: &[u8]) -> NodeId {
    NodeId::from_hash(derive_identity_root(device_key))
}
