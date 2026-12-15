//! The typed refusals of UVO-0008 §3.
//!
//! A conforming peer refuses each input in the specification's refusal table
//! with exactly one variant of [`Refusal`] and **MUST NOT** degrade, queue or
//! partially accept it (UVO-0008 §3). [`Refusal::row`] returns the table row
//! (`"R-1"`..`"R-11"`) the variant corresponds to, so a test or a conformance
//! runner can name the row it expected.

use core::fmt;

use uvo_types::{DomainId, Hash32, TxId};

/// How a proof falls short of the complete HIDE hybrid suite (NR-2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SuiteDefect {
    /// Only the classical half (Ed25519) was offered; ML-DSA-65 is required too.
    Ed25519Only,
    /// Only the post-quantum half (ML-DSA-65) was offered; Ed25519 is required too.
    MlDsa65Only,
    /// The proof declared a suite identifier other than hybrid suite 1.
    NoHybridSuite {
        /// The suite identifier the proof declared.
        algorithm: u16,
    },
}

/// Which resource bound a frame exceeded (NR-11).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bound {
    /// A declared string length exceeded `MAX_BYTES` (`uvo_format::MAX_BYTES`).
    Bytes,
    /// A collection item count exceeded `MAX_ITEMS` (`uvo_format::MAX_ITEMS`).
    Items,
    /// The nesting depth exceeded `MAX_FRAME_DEPTH` (the transport bound).
    Depth,
}

impl Bound {
    /// The bound's name, for messages.
    pub fn name(self) -> &'static str {
        match self {
            Bound::Bytes => "MAX_BYTES",
            Bound::Items => "MAX_ITEMS",
            Bound::Depth => "MAX_FRAME_DEPTH",
        }
    }
}

/// The typed refusal a conforming peer returns (UVO-0008 §3).
///
/// There is exactly one variant per row of the specification's refusal table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Refusal {
    /// R-1: an application message from a peer that has not authenticated
    /// (NR-5, NR-6).
    R1Unauthenticated {
        /// The identity the message claimed, when it named one.
        claimed: Option<Hash32>,
    },
    /// R-2: an authentication proof that is not the complete hybrid suite
    /// (NR-2).
    R2OneHalfSuite {
        /// How the proof fell short.
        defect: SuiteDefect,
    },
    /// R-3: a replayed authentication message — a challenge reused (NR-7).
    R3ReplayedChallenge {
        /// The session whose single-use challenge was reused.
        session: Hash32,
    },
    /// R-4: a frame that is not a single, canonical UVO frame (NR-9).
    R4NotCanonical {
        /// The byte offset at which the frame stopped being canonical.
        offset: usize,
    },
    /// R-5: a frame a canonical decoder refuses (NR-10).
    R5CodecRefused {
        /// The byte offset of the refused item.
        offset: usize,
        /// The codec's reason, e.g. `"non-shortest integer encoding"`.
        reason: &'static str,
    },
    /// R-6: a frame exceeding `MAX_BYTES`, `MAX_ITEMS` or the nesting bound
    /// (NR-11).
    R6ResourceBound {
        /// The bound that was exceeded.
        bound: Bound,
        /// The bound's limit.
        limit: u64,
        /// The value that exceeded it.
        found: u64,
    },
    /// R-7: a frame carrying more than one top-level value (NR-12).
    R7MultiValueFrame {
        /// The byte offset at which the second top-level value begins.
        second_value_offset: usize,
    },
    /// R-8: a replayed transaction already in `State::applied` (NR-15, INV-12).
    R8ReplayedTransaction {
        /// The transaction that was already applied.
        tx: TxId,
    },
    /// R-9: a snapshot whose commitment does not match a trusted value
    /// (NR-14).
    R9SnapshotCommitmentMismatch {
        /// The commitment the peer already trusts.
        expected: Hash32,
        /// The commitment the snapshot commits to.
        found: Hash32,
    },
    /// R-10: a transaction bound to another domain or chain (NR-10, INV-10).
    R10ForeignDomain {
        /// The domain the peer expects.
        expected: DomainId,
        /// The domain the transaction named.
        found: DomainId,
    },
    /// R-11: a claimed identity root that does not match the device keys
    /// (NR-1, NR-5).
    R11IdentityRootMismatch {
        /// The identity root the peer claimed.
        claimed: Hash32,
        /// The root derived from the device key the peer presented.
        derived: Hash32,
    },
}

impl Refusal {
    /// The UVO-0008 §3 table row this refusal corresponds to.
    pub fn row(&self) -> &'static str {
        match self {
            Refusal::R1Unauthenticated { .. } => "R-1",
            Refusal::R2OneHalfSuite { .. } => "R-2",
            Refusal::R3ReplayedChallenge { .. } => "R-3",
            Refusal::R4NotCanonical { .. } => "R-4",
            Refusal::R5CodecRefused { .. } => "R-5",
            Refusal::R6ResourceBound { .. } => "R-6",
            Refusal::R7MultiValueFrame { .. } => "R-7",
            Refusal::R8ReplayedTransaction { .. } => "R-8",
            Refusal::R9SnapshotCommitmentMismatch { .. } => "R-9",
            Refusal::R10ForeignDomain { .. } => "R-10",
            Refusal::R11IdentityRootMismatch { .. } => "R-11",
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::R1Unauthenticated { claimed } => match claimed {
                Some(claimed) => write!(
                    f,
                    "R-1 unauthenticated: no peer has completed the challenge-response; \
                     the message claimed {claimed}"
                ),
                None => f.write_str(
                    "R-1 unauthenticated: no peer has completed the challenge-response",
                ),
            },
            Refusal::R2OneHalfSuite { defect } => match defect {
                SuiteDefect::Ed25519Only => f.write_str(
                    "R-2 one-half suite: only Ed25519 was offered; ML-DSA-65 is required too",
                ),
                SuiteDefect::MlDsa65Only => f.write_str(
                    "R-2 one-half suite: only ML-DSA-65 was offered; Ed25519 is required too",
                ),
                SuiteDefect::NoHybridSuite { algorithm } => write!(
                    f,
                    "R-2 one-half suite: the proof declared suite {algorithm}, not hybrid suite 1"
                ),
            },
            Refusal::R3ReplayedChallenge { session } => write!(
                f,
                "R-3 replayed challenge: session {session} is single-use and was already consumed"
            ),
            Refusal::R4NotCanonical { offset } => write!(
                f,
                "R-4 not canonical: the frame is not a single canonical UVO frame (offset {offset})"
            ),
            Refusal::R5CodecRefused { offset, reason } => {
                write!(f, "R-5 codec refused at offset {offset}: {reason}")
            }
            Refusal::R6ResourceBound {
                bound,
                limit,
                found,
            } => write!(
                f,
                "R-6 resource bound: {} limit {limit} exceeded by {found}",
                bound.name()
            ),
            Refusal::R7MultiValueFrame {
                second_value_offset,
            } => write!(
                f,
                "R-7 multi-value frame: a second top-level value begins at offset \
                 {second_value_offset}"
            ),
            Refusal::R8ReplayedTransaction { tx } => write!(
                f,
                "R-8 replayed transaction: {tx} is already in the applied set (INV-12)"
            ),
            Refusal::R9SnapshotCommitmentMismatch { expected, found } => write!(
                f,
                "R-9 snapshot commitment mismatch: the peer trusts {expected} but the \
                 snapshot commits to {found}"
            ),
            Refusal::R10ForeignDomain { expected, found } => write!(
                f,
                "R-10 foreign domain: expected {expected} but the transaction names {found}"
            ),
            Refusal::R11IdentityRootMismatch { claimed, derived } => write!(
                f,
                "R-11 identity-root mismatch: claimed {claimed} but the device key derives \
                 {derived}"
            ),
        }
    }
}

impl std::error::Error for Refusal {}
