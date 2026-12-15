//! A peer that ties the transport foundation together.
//!
//! A [`Peer`] holds a node identity and its HIDE device, a static peer directory
//! ([`crate::discovery`]), and the verifier state it needs. It performs
//! authentication **before** it will read any framed application message, applies
//! the framing bounds ([`crate::frame`]) to every message, and routes each
//! failure to its typed [`Refusal`].
//!
//! ## No socket, by design
//!
//! Nothing here binds a socket, spawns a thread or reads a clock. The peer speaks
//! through an in-process seam — [`Frame`]s passed as bytes — so the whole
//! behaviour is testable in one process with no network. [`loopback_handshake`]
//! drives a full mutual handshake between two peers held in memory.

use uvo_execution::AuthReport;
use uvo_hide::Device;
use uvo_state::State;
use uvo_transaction::Transaction;

use crate::auth::{
    derive_identity_root, AuthResponse, Authenticator, Challenge, NodeId, PeerIdentity,
};
use crate::discovery::PeerDirectory;
use crate::frame::{self, Frame};
use crate::refusal::Refusal;
use crate::sync;

/// One endpoint of the transport foundation.
pub struct Peer {
    identity: NodeId,
    device: Device,
    directory: PeerDirectory,
    authenticator: Authenticator,
    authenticated: Option<NodeId>,
}

impl Peer {
    /// Create a peer from its HIDE device and the static directory it knows.
    ///
    /// The peer's identity root is derived from the device's verifying key
    /// ([`derive_identity_root`]) — the same stand-in `crates/uvo-net` uses, not a
    /// HIDE identity log root.
    pub fn new(device: Device, directory: PeerDirectory) -> Peer {
        let identity = NodeId::from_hash(derive_identity_root(&device.verifying().to_bytes()));
        Peer {
            identity,
            device,
            directory,
            authenticator: Authenticator::new(),
            authenticated: None,
        }
    }

    /// This peer's identity root.
    pub fn id(&self) -> NodeId {
        self.identity
    }

    /// The static peer directory this peer knows.
    pub fn directory(&self) -> &PeerDirectory {
        &self.directory
    }

    /// True once a peer has completed the challenge–response with this one.
    pub fn is_authenticated(&self) -> bool {
        self.authenticated.is_some()
    }

    /// The authenticated peer's identity, if any.
    pub fn authenticated_peer(&self) -> Option<NodeId> {
        self.authenticated
    }

    /// This peer's own claimed identity (root and device key).
    pub fn peer_identity(&self) -> PeerIdentity {
        PeerIdentity {
            root: self.identity,
            device_key: self.device.verifying().to_bytes().to_vec(),
        }
    }

    /// Issue a challenge for `nonce`, to be sent to a peer.
    pub fn issue_challenge(&mut self, nonce: [u8; 32]) -> Challenge {
        self.authenticator.issue(nonce)
    }

    /// Answer a challenge the other side issued.
    pub fn respond(&self, challenge: &Challenge) -> AuthResponse {
        AuthResponse::respond(challenge, &self.device, self.identity)
    }

    /// Verify a peer's response, marking this peer authenticated on success.
    pub fn verify_response(&mut self, response: &AuthResponse) -> Result<NodeId, Refusal> {
        let peer = self.authenticator.verify(response)?;
        self.authenticated = Some(peer.id);
        Ok(peer.id)
    }

    /// Encode an application message (a transaction) as one canonical frame.
    pub fn send_application(&self, tx: &Transaction) -> Frame {
        frame::encode(tx)
    }

    /// Read an application message, refusing it outright while no peer has
    /// authenticated ([`Refusal::R1Unauthenticated`], NR-6).
    pub fn receive_application(&mut self, bytes: &[u8]) -> Result<Transaction, Refusal> {
        if self.authenticated.is_none() {
            return Err(Refusal::R1Unauthenticated { claimed: None });
        }
        frame::decode::<Transaction>(bytes)
    }

    /// Replay a transaction log onto `state`, re-verifying each transaction
    /// (delegates to [`sync::replay_log`]).
    pub fn replay<F>(&self, state: &State, log: &[Transaction], verify: F) -> Result<State, Refusal>
    where
        F: FnMut(&Transaction) -> Result<AuthReport, Refusal>,
    {
        sync::replay_log(state, log, verify)
    }
}

/// Run a full mutual handshake between two in-process peers.
///
/// Each side issues a challenge and answers the other's, so both end
/// authenticated. This is the loopback seam the tests and the conformance runner
/// use; it touches no socket.
pub fn loopback_handshake(
    a: &mut Peer,
    b: &mut Peer,
    nonce_a: [u8; 32],
    nonce_b: [u8; 32],
) -> Result<(), Refusal> {
    let challenge_a = a.issue_challenge(nonce_a);
    let response_a = b.respond(&challenge_a);
    a.verify_response(&response_a)?;
    let challenge_b = b.issue_challenge(nonce_b);
    let response_b = a.respond(&challenge_b);
    b.verify_response(&response_b)?;
    Ok(())
}
