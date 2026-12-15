//! Synchronisation (UVO-0008 NR-13..NR-16).
//!
//! A joining or recovering peer rebuilds its view of a domain's state either by
//! replaying a transaction log (verifying each transaction and re-applying it
//! with the pure transition, NR-13) or by accepting a snapshot and checking its
//! commitment against a value it already trusts (NR-14). Both paths go through
//! the same `State::applied` set the engine uses, so synchronisation is **never**
//! a path that bypasses INV-12's no-reuse rule (NR-15), and two peers that apply
//! the same ordered transactions reach the same `State::commitment` (NR-16).
//!
//! ## Where the inputs come from
//!
//! These functions are the pure cores a peer feeds from local persistence: the
//! log is what `uvo_storage::Store::read_log` returns, the snapshot bytes are
//! what `uvo_storage::Store::load_state` reads and the trusted commitment is a
//! value the peer obtained from `Store::load_commitment` (or from any earlier
//! agreement). The functions take the loaded values rather than a `Store` so they
//! are pure and testable without a filesystem.
//!
//! ## Signature validity is the caller's
//!
//! As in `crates/uvo-net`, transaction-signature *validity* is modelled by the
//! caller, which supplies the [`AuthReport`] for each transaction (the HIDE
//! hybrid verification is the caller's job). A transaction whose declared signers
//! are not all verified is refused and the log is not accepted past it (NR-13).

use uvo_execution::{apply, AuthReport};
use uvo_state::State;
use uvo_transaction::Transaction;
use uvo_types::Hash32;

use crate::refusal::Refusal;

/// Replay a transaction log onto `state`, re-verifying each transaction.
///
/// For each transaction, in order:
///
/// * a transaction bound to another domain is refused ([`Refusal::R10ForeignDomain`]);
/// * a transaction already in the applied set is refused
///   ([`Refusal::R8ReplayedTransaction`], NR-15);
/// * the caller's `verify` supplies the [`AuthReport`]; a declared signer that is
///   not verified leaves the peer unauthenticated ([`Refusal::R1Unauthenticated`],
///   NR-13) and the log is not accepted past it;
/// * the transaction is applied with the pure transition ([`uvo_execution::apply`]).
///
/// The returned state is the result of applying the whole log. On any refusal the
/// log is rejected and no partial state is returned.
pub fn replay_log<F>(state: &State, log: &[Transaction], mut verify: F) -> Result<State, Refusal>
where
    F: FnMut(&Transaction) -> Result<AuthReport, Refusal>,
{
    let mut current = state.clone();
    for tx in log {
        let tx_id = tx.id();
        if tx.domain != current.domain {
            return Err(Refusal::R10ForeignDomain {
                expected: current.domain,
                found: tx.domain,
            });
        }
        if current.applied.contains(&tx_id) {
            return Err(Refusal::R8ReplayedTransaction { tx: tx_id });
        }
        let auth = verify(tx)?;
        if let Some(signer) = tx
            .signers
            .iter()
            .find(|signer| !auth.is_verified(signer.identity, signer.device))
        {
            return Err(Refusal::R1Unauthenticated {
                claimed: Some(signer.identity.to_hash()),
            });
        }
        current = apply(&current, tx, &auth).map_err(|_| Refusal::R1Unauthenticated {
            claimed: tx.signers.first().map(|signer| signer.identity.to_hash()),
        })?;
    }
    Ok(current)
}

/// Accept a state snapshot only if its recomputed commitment matches `trusted`.
///
/// The commitment is recomputed from the snapshot bytes (`State::commitment`),
/// never read from the snapshot, so a snapshot and its declared commitment cannot
/// disagree. A mismatch is refused ([`Refusal::R9SnapshotCommitmentMismatch`],
/// NR-14). Snapshot bytes that are not a canonical state are refused as
/// [`Refusal::R4NotCanonical`].
pub fn accept_snapshot(bytes: &[u8], trusted: Hash32) -> Result<State, Refusal> {
    let snapshot = State::from_bytes(bytes).map_err(|_| Refusal::R4NotCanonical { offset: 0 })?;
    let found = snapshot.commitment();
    if found != trusted {
        return Err(Refusal::R9SnapshotCommitmentMismatch {
            expected: trusted,
            found,
        });
    }
    Ok(snapshot)
}

/// True when two states have the same commitment (NR-16).
///
/// A divergence is a protocol fault, never something to reconcile silently: this
/// function only reports equality.
pub fn agrees_on(a: &State, b: &State) -> bool {
    a.commitment() == b.commitment()
}
