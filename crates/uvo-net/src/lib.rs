//! UVO-0008 — a **loopback-only, non-deployed prototype** of multi-writer
//! ordering.
//!
//! This crate is the first slice of the programme that `spec/consensus/` only
//! specifies. It is a **prototype**, and this page states precisely what it does
//! and does not guarantee, so no reader mistakes it for the network UVO-0008
//! normatively describes.
//!
//! ## What it does
//!
//! A deterministic, single-threaded simulator ([`Sim`]) runs an in-process
//! agreement round over a fixed validator set of `n = 3f + 1` nodes:
//!
//! * a fixed **leader** (rotating by round and view) proposes a batch of UVO
//!   transactions for a round;
//! * every node applies the batch with [`uvo_execution::apply`] and publishes its
//!   [`uvo_state::State::commitment`];
//! * the round is **committed** when a quorum of `2f + 1` nodes sign the same
//!   commitment;
//! * a **silent** leader is replaced by a **view change** (leader index `+ 1`)
//!   and the round is retried;
//! * a **Byzantine** leader that sends two conflicting batches in one round is
//!   detected and refused as [`NetError::SplitView`], naming the round and the
//!   two diverging commitments — agreement is never reported for that round.
//!
//! Messages are canonical-CBOR envelopes ([`Envelope`]) signed with the HIDE
//! hybrid suite (Ed25519 + ML-DSA-65, via `uvo-hide`) over the envelope's
//! canonical bytes, so the bytes a peer verifies are the bytes that were signed.
//! There is exactly one PRNG (the simulator seeds it once from `seed`); the
//! simulator reads no clock, performs no I/O, spawns no thread and uses no
//! floating point, so the same seed yields the same trace digest.
//!
//! ## What it does **not** do — read this before citing the crate
//!
//! * **It is not a network.** There is no TCP transport, no discovery, no
//!   synchronisation and no partition protection. The only [`Transport`] is an
//!   in-process [`LoopbackTransport`]; nothing here binds a socket.
//! * **It is not deployed and holds no value.** It issues no token, runs no
//!   validator set and is not a mainnet — there is no consensus in Genesis
//!   (`governance/DECISIONS.md` D2 and GD-0002; `docs/limitations.md`).
//! * **It is not a safety proof.** It is a small, testable model of the *shape*
//!   of a BFT round (proposal, a quorum over a commitment, a view change), not a
//!   verified protocol. It does not model message loss, re-ordering,
//!   asynchrony, DDoS, membership change, checkpointing/state-sync,
//!   non-repudiation or a transparency service, and it reproduces no published
//!   protocol's proof (PBFT, HotStuff, CometBFT). It is deliberately
//!   single-threaded and local, and it has no liveness guarantee beyond the
//!   modelled view change.
//! * **Transaction signature validity is modelled, not checked here.** As the
//!   engine's own split requires, the caller decides which declared signers had
//!   a valid signature ([`uvo_execution::AuthReport`]). The *envelope*
//!   signatures are real HIDE hybrid signatures; the transactions inside a
//!   proposed batch are not separately author-verified by this crate.
//! * **Node identity is a stand-in.** A [`NodeId`] is a 32-byte value derived
//!   from a node's HIDE device key, **not** a HIDE identity log root (UVO-0008
//!   §8 specifies the log; this prototype does not build one).
//!
//! The honest build state of the specification is recorded at the top of
//! `spec/consensus/network.md`, which this crate does not make conformant.

#![forbid(unsafe_code)]

mod cross_domain;
mod envelope;
mod join;
mod sim;
mod transport;
mod wire;

pub use cross_domain::{
    Credit, CrossDomainRefusal, Destination, FinalityProof, FinalityRule, GuardScope, SourceView,
};
pub use envelope::{Envelope, EnvelopeBody, NodeId, Payload};
pub use join::{
    join, serve_join, serve_join_in_thread, world_of, JoinError, JoinMember, JoinService,
    JoinWorld, Joined, SignedJoinWorld, JOIN_CONTEXT,
};
pub use sim::{Commit, Config, Report, Sim};
pub use transport::{LoopbackTransport, Transport};
pub use wire::{
    plan_rounds, run_member, run_member_with, run_plan, run_plan_with, Member, MemberOutcome,
    WireError, WirePlan, WireReport,
};

use uvo_execution::RejectionCode;

/// Everything a `uvo-net` operation can refuse with. Every variant has a stable
/// name; the crate refuses rather than panics.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NetError {
    /// The validator set is too small for a BFT round.
    #[error("too few nodes: {nodes}; a BFT prototype needs at least 4")]
    TooFewNodes {
        /// The node count that was requested.
        nodes: usize,
    },
    /// The validator set is larger than the deterministic identity scheme allows.
    #[error("too many nodes: {nodes}; this prototype models at most 200")]
    TooManyNodes {
        /// The node count that was requested.
        nodes: usize,
    },
    /// An envelope named a node this simulator does not know.
    #[error("unknown node {node}")]
    UnknownNode {
        /// The unrecognised node.
        node: NodeId,
    },
    /// An envelope's signature did not verify under the sender's key.
    #[error("bad signature on an envelope from {sender}")]
    BadSignature {
        /// The claimed sender.
        sender: NodeId,
    },
    /// An envelope carried a signature suite this build cannot verify.
    #[error("unsupported signature algorithm: {algorithm}")]
    UnsupportedAlgorithm {
        /// The algorithm identifier found on the envelope.
        algorithm: u16,
    },
    /// An envelope arrived for a round or view other than the current one.
    #[error(
        "stale proposal: expected round {expected_round} view {expected_view}, \
         got round {round} view {view}"
    )]
    StaleProposal {
        /// The round the receiver expects.
        expected_round: u64,
        /// The view the receiver expects.
        expected_view: u64,
        /// The round on the envelope.
        round: u64,
        /// The view on the envelope.
        view: u64,
    },
    /// An equivocating leader produced two conflicting commitments in one round.
    #[error(
        "split view in round {round} view {view}: leader {leader} produced two \
         commitments {first} and {second}; no agreement is reported for this round"
    )]
    SplitView {
        /// The round in which the split was seen.
        round: u64,
        /// The view in which the split was seen.
        view: u64,
        /// The leader that equivocated.
        leader: NodeId,
        /// The first diverging commitment.
        first: uvo_types::Hash32,
        /// The second diverging commitment.
        second: uvo_types::Hash32,
    },
    /// A round exhausted every view without reaching a quorum.
    #[error("no progress in round {round}: every view was exhausted without a commit")]
    NoProgress {
        /// The round that could not commit.
        round: u64,
    },
    /// An honest node refused the proposed batch (an invalid transaction).
    #[error("batch refused by {node}: {code}")]
    BatchRejected {
        /// The node that refused.
        node: NodeId,
        /// The engine's rejection code.
        code: RejectionCode,
    },
    /// The transport refused the message.
    #[error("transport error: {0}")]
    Transport(&'static str),
}
