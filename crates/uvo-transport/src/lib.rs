//! UVO-0008 — the **conforming-peer foundation**.
//!
//! This crate implements the parts of `spec/consensus/network.md` (UVO-0008) that
//! are testable without a network: the typed refusals of §3, canonical framing
//! (NR-9..NR-12), mutual peer authentication (NR-1..NR-8), synchronisation
//! (NR-13..NR-16) and static discovery (§10). It is the foundation a *future
//! conforming peer* builds on, and it is deliberately the whole of what can be
//! built before an ordering layer exists.
//!
//! ## What it does
//!
//! * **[`refusal`]** — one [`Refusal`] variant per row of the UVO-0008 §3 refusal
//!   table (R-1..R-11), each carrying the minimal typed detail and naming its row
//!   through [`Refusal::row`].
//! * **[`frame`]** — canonical framing: [`frame::encode`] produces the one
//!   canonical frame and [`frame::decode`] refuses a frame that is not canonical
//!   (R-4), a codec refusal (R-5), over a resource bound (R-6) or carries more
//!   than one top-level value (R-7).
//! * **[`auth`]** — a mutual challenge–response with the HIDE **hybrid** suite
//!   (Ed25519 + ML-DSA-65), bound to a session and single-use, refusing a
//!   one-half proof (R-2), a replayed challenge (R-3) and a claimed root that does
//!   not match the device key (R-11).
//! * **[`sync`]** — log replay that re-verifies and re-applies each transaction,
//!   and snapshot acceptance against a trusted commitment, refusing a replayed
//!   transaction (R-8), a commitment mismatch (R-9) and a foreign domain (R-10).
//! * **[`discovery`]** — a static, optionally signed peer list.
//! * **[`peer`]** — a [`Peer`] that refuses an application message before
//!   authentication (R-1), applies the framing bounds, and offers a loopback
//!   handshake seam.
//!
//! ## What it does NOT do — read this before citing the crate
//!
//! * **It is not a network.** [`stream`] binds a real loopback socket and runs
//!   the NR-5 handshake over it, but there is no discovery service, no NAT
//!   traversal, no TLS, no membership and no deployment; a hybrid key exchange
//!   (NR-8) and a message for "send me your state" remain not built (UVO-0008
//!   §9). The only clock in the crate is the socket read deadline in [`stream`],
//!   a liveness bound rather than a protocol input (NR-19).
//! * **Node identity is a stand-in.** A [`NodeId`] is a 32-byte value derived
//!   from a device's verifying key ([`auth::derive_identity_root`]), **not** a
//!   HIDE identity log root; the log UVO-0008 §8 specifies is not built here.
//! * **There is no ordering layer and no partition protection.** Finality and
//!   conflict resolution are UVO-0007's, and are not here; this crate never
//!   presents two conflicting histories as acceptable.
//! * **Transaction-signature validity is modelled, not verified here.** As the
//!   engine's own split requires, the caller supplies the signature-verification
//!   result (an [`uvo_execution::AuthReport`]); the handshake signatures are real
//!   HIDE hybrid signatures.
//! * **Discovery is a static list only.** DHT and open discovery are deliberately
//!   not built (their Sybil/eclipse surface).
//!
//! The honest build state of the specification is recorded at the top of
//! `spec/consensus/network.md`; this crate does not make UVO conformant on its
//! own — it is the foundation a conforming peer rests on.

#![forbid(unsafe_code)]

pub mod auth;
pub mod discovery;
pub mod frame;
pub mod peer;
pub mod refusal;
pub mod stream;
pub mod sync;

pub use auth::{
    derive_identity_root, derive_session, identity_root_of, AuthenticatedPeer, Authenticator,
    AuthResponse, Challenge, HandshakeMessage, NodeId, PeerIdentity, Proof,
};
pub use discovery::{PeerDirectory, PeerRecord, SignedDirectory};
pub use frame::{encode, Frame, MAX_FRAME_BYTES, MAX_FRAME_DEPTH, MAX_FRAME_ITEMS};
pub use peer::{loopback_handshake, Peer};
pub use refusal::{Bound, Refusal, SuiteDefect};
pub use stream::{mutual_handshake, Connection, HandshakeError, LinkError, Listener};
pub use sync::{accept_snapshot, agrees_on, replay_log};
