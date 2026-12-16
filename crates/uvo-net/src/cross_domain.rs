//! UVO-0015 — an **in-process, single-machine prototype** of the per-domain
//! finality proof and the cross-domain duplication guard.
//!
//! This module is the first code for the specification of
//! `spec/interoperability/cross-domain-finality.md` (UVO-0015), whose §9 said
//! "no finality proof exists … no duplication guard … nothing cross-domain".
//! It is a **prototype**: everything below runs inside one process, proves and
//! verifies against states held in that process, and has no transport.
//!
//! ## What it does
//!
//! * [`FinalityProof`] is the proof's **exact shape** as fixed by UVO-0015 §4:
//!   a five-field canonical-CBOR map committing to the source domain, the
//!   source chain, the source object, the consuming transaction and the
//!   object's position in the committed history (XR-2). Its canonical bytes are
//!   its wire bytes and its SHA-256 is the proof id; the §4 worked example is
//!   reproduced byte-for-byte by the tests.
//! * [`SourceView`] is the importing side's view of the **source domain's
//!   committed head**. [`SourceView::prove`] emits a proof from the committed
//!   head alone, and [`SourceView::verify`] recomputes the head's commitment
//!   from the published [`FinalityRule`], refuses anything that does not match,
//!   and accepts only a committed, consumed (hence final) object (XR-1, XR-3,
//!   XR-9, XR-10).
//! * [`Destination::import`] verifies the proof and then records the
//!   **duplication guard keyed by the source object id** in one step (XR-5,
//!   XR-7). A second claim naming an already-guarded object is refused, with a
//!   typed [`CrossDomainRefusal::Duplicate`] that names the source object
//!   (XR-6, R-5). The guard lives in a [`GuardScope`] shared by every
//!   destination of the process, which is how the prototype models the spec's
//!   "consumed once, globally, not once per domain".
//! * Every further refusal of UVO-0015 §3 that is reachable in-process is
//!   implemented as a typed [`CrossDomainRefusal`]: a proof for another domain
//!   or chain (R-4), a proof whose object the source never committed, a proof
//!   for an object still unspent on the source (R-3, reversal), a proof whose
//!   consuming transaction is not in the committed history (R-2/R-3), a proof
//!   whose transaction does not consume the object (§4), a proof carrying the
//!   wrong history position (XR-2), and a presented head that does not
//!   recompute from the committed state (XR-3).
//!
//! ## The spec's shape, followed exactly
//!
//! * **The proof has no signature.** UVO-0015 §4 fixes the proof as a
//!   commitment value — the five-field map above — and XR-3 says a signature
//!   by a relayer, a keeper or an unsigned "final" assertion MUST NOT be
//!   accepted as the proof. There is therefore **no signature to take**: the
//!   prototype adds no cryptographic signing path here, on purpose, and
//!   nothing in this module signs or verifies an assertion.
//! * **The anchor is the committed head, not the operator's word.** The
//!   verifier recomputes `State::commitment` from the committed state and
//!   accepts only if it equals the published head (XR-3); the domain and chain
//!   live inside the proof's hashed bytes (XR-10, INV-10, INV-12).
//! * **A domain with no machine-checkable rule cannot be a source** (XR-4).
//!   [`FinalityRule`] has exactly one variant, so a rule-less source is not
//!   constructible and R-7 cannot arise; likewise a "no proof" claim (R-1) and
//!   a bare finality *assertion* (R-8) are not representable in this API.
//!
//! ## What it does **not** do — read this before citing the module
//!
//! * **No transport, no cross-process verification, no PKI.** Both domains are
//!   held by the caller in one process. XR-1's "without trusting the source
//!   operator and without reading the source's whole history" is therefore
//!   **not achieved**: the verifier reads the source's committed state and its
//!   applied log directly. A networked verifier would need an inclusion proof
//!   against the head commitment (and the finality bulletin of UVO-0015 §9);
//!   that is the WP-7 work, owner-funded.
//! * **The guard scope is shared in-process.** "Once, globally" is modelled by
//!   one [`GuardScope`] every destination consults; reconciling guard keys
//!   written by separate processes is part of WP-7.
//! * **No cross-domain credit instruction.** The engine deliberately has none
//!   (`SETTLE` is reserved, GD-0006; a transfer is confined to the object's own
//!   domain, INV-20), so the credit a passed import is worth is modelled as the
//!   [`Credit`] record itself — the guard write and the credit are the same
//!   atomic insert, which is XR-5's "one transition, or neither" in an
//!   in-process model. When a settlement instruction exists, the guard becomes
//!   its tombstone and the credit becomes a state transition.
//! * **Not a network, not deployed, holds no value.** No sockets, no threads,
//!   no wall clock, no randomness; see the crate docs for the programme's
//!   standing limits.

use std::collections::{BTreeMap, BTreeSet};

use uvo_format::{Decode, Encode, Encoder, MapReader};
use uvo_state::State;
use uvo_transaction::{Transaction, TxBody};
use uvo_types::{ChainId, DomainId, Hash32, ObjectId, TxId, UvoError};
use uvo_value::ObjectState;

/// The per-domain finality proof — the exact five-field map of UVO-0015 §4.
///
/// The fields are the specification's, in its order and with its field keys:
///
/// ```text
/// { 1: source_domain   (32-byte DomainId)
///   2: source_chain    (32-byte ChainId)
///   3: source_object   (32-byte ObjectId)
///   4: consuming_tx    (32-byte TxId)  ← the tx that consumed the object
///   5: seq             (uint) }
/// ```
///
/// The proof commits to the domain and chain (so it cannot be replayed in
/// another domain — the same binding `Transaction::id` already provides,
/// XR-2/XR-10), to the object whose finality is proven, to the consuming
/// transaction, and to the object's position in the domain's committed history
/// (INV-07). It carries **no signature**: UVO-0015 §4 makes the proof a
/// commitment value, and a relayer's or keeper's signature MUST NOT be accepted
/// as the proof (XR-3, R-8).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FinalityProof {
    /// Field `1`: the source domain (UVO-0010; INV-10).
    pub source_domain: DomainId,
    /// Field `2`: the source chain (ledger instance) inside the domain.
    pub source_chain: ChainId,
    /// Field `3`: the source object whose finality is proven.
    pub source_object: ObjectId,
    /// Field `4`: the transaction that consumed the object.
    pub consuming_tx: TxId,
    /// Field `5`: the consuming transaction's position in the committed
    /// history (`State.seq` after it was applied, counted from 1).
    pub seq: u64,
}

impl FinalityProof {
    /// The proof's canonical bytes: its wire bytes, and the bytes the proof id
    /// hashes (UVO-0015 §4).
    pub fn to_bytes(&self) -> Vec<u8> {
        uvo_format::to_canonical(self)
    }

    /// The proof id: SHA-256 over the canonical bytes.
    pub fn proof_id(&self) -> Hash32 {
        uvo_crypto::sha256(&self.to_bytes())
    }

    /// Parse a proof from canonical bytes. Non-canonical input is refused by
    /// the decoder (a `UvoError`), never silently normalised.
    pub fn from_bytes(bytes: &[u8]) -> Result<FinalityProof, UvoError> {
        uvo_format::from_canonical(bytes)
    }
}

impl Encode for FinalityProof {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(5);
        encoder.uint(1);
        self.source_domain.encode(encoder);
        encoder.uint(2);
        self.source_chain.encode(encoder);
        encoder.uint(3);
        self.source_object.encode(encoder);
        encoder.uint(4);
        self.consuming_tx.encode(encoder);
        encoder.uint(5);
        encoder.uint(self.seq);
    }
}

impl Decode for FinalityProof {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut source_domain = None;
        let mut source_chain = None;
        let mut source_object = None;
        let mut consuming_tx = None;
        let mut seq = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => source_domain = Some(DomainId::decode(decoder)?),
                2 => source_chain = Some(ChainId::decode(decoder)?),
                3 => source_object = Some(ObjectId::decode(decoder)?),
                4 => consuming_tx = Some(TxId::decode(decoder)?),
                5 => seq = Some(decoder.uint()?),
                _ => return Err(UvoError::Malformed("unknown FinalityProof field")),
            }
        }
        reader.finish()?;
        Ok(FinalityProof {
            source_domain: source_domain
                .ok_or(UvoError::MissingField("FinalityProof.source_domain"))?,
            source_chain: source_chain
                .ok_or(UvoError::MissingField("FinalityProof.source_chain"))?,
            source_object: source_object
                .ok_or(UvoError::MissingField("FinalityProof.source_object"))?,
            consuming_tx: consuming_tx
                .ok_or(UvoError::MissingField("FinalityProof.consuming_tx"))?,
            seq: seq.ok_or(UvoError::MissingField("FinalityProof.seq"))?,
        })
    }
}

/// The machine-checkable finality rule a source domain publishes (XR-3, XR-4).
///
/// UVO-0007 §1 defines finality **per deployment profile**, and only one
/// profile is built: the **local registry** (Genesis). Its rule — the condition
/// the verifier machine-checks in [`SourceView::verify`] — is:
///
/// * the published head is the SHA-256 of the committed state's canonical
///   encoding (the "commitment stored" clause of UVO-0007 §2), and
/// * the object left the unspent set of that committed state through a
///   transaction that is in the committed history (the "single writer, one
///   durable write" clause).
///
/// XR-4 says a domain that cannot state a machine-checkable rule **MUST NOT**
/// be a source of a cross-domain move. With exactly this variant there is no
/// way to name a rule-less source, which is why R-7 cannot be constructed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FinalityRule {
    /// UVO-0007 §2 — the local-registry (Genesis) finality rule.
    LocalRegistry,
}

/// The importing side's view of the source domain's committed head.
///
/// This is the trust anchor of XR-3: [`head`](SourceView::head) is the source's
/// published commitment, and [`verify`](SourceView::verify) recomputes it from
/// [`state`](SourceView::state) and accepts only if the two agree. The domain
/// and chain a proof must name are the committed head's, so the proof is
/// checked against them rather than taken at its word.
///
/// In this in-process prototype the view also carries the committed state and
/// the applied log, because the verifier sits in the same process as the
/// source. A networked verifier would take an inclusion proof against `head`
/// instead of reading them (WP-7; see the module docs).
pub struct SourceView<'a> {
    /// The chain (ledger instance) the source publishes under (UVO-0010 §1).
    pub chain: ChainId,
    /// The source's published finality rule (XR-3, XR-4).
    pub rule: FinalityRule,
    /// The published committed head: the commitment of `state` (the anchor).
    pub head: Hash32,
    /// The committed state itself.
    pub state: &'a State,
    /// The applied transactions the head was produced from, in application
    /// order — the role `uvo_storage::Store::read_log` plays for a durable
    /// store. `verify` refuses a log that is not a faithful recording of the
    /// head's applied set.
    pub log: &'a [Transaction],
}

impl SourceView<'_> {
    /// Emit the §4 finality proof for `object`, from the committed head alone.
    ///
    /// The object MUST be committed, belong to the source domain, and have left
    /// the unspent set; the consuming transaction is taken from the committed
    /// log and `seq` is its position there. A source that cannot emit a
    /// verifying proof refuses instead of emitting one (XR-9's source side).
    pub fn prove(&self, object: ObjectId) -> Result<FinalityProof, CrossDomainRefusal> {
        let committed = match self.state.objects.get(&object) {
            Some(committed) => committed,
            None => return Err(CrossDomainRefusal::UnknownObject { object }),
        };
        if committed.domain != self.state.domain {
            return Err(CrossDomainRefusal::ForeignObject {
                object,
                object_domain: committed.domain,
                source_domain: self.state.domain,
            });
        }
        if committed.state != ObjectState::Spent {
            return Err(CrossDomainRefusal::NotFinal { object });
        }
        for (index, tx) in self.log.iter().enumerate() {
            if consumes(&tx.body, &object) {
                return Ok(FinalityProof {
                    source_domain: self.state.domain,
                    source_chain: self.chain,
                    source_object: object,
                    consuming_tx: tx.id(),
                    seq: index as u64 + 1,
                });
            }
        }
        Err(CrossDomainRefusal::NoConsumption { object })
    }

    /// Verify `proof` against this view of the source's committed head.
    ///
    /// Accepts only when every one of the following holds:
    ///
    /// 1. the published head recomputes from the committed state (XR-3);
    /// 2. the proof names this domain and this chain (XR-10, R-4);
    /// 3. the presented log is the committed head's applied history;
    /// 4. the named object is committed, in this domain (INV-20), and spent —
    ///    it has left the unspent set, so it is final (R-3);
    /// 5. the named consuming transaction is in the committed history (R-2)
    ///    and consumes the object (UVO-0015 §4);
    /// 6. the proof's `seq` is that transaction's position in that history
    ///    (XR-2).
    pub fn verify(&self, proof: &FinalityProof) -> Result<(), CrossDomainRefusal> {
        match self.rule {
            FinalityRule::LocalRegistry => self.verify_local_registry(proof),
        }
    }

    /// The local-registry rule of UVO-0007 §2, machine-checked.
    fn verify_local_registry(&self, proof: &FinalityProof) -> Result<(), CrossDomainRefusal> {
        // XR-3: recompute the commitment from the published rule; a head that
        // does not recompute is not the source's committed head.
        let recomputed = self.state.commitment();
        if recomputed != self.head {
            return Err(CrossDomainRefusal::HeadMismatch {
                claimed: self.head,
                recomputed,
            });
        }
        // XR-10 / R-4: the domain and chain are inside the committed bytes.
        if proof.source_domain != self.state.domain {
            return Err(CrossDomainRefusal::WrongDomain {
                proof: proof.source_domain,
                committed: self.state.domain,
            });
        }
        if proof.source_chain != self.chain {
            return Err(CrossDomainRefusal::WrongChain {
                proof: proof.source_chain,
                published: self.chain,
            });
        }
        // The log must be the committed head's applied history, or every check
        // below would be about a history the head does not stand for.
        if !self.history_is_consistent() {
            return Err(CrossDomainRefusal::HistoryMismatch {
                applied: self.state.applied.len(),
                recorded: self.log.len(),
            });
        }
        // R-2 / R-3 / INV-20: the object is committed, in this domain, and has
        // left the unspent set.
        let committed = match self.state.objects.get(&proof.source_object) {
            Some(committed) => committed,
            None => {
                return Err(CrossDomainRefusal::UnknownObject {
                    object: proof.source_object,
                })
            }
        };
        if committed.domain != self.state.domain {
            return Err(CrossDomainRefusal::ForeignObject {
                object: proof.source_object,
                object_domain: committed.domain,
                source_domain: self.state.domain,
            });
        }
        if committed.state != ObjectState::Spent {
            return Err(CrossDomainRefusal::NotFinal {
                object: proof.source_object,
            });
        }
        // UVO-0015 §4: a proof whose consuming tx does not exist or does not
        // consume the object is falsified.
        let position = match self.position_of(&proof.consuming_tx) {
            Some(position) => position,
            None => {
                return Err(CrossDomainRefusal::UncommittedConsumption {
                    consuming_tx: proof.consuming_tx,
                })
            }
        };
        let consuming = &self.log[position as usize - 1];
        if !consumes(&consuming.body, &proof.source_object) {
            return Err(CrossDomainRefusal::DoesNotConsume {
                object: proof.source_object,
                consuming_tx: proof.consuming_tx,
            });
        }
        // XR-2: seq is the object's position in the committed history.
        if proof.seq != position {
            return Err(CrossDomainRefusal::SequenceMismatch {
                proof: proof.seq,
                position,
            });
        }
        Ok(())
    }

    /// The 1-based position of `tx_id` in the committed log, when present.
    fn position_of(&self, tx_id: &TxId) -> Option<u64> {
        self.log
            .iter()
            .position(|tx| tx.id() == *tx_id)
            .map(|index| index as u64 + 1)
    }

    /// True when the log is a faithful recording of the committed head: every
    /// applied transaction exactly once, in a log as long as the state's
    /// sequence. The engine inserts one applied id and bumps `seq` by one per
    /// applied transaction, so both counts must equal the log's length.
    fn history_is_consistent(&self) -> bool {
        if self.state.seq != self.log.len() as u64 {
            return false;
        }
        let mut seen = BTreeSet::new();
        for tx in self.log {
            let id = tx.id();
            if !seen.insert(id) || !self.state.applied.contains(&id) {
                return false;
            }
        }
        seen.len() == self.state.applied.len()
    }
}

/// The record of one credited claim: what `Destination::import` writes to the
/// guard when — and only when — it credits (XR-5).
///
/// It names the destination that credited, the source domain and object, the
/// consuming transaction, the history position and the proof id, so the guard
/// entry is both the double-credit marker (keyed by
/// [`source_object`](Credit::source_object)) and the record of what the credit
/// was for. Under a settlement instruction the credit becomes a state
/// transition and this record becomes its tombstone.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Credit {
    /// The destination domain that credited this claim.
    pub destination: DomainId,
    /// The source domain the claim came from.
    pub source_domain: DomainId,
    /// The source object id the guard is keyed by (XR-7).
    pub source_object: ObjectId,
    /// The source-domain transaction that consumed the object.
    pub consuming_tx: TxId,
    /// The object's committed history position.
    pub seq: u64,
    /// The proof id (`FinalityProof::proof_id`) that was verified.
    pub proof_id: Hash32,
}

/// The duplication guard, keyed by **source object id** (XR-5, XR-7).
///
/// Writing the guard without crediting, or crediting without the guard, MUST
/// NOT occur (XR-8): here the [`Credit`] record *is* both, and one
/// `BTreeMap::insert` is the whole write, so neither half can be observed
/// without the other. One scope is shared by every [`Destination`] of the
/// process, which is how "the object is consumed once, globally, not once per
/// domain" (XR-6) is modelled in-process.
#[derive(Default)]
pub struct GuardScope {
    entries: BTreeMap<ObjectId, Credit>,
}

impl GuardScope {
    /// A guard scope with no claims credited.
    pub fn new() -> GuardScope {
        GuardScope {
            entries: BTreeMap::new(),
        }
    }

    /// How many claims have been credited.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when no claim has been credited.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// True when the source object id is already guarded (R-5).
    pub fn is_guarded(&self, object: &ObjectId) -> bool {
        self.entries.contains_key(object)
    }

    /// The credit recorded against a source object id, when guarded.
    pub fn get(&self, object: &ObjectId) -> Option<&Credit> {
        self.entries.get(object)
    }
}

/// One destination domain, importing against the shared [`GuardScope`].
pub struct Destination<'g> {
    domain: DomainId,
    guard: &'g mut GuardScope,
}

impl<'g> Destination<'g> {
    /// A destination for `domain`, recording into `guard`.
    pub fn new(domain: DomainId, guard: &'g mut GuardScope) -> Destination<'g> {
        Destination { domain, guard }
    }

    /// The destination's domain.
    pub fn domain(&self) -> DomainId {
        self.domain
    }

    /// Import a claim: verify the proof against the source's committed head
    /// and, only on success, credit the claim by writing the guard in the same
    /// atomic step (XR-5, XR-8).
    ///
    /// A second claim naming an already-guarded source object — from this
    /// destination or any other sharing the scope — is refused with
    /// [`CrossDomainRefusal::Duplicate`], which names the source object id
    /// (XR-6, R-5), and nothing is written.
    pub fn import(
        &mut self,
        proof: &FinalityProof,
        source: &SourceView<'_>,
    ) -> Result<Credit, CrossDomainRefusal> {
        source.verify(proof)?;
        if let Some(previous) = self.guard.entries.get(&proof.source_object) {
            return Err(CrossDomainRefusal::Duplicate {
                object: proof.source_object,
                previous: Box::new(previous.clone()),
            });
        }
        let credit = Credit {
            destination: self.domain,
            source_domain: proof.source_domain,
            source_object: proof.source_object,
            consuming_tx: proof.consuming_tx,
            seq: proof.seq,
            proof_id: proof.proof_id(),
        };
        // The one write: the credit and the guard are the same insert.
        self.guard
            .entries
            .insert(proof.source_object, credit.clone());
        Ok(credit)
    }
}

/// Everything a cross-domain operation can refuse with, each variant mapping to
/// a row of UVO-0015 §3 that is reachable in-process (no variant without a
/// caller, no caller without its variant).
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum CrossDomainRefusal {
    /// The published head does not recompute from the committed state: the
    /// anchor is stale or was never the source's committed head (XR-3, XR-9).
    #[error("the published head {claimed} does not recompute from the committed state (got {recomputed})")]
    HeadMismatch {
        /// The head the view claims.
        claimed: Hash32,
        /// The commitment recomputed from the committed state.
        recomputed: Hash32,
    },
    /// The proof is for another source domain (R-4, XR-10).
    #[error(
        "the proof is for domain {proof}, but the source's committed head is domain {committed}"
    )]
    WrongDomain {
        /// The domain inside the proof.
        proof: DomainId,
        /// The source's committed domain.
        committed: DomainId,
    },
    /// The proof is for another source chain (R-4, XR-10).
    #[error("the proof is for chain {proof}, but the source publishes chain {published}")]
    WrongChain {
        /// The chain inside the proof.
        proof: ChainId,
        /// The source's published chain.
        published: ChainId,
    },
    /// The presented log is not the committed head's applied history, so it
    /// cannot stand for the head (the verifier refuses rather than checking
    /// against an unreliable log).
    #[error("the presented history ({recorded} entries) is not the committed head's applied set ({applied} entries)")]
    HistoryMismatch {
        /// The number of transactions the committed state has applied.
        applied: usize,
        /// The number of transactions the presented log holds.
        recorded: usize,
    },
    /// The proof names an object the source never committed (R-2).
    #[error("the source never committed object {object}")]
    UnknownObject {
        /// The object the proof names.
        object: ObjectId,
    },
    /// The object belongs to another domain (INV-20): it cannot be final on
    /// this source.
    #[error(
        "object {object} belongs to domain {object_domain}, not the source domain {source_domain}"
    )]
    ForeignObject {
        /// The object.
        object: ObjectId,
        /// The domain the object declares.
        object_domain: DomainId,
        /// The source domain.
        source_domain: DomainId,
    },
    /// The object has not left the source's unspent set: it is not final, and
    /// crediting on this proof would reopen the reversal hole (R-3).
    #[error("object {object} has not left the source's unspent set; it is not final")]
    NotFinal {
        /// The object.
        object: ObjectId,
    },
    /// The proof's consuming transaction is not in the committed history — a
    /// reorged, withheld or fabricated consumption (R-2, R-3).
    #[error("consuming transaction {consuming_tx} is not in the source's committed history")]
    UncommittedConsumption {
        /// The transaction the proof names.
        consuming_tx: TxId,
    },
    /// The named transaction is committed but does not consume the named
    /// object (UVO-0015 §4: the proof is falsified).
    #[error("transaction {consuming_tx} does not consume object {object}")]
    DoesNotConsume {
        /// The object the proof names.
        object: ObjectId,
        /// The transaction the proof names.
        consuming_tx: TxId,
    },
    /// The proof's position is not the consuming transaction's position in the
    /// committed history (XR-2).
    #[error("the proof's position {proof} is not the consuming transaction's position {position} in the committed history")]
    SequenceMismatch {
        /// The position inside the proof.
        proof: u64,
        /// The position in the committed history.
        position: u64,
    },
    /// The committed object left the unspent set, but no committed transaction
    /// consumes it: the source cannot emit a verifying proof (a source-side
    /// refusal, never creditable).
    #[error("no committed transaction consumes object {object}, so no proof can be emitted")]
    NoConsumption {
        /// The object.
        object: ObjectId,
    },
    /// A second claim naming an already-guarded source object (R-5, XR-6).
    #[error("object {object} is already guarded: credited by {previous:?}")]
    Duplicate {
        /// The source object id the second claim names (the key of the guard).
        object: ObjectId,
        /// The credit that already holds the key.
        previous: Box<Credit>,
    },
}

/// The objects an instruction leaves spent — the engine's five spend sites
/// (`apply_transfer`, `apply_exchange`, `apply_burn`, `apply_consume`,
/// `apply_redeem`), mirrored so the proof layer reads the same set the engine
/// writes (UVO-0015 §5: reuse, do not re-derive).
fn consumes(body: &TxBody, object: &ObjectId) -> bool {
    match body {
        TxBody::Transfer { inputs, .. } => inputs.contains(object),
        TxBody::Exchange { leg_a, leg_b } => {
            leg_a.inputs.contains(object) || leg_b.inputs.contains(object)
        }
        TxBody::Burn { objects } | TxBody::Consume { objects } | TxBody::Redeem { objects } => {
            objects.contains(object)
        }
        _ => false,
    }
}
