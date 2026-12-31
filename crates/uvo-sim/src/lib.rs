//! UVO-0018 — the deterministic, offline economic simulation harness.
//!
//! A **deterministic, offline harness** runs the UVO transition rules over
//! synthetic agents and measures the economic behaviour of a **rule set** — not
//! of a market. It simulates the **supply side**: how issuance rules, authority
//! (mandates) and domain separation shape the quantity, distribution and
//! movement of value over many steps and many actors. It does **not** model
//! price, demand, market impact or stability.
//!
//! ## The invariant that matters
//!
//! **Same seed + same config ⇒ byte-identical per-step `State::commitment()` and
//! a byte-identical trace.** There is exactly one PRNG, seeded once; the run
//! reads no wall clock, no OS entropy, no network, no filesystem, no FFI and
//! uses **no floating point** — ratios are exact rationals ([`Ratio`]). Time is a
//! field: the harness supplies `Transaction.timestamp` and the engine reads no
//! clock.
//!
//! The transition itself is never reimplemented: every candidate transaction is
//! applied through [`uvo_execution::apply`], and signature validity is modelled
//! with an [`uvo_execution::AuthReport`] exactly as the conformance reference
//! does.

#![forbid(unsafe_code)]

use std::cmp::Ordering;
use std::collections::BTreeMap;

use uvo_authority::{Mandate, Permission, Recipient};
use uvo_execution::{apply, AuthReport, RejectionCode};
use uvo_format::{Decode, Encode, MapReader};
use uvo_state::{IdentitySnapshot, State};
use uvo_transaction::{Output, SignerRef, Transaction, TxBody};
use uvo_types::{
    AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, MandateId, ObjectId, Quantity,
    TxId, UvoError,
};
use uvo_value::{AssetClass, ObjectState};

/// The chain (ledger instance) every modelled transaction belongs to. Constant:
/// the harness simulates one domain on one chain.
fn chain() -> ChainId {
    ChainId::from_bytes([1u8; 32])
}

/// The single device the harness trusts for an identity; derived, not chosen.
fn device_of(identity: EntityId) -> DeviceId {
    DeviceId::from_hash(uvo_crypto::tagged_hash(
        b"UVO/1.0 sim device",
        &[identity.as_bytes()],
    ))
}

/// A device the identity does **not** trust, for the untrusted-device adversary.
fn untrusted_device_of(identity: EntityId) -> DeviceId {
    DeviceId::from_hash(uvo_crypto::tagged_hash(
        b"UVO/1.0 sim untrusted",
        &[identity.as_bytes()],
    ))
}

/// A synthetic HIDE log root for an identity, derived from its id.
fn root_of(identity: EntityId) -> Hash32 {
    uvo_crypto::tagged_hash(b"UVO/1.0 sim root", &[identity.as_bytes()])
}

// ---------------------------------------------------------------------------
// PRNG
// ---------------------------------------------------------------------------

/// A non-cryptographic, fully deterministic PRNG (SplitMix64). Seeded once.
///
/// Determinism, not security, is the requirement — UVO invents no crypto
/// (`AGENTS.md`), and this generator never leaves the run: two `SplitMix64::new`
/// with the same seed yield the same sequence on every machine.
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// Seed the generator. The seed is the only entropy the harness accepts.
    pub fn new(seed: u64) -> Self {
        SplitMix64 { state: seed }
    }

    /// The next 64-bit draw.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n` by a 64-bit draw (`n` MUST be greater than zero).
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "SplitMix64::below requires n > 0");
        self.next_u64() % n
    }
}

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

/// One asset class of the experiment.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClassSpec {
    /// The short human symbol (e.g. `TEST`).
    pub symbol: String,
    /// Decimal places for display; the engine never sees this.
    pub decimals: u8,
    /// The issuer, when the class is issued by an identity.
    pub issuer: Option<EntityId>,
}

/// The issuance rule set — a subset of the axes of UVO-0011 §2.1.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum IssuanceRule {
    /// The issuer emits nothing; supply only ever moves (never grows).
    None,
    /// Every `every` steps, the issuer emits `amount` of the first issuable
    /// class to the first non-issuer actor.
    Fixed {
        /// The step period.
        every: u64,
        /// The amount emitted each period.
        amount: u128,
    },
}

/// A mandate the harness registers at start-up, delegating to an agent.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MandateSpec {
    /// The principal granting the authority.
    pub principal: EntityId,
    /// The delegate (AI agent) receiving it.
    pub agent: EntityId,
    /// The total value the delegate may move.
    pub limit: u128,
    /// When the mandate lapses, if bounded.
    pub expires_at: Option<u64>,
}

/// The deterministic schedule of candidate transactions.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ArrivalProcess {
    /// Seeded transfers: payer, recipient and amount all come from the PRNG.
    Motion {
        /// The inclusive lower bound on a transfer amount.
        lo: u128,
        /// The inclusive upper bound on a transfer amount.
        hi: u128,
    },
    /// An explicit schedule — the worked example of `simulation.md` §7.
    Scripted(Vec<ScriptedStep>),
}

/// One step of a scripted arrival process.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScriptedStep {
    /// The step this entry applies at.
    pub timestamp: u64,
    /// The candidate bodies emitted at that step, in order.
    pub bodies: Vec<ScriptedBody>,
}

/// A scripted candidate body: an issue or a transfer, by amount.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ScriptedBody {
    /// The issuer of `class` emits `amount` to `to`.
    Issue {
        /// The asset class.
        class: AssetClassId,
        /// The recipient.
        to: EntityId,
        /// The amount.
        amount: u128,
    },
    /// `from` sends `amount` of `class` to `to`.
    Transfer {
        /// The asset class.
        class: AssetClassId,
        /// The payer.
        from: EntityId,
        /// The recipient.
        to: EntityId,
        /// The amount.
        amount: u128,
    },
}

/// The experiment's identity: the frozen input of one run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Config {
    /// The single PRNG seed.
    pub seed: u64,
    /// The domain (INV-10).
    pub domain: DomainId,
    /// The asset classes.
    pub classes: Vec<ClassSpec>,
    /// The actor identities (all registered at start-up).
    pub actors: Vec<EntityId>,
    /// The issuance rule.
    pub issuance: IssuanceRule,
    /// The mandate graph registered at start-up.
    pub mandates: Vec<MandateSpec>,
    /// The arrival process.
    pub arrivals: ArrivalProcess,
    /// The number of steps to run.
    pub steps: u64,
}

impl Config {
    /// The frozen identity of the experiment: the SHA-256 of its canonical
    /// encoding. Same config ⇒ same hash ⇒ the run can be named and reproduced.
    pub fn hash(&self) -> Hash32 {
        uvo_crypto::sha256(&uvo_format::to_canonical(self))
    }
}

// ---------------------------------------------------------------------------
// Outputs
// ---------------------------------------------------------------------------

/// An exact rational. Never floating point (INV-15): a value protocol that
/// cannot reproduce the same number on two machines is not deterministic.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ratio {
    /// The numerator.
    pub num: i128,
    /// The denominator.
    pub den: i128,
}

impl Default for Ratio {
    fn default() -> Self {
        Ratio { num: 0, den: 1 }
    }
}

impl Ratio {
    /// Build a ratio verbatim (`den` is not normalised).
    pub fn new(num: i128, den: i128) -> Self {
        Ratio { num, den }
    }

    /// True when the numerator is zero.
    pub fn is_zero(&self) -> bool {
        self.num == 0
    }

    /// The exact value when the denominator divides the numerator.
    pub fn as_integer(&self) -> Option<i128> {
        if self.den != 0 && self.num % self.den == 0 {
            Some(self.num / self.den)
        } else {
            None
        }
    }
}

/// A total order over [`RejectionCode`], so it can key a `BTreeMap`.
///
/// The engine's enum carries `Eq` but not `Ord`, and the orphan rule forbids
/// adding `Ord` to it from this crate; this wrapper supplies the order (by the
/// code's discriminant) and is the map key for [`Metrics::rejection_profile`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RejectionKey(RejectionCode);

impl RejectionKey {
    /// Wrap a code.
    pub fn new(code: RejectionCode) -> Self {
        RejectionKey(code)
    }

    /// The wrapped code.
    pub fn code(self) -> RejectionCode {
        self.0
    }
}

impl PartialOrd for RejectionKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for RejectionKey {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.0 as u8).cmp(&(other.0 as u8))
    }
}

/// The run record of one applied candidate: `(step, tx_id, outcome,
/// RejectionCode?)` plus the state commitment and supply after it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StepRecord {
    /// The step.
    pub step: u64,
    /// The transaction identifier.
    pub tx_id: TxId,
    /// Whether the candidate was accepted.
    pub accepted: bool,
    /// The refusal code, when rejected.
    pub rejection: Option<RejectionCode>,
    /// The state commitment after the candidate.
    pub commitment: Hash32,
    /// The unspent supply per class after the candidate.
    pub supply_by_class: Vec<(AssetClassId, u128)>,
}

/// The outputs measured from a run's trace (§6), plus the descriptive
/// concentration reading of the final state.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Metrics {
    /// Supply per class at the end of the run.
    pub final_supply: BTreeMap<AssetClassId, u128>,
    /// Cumulative issued per class (from the trace).
    pub issued: BTreeMap<AssetClassId, u128>,
    /// Cumulative burned per class (from the trace).
    pub burned: BTreeMap<AssetClassId, u128>,
    /// Accepted transfers.
    pub transfers: u64,
    /// Transfers per period ÷ mean supply — a **proxy**, explicitly not
    /// `MV = PY`, labelled wherever reported.
    pub velocity_proxy: Ratio,
    /// Counts per refusal code.
    pub rejection_profile: BTreeMap<RejectionKey, u64>,
    /// A Gini-style coefficient over balances, per class. **Descriptive only.**
    pub concentration: BTreeMap<AssetClassId, Ratio>,
}

impl Metrics {
    /// Derive the trace-based metrics (§6) from the run trace **alone**. The
    /// `concentration` map is filled by [`run`] from the final state.
    pub fn from_trace(trace: &[StepRecord]) -> Metrics {
        let mut metrics = Metrics::default();
        let mut prev: BTreeMap<AssetClassId, u128> = BTreeMap::new();
        let mut total_sum: i128 = 0;
        for record in trace {
            let mut changed = false;
            for (class, supply) in &record.supply_by_class {
                let supply = *supply;
                let before = prev.get(class).copied().unwrap_or(0);
                if supply > before {
                    *metrics.issued.entry(*class).or_insert(0) += supply - before;
                    changed = true;
                } else if supply < before {
                    *metrics.burned.entry(*class).or_insert(0) += before - supply;
                    changed = true;
                }
                prev.insert(*class, supply);
                metrics.final_supply.insert(*class, supply);
                total_sum += supply as i128;
            }
            if record.accepted && !changed {
                metrics.transfers += 1;
            }
            if let Some(code) = record.rejection {
                *metrics
                    .rejection_profile
                    .entry(RejectionKey::new(code))
                    .or_insert(0) += 1;
            }
        }
        let records = trace.len() as i128;
        let mean = if records > 0 { total_sum / records } else { 0 };
        metrics.velocity_proxy = if mean > 0 {
            Ratio::new(metrics.transfers as i128, mean)
        } else {
            Ratio::new(0, 1)
        };
        metrics
    }

    /// The number of refusals carrying `code`.
    pub fn rejected_by(&self, code: RejectionCode) -> u64 {
        self.rejection_profile
            .get(&RejectionKey::new(code))
            .copied()
            .unwrap_or(0)
    }
}

/// The complete result of one run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RunReport {
    /// The config's content hash (the experiment's identity).
    pub config_hash: Hash32,
    /// The ordered run record.
    pub trace: Vec<StepRecord>,
    /// The final state commitment.
    pub final_commitment: Hash32,
    /// The measured outputs.
    pub metrics: Metrics,
}

/// A refusal by the harness itself (§5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SimError {
    /// `Q_out ≠ Q_in + I − B` for a class at a step (INV-01, INV-19): abort.
    ConservationViolation {
        /// The offending class.
        class: AssetClassId,
        /// The step at which it was detected.
        step: u64,
    },
    /// Two runs of the same config disagreed (INV-05).
    NonDeterministic,
    /// A scripted adversary attempt was accepted, or refused with the wrong
    /// code. `code` is the expected code.
    AdversaryAccepted {
        /// The step of the attempt.
        step: u64,
        /// The code the attempt should have produced.
        code: RejectionCode,
    },
    /// A figure reported as a price, demand or stability was produced.
    OutOfScopeFigure,
}

/// The conservation law `Q_out = Q_in + issued − burned` for one class at one
/// step (§3.6). [`run`] calls it after every accepted transaction and aborts on
/// violation; exposed so a test can prove the checker is not tautological.
pub fn check_conservation(
    class: AssetClassId,
    step: u64,
    supply_before: u128,
    issued: u128,
    burned: u128,
    supply_after: u128,
) -> Result<(), SimError> {
    let expected = supply_before
        .checked_add(issued)
        .and_then(|value| value.checked_sub(burned));
    if expected == Some(supply_after) {
        Ok(())
    } else {
        Err(SimError::ConservationViolation { class, step })
    }
}

/// A Gini-style concentration ratio over the balances of `actors` in one class.
///
/// `gini = Σ_i Σ_j |x_i − x_j| / (2 · n · Σ x_i)`, descriptive only (§6). Returns
/// `0` when no actor holds any of the class.
pub fn concentration(state: &State, class: AssetClassId, actors: &[EntityId]) -> Ratio {
    let balances: Vec<i128> = actors
        .iter()
        .map(|actor| state.balance_of(*actor, class).value() as i128)
        .collect();
    let n = balances.len() as i128;
    let sum: i128 = balances.iter().sum();
    if n == 0 || sum <= 0 {
        return Ratio::new(0, 1);
    }
    let mut pairwise: i128 = 0;
    for left in &balances {
        for right in &balances {
            pairwise += (left - right).abs();
        }
    }
    Ratio::new(pairwise, 2 * n * sum)
}

// ---------------------------------------------------------------------------
// Adversaries
// ---------------------------------------------------------------------------

/// A scripted adversary attempt. `run` builds the concrete transaction against
/// the current state and asserts the resulting code equals [`Self::expected`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AdversaryAttempt {
    /// What the adversary tries to do.
    pub kind: AdversaryKind,
    /// The code the attempt MUST be refused with.
    pub expected: RejectionCode,
}

/// The kinds of adversarial attempt in [`adversary_suite`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AdversaryKind {
    /// Re-submit an already-applied transaction (INV-12).
    Replay,
    /// Spend an object that is already spent (INV-02).
    DoubleSpend,
    /// Spend over a mandate's limit (INV-09).
    MandateOverLimit,
    /// Sign with a device the identity does not trust (INV-08).
    UntrustedDevice,
}

/// The scripted adversary attempts, each paired with its expected
/// [`RejectionCode`]: replay → `Replay`; reuse a spent object → `DoubleSpend`;
/// spend over a mandate limit → `MandateDenied`; an untrusted device →
/// `UntrustedDevice`.
pub fn adversary_suite() -> Vec<AdversaryAttempt> {
    vec![
        AdversaryAttempt {
            kind: AdversaryKind::Replay,
            expected: RejectionCode::Replay,
        },
        AdversaryAttempt {
            kind: AdversaryKind::DoubleSpend,
            expected: RejectionCode::DoubleSpend,
        },
        AdversaryAttempt {
            kind: AdversaryKind::MandateOverLimit,
            expected: RejectionCode::MandateDenied,
        },
        AdversaryAttempt {
            kind: AdversaryKind::UntrustedDevice,
            expected: RejectionCode::UntrustedDevice,
        },
    ]
}

// ---------------------------------------------------------------------------
// The engine-facing helpers
// ---------------------------------------------------------------------------

/// Apply a transaction with every declared signer marked verified (modelled
/// signature validity, §3.3) and return the next state or the refusal code.
fn process(state: &State, tx: &Transaction) -> Result<State, RejectionCode> {
    let mut auth = AuthReport::new();
    for signer in &tx.signers {
        auth.mark_verified(signer.identity, signer.device);
    }
    apply(state, tx, &auth).map_err(|rejection| rejection.code)
}

/// Select unspent objects of `owner` of `class` whose total covers `amount`.
/// Objects are visited in id order, so the selection is deterministic.
fn select_inputs(
    state: &State,
    owner: EntityId,
    class: AssetClassId,
    amount: u128,
) -> Option<(Vec<ObjectId>, u128)> {
    if amount == 0 {
        return None;
    }
    let mut ids = Vec::new();
    let mut total: u128 = 0;
    for object in state.objects.values() {
        if object.owner == owner && object.asset == class && object.state == ObjectState::Unspent {
            ids.push(object.id);
            total += object.amount.value();
            if total >= amount {
                break;
            }
        }
    }
    if total >= amount {
        Some((ids, total))
    } else {
        None
    }
}

/// Build a transfer body that sends `amount` from `from` to `to`, returning the
/// body and the cover total (the input sum, ≥ `amount`).
fn transfer_body(
    state: &State,
    class: AssetClassId,
    from: EntityId,
    to: EntityId,
    amount: u128,
) -> Option<(TxBody, u128)> {
    let (inputs, total) = select_inputs(state, from, class, amount)?;
    let mut outputs = vec![Output {
        to,
        amount: Quantity::new(amount),
    }];
    let change = total - amount;
    if change > 0 {
        outputs.push(Output {
            to: from,
            amount: Quantity::new(change),
        });
    }
    Some((
        TxBody::Transfer {
            inputs,
            outputs,
            memo: None,
        },
        total,
    ))
}

/// Materialise one adversary attempt against the current state, or `None` when
/// the world does not yet contain what the attempt needs.
fn build_adversary(
    state: &State,
    kind: AdversaryKind,
    accepted: &[Transaction],
    class_ids: &[AssetClassId],
    actors: &[EntityId],
    step: u64,
    nonce: u64,
) -> Option<Transaction> {
    let body_signers = |body: TxBody, signers: Vec<SignerRef>| Transaction {
        domain: state.domain,
        chain: chain(),
        timestamp: step,
        nonce,
        body,
        signers,
    };
    match kind {
        AdversaryKind::Replay => accepted.last().cloned(),
        AdversaryKind::DoubleSpend => {
            let spent = state
                .objects
                .values()
                .find(|object| object.state == ObjectState::Spent)?;
            let to = actors.first().copied()?;
            let body = TxBody::Transfer {
                inputs: vec![spent.id],
                outputs: vec![Output {
                    to,
                    amount: spent.amount,
                }],
                memo: None,
            };
            Some(body_signers(
                body,
                vec![SignerRef {
                    identity: to,
                    device: device_of(to),
                }],
            ))
        }
        AdversaryKind::MandateOverLimit => {
            let mandate = state.mandates.values().next()?;
            let limit = mandate.limit?.value();
            let asset = mandate.asset?;
            let principal = mandate.principal;
            let over = limit.checked_add(1)?;
            let object = state.objects.values().find(|object| {
                object.owner == principal
                    && object.asset == asset
                    && object.state == ObjectState::Unspent
                    && object.amount.value() >= over
            })?;
            let third = actors.iter().copied().find(|actor| *actor != principal)?;
            let mut outputs = vec![Output {
                to: third,
                amount: Quantity::new(over),
            }];
            let change = object.amount.value() - over;
            if change > 0 {
                outputs.push(Output {
                    to: principal,
                    amount: Quantity::new(change),
                });
            }
            let body = TxBody::Transfer {
                inputs: vec![object.id],
                outputs,
                memo: None,
            };
            Some(body_signers(
                body,
                vec![SignerRef {
                    identity: mandate.delegate,
                    device: device_of(mandate.delegate),
                }],
            ))
        }
        AdversaryKind::UntrustedDevice => {
            let actor = *actors.first()?;
            let asset = *class_ids.first()?;
            let body = TxBody::Issue {
                asset,
                to: actor,
                amount: Quantity::new(1),
            };
            Some(body_signers(
                body,
                vec![SignerRef {
                    identity: actor,
                    device: untrusted_device_of(actor),
                }],
            ))
        }
    }
}

// ---------------------------------------------------------------------------
// The driver
// ---------------------------------------------------------------------------

/// The mutable state of one run.
struct Driver {
    domain: DomainId,
    classes: Vec<(AssetClassId, Option<EntityId>)>,
    actors: Vec<EntityId>,
    rng: SplitMix64,
    nonce: u64,
    state: State,
    trace: Vec<StepRecord>,
    accepted: Vec<Transaction>,
    issued: BTreeMap<AssetClassId, u128>,
    burned: BTreeMap<AssetClassId, u128>,
}

impl Driver {
    /// The supply of every class right now, in class order.
    fn supply_map(&self) -> Vec<(AssetClassId, u128)> {
        self.classes
            .iter()
            .map(|(id, _)| (*id, self.state.total_supply(*id).value()))
            .collect()
    }

    /// Build, apply and record one candidate transaction.
    fn record(&mut self, step: u64, body: TxBody, signers: Vec<SignerRef>) -> Result<(), SimError> {
        self.nonce += 1;
        let tx = Transaction {
            domain: self.domain,
            chain: chain(),
            timestamp: step,
            nonce: self.nonce,
            body,
            signers,
        };
        let before = self.supply_map();
        let tx_id = tx.id();
        let (accepted, rejection) = match process(&self.state, &tx) {
            Ok(next) => {
                self.state = next;
                (true, None)
            }
            Err(code) => (false, Some(code)),
        };
        let after = self.supply_map();
        if accepted {
            for (class, supply) in &after {
                let supply = *supply;
                let prior = before
                    .iter()
                    .find(|(id, _)| id == class)
                    .map(|(_, value)| *value)
                    .unwrap_or(0);
                let issued = supply.saturating_sub(prior);
                let burned = prior.saturating_sub(supply);
                if issued > 0 {
                    *self.issued.entry(*class).or_insert(0) += issued;
                }
                if burned > 0 {
                    *self.burned.entry(*class).or_insert(0) += burned;
                }
                check_conservation(*class, step, prior, issued, burned, supply)?;
            }
            self.accepted.push(tx);
        }
        let commitment = self.state.commitment();
        self.trace.push(StepRecord {
            step,
            tx_id,
            accepted,
            rejection,
            commitment,
            supply_by_class: after,
        });
        Ok(())
    }

    /// Materialise and apply one adversary attempt, asserting its refusal code.
    fn record_adversary(&mut self, step: u64, attempt: AdversaryAttempt) -> Result<(), SimError> {
        let class_ids: Vec<AssetClassId> = self.classes.iter().map(|(id, _)| *id).collect();
        let Some(tx) = build_adversary(
            &self.state,
            attempt.kind,
            &self.accepted,
            &class_ids,
            &self.actors,
            step,
            self.nonce + 1,
        ) else {
            return Ok(());
        };
        self.nonce += 1;
        let outcome = process(&self.state, &tx);
        let commitment = self.state.commitment();
        let supply = self.supply_map();
        match outcome {
            Ok(next) => {
                // An attempt that "succeeded" fails the run (§3.6).
                self.state = next;
                self.trace.push(StepRecord {
                    step,
                    tx_id: tx.id(),
                    accepted: true,
                    rejection: None,
                    commitment: self.state.commitment(),
                    supply_by_class: self.supply_map(),
                });
                Err(SimError::AdversaryAccepted {
                    step,
                    code: attempt.expected,
                })
            }
            Err(code) => {
                self.trace.push(StepRecord {
                    step,
                    tx_id: tx.id(),
                    accepted: false,
                    rejection: Some(code),
                    commitment,
                    supply_by_class: supply,
                });
                if code != attempt.expected {
                    Err(SimError::AdversaryAccepted { step, code })
                } else {
                    Ok(())
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// run
// ---------------------------------------------------------------------------

/// Run one experiment. Deterministic: the same `Config` yields the same
/// [`RunReport`], byte for byte, on every machine.
pub fn run(config: &Config) -> Result<RunReport, SimError> {
    let mut state = State::new(config.domain);
    let mut classes: Vec<(AssetClassId, Option<EntityId>)> = Vec::new();
    for spec in &config.classes {
        state.register_asset(AssetClass::new(
            &spec.symbol,
            spec.decimals,
            spec.issuer,
            config.domain,
        ));
        classes.push((
            AssetClass::derive_id(&spec.symbol, spec.decimals, spec.issuer, config.domain),
            spec.issuer,
        ));
    }
    for actor in &config.actors {
        state.identities.insert(
            *actor,
            IdentitySnapshot {
                root: root_of(*actor),
                devices: vec![device_of(*actor)],
                epoch: 0,
            },
        );
    }
    // Register the mandate graph through the engine (a `Delegate` application).
    for (index, spec) in config.mandates.iter().enumerate() {
        let mandate = Mandate {
            id: MandateId::ZERO,
            principal: spec.principal,
            delegate: spec.agent,
            permissions: vec![Permission::Transfer],
            limit: Some(Quantity::new(spec.limit)),
            asset: classes.first().map(|(id, _)| *id),
            domain: config.domain,
            recipients: Recipient::Any,
            valid_from: 0,
            expires_at: spec.expires_at,
            nonce: index as u64 + 1,
            delegatable: false,
            parent: None,
        }
        .with_id();
        let tx = Transaction {
            domain: config.domain,
            chain: chain(),
            timestamp: 0,
            nonce: index as u64 + 1,
            body: TxBody::Delegate { mandate },
            signers: vec![SignerRef {
                identity: spec.principal,
                device: device_of(spec.principal),
            }],
        };
        if let Ok(next) = process(&state, &tx) {
            state = next;
        }
    }

    let mut driver = Driver {
        domain: config.domain,
        classes,
        actors: config.actors.clone(),
        rng: SplitMix64::new(config.seed),
        nonce: 0,
        state,
        trace: Vec::new(),
        accepted: Vec::new(),
        issued: BTreeMap::new(),
        burned: BTreeMap::new(),
    };

    for step in 0..config.steps {
        // Issuance.
        if let IssuanceRule::Fixed { every, amount } = config.issuance {
            if every != 0 && step % every == 0 {
                if let Some((class, issuer)) = driver
                    .classes
                    .iter()
                    .find(|(_, issuer)| issuer.is_some())
                    .map(|(id, issuer)| (*id, issuer.expect("issuer is set")))
                {
                    let to = driver
                        .actors
                        .iter()
                        .copied()
                        .find(|actor| *actor != issuer)
                        .unwrap_or(issuer);
                    driver.record(
                        step,
                        TxBody::Issue {
                            asset: class,
                            to,
                            amount: Quantity::new(amount),
                        },
                        vec![SignerRef {
                            identity: issuer,
                            device: device_of(issuer),
                        }],
                    )?;
                }
            }
        }
        // Arrivals.
        match &config.arrivals {
            ArrivalProcess::Motion { lo, hi } => {
                let count = driver.actors.len() as u64;
                if count > 0 {
                    let payer = driver.actors[driver.rng.below(count) as usize];
                    let recipient = driver.actors[driver.rng.below(count) as usize];
                    let span = if hi >= lo { hi - lo } else { 0 };
                    let amount = lo + (driver.rng.next_u64() as u128) % (span + 1);
                    if let Some((class, _)) = driver.classes.first().copied() {
                        if let Some((body, _)) =
                            transfer_body(&driver.state, class, payer, recipient, amount)
                        {
                            driver.record(
                                step,
                                body,
                                vec![SignerRef {
                                    identity: payer,
                                    device: device_of(payer),
                                }],
                            )?;
                        }
                    }
                }
            }
            ArrivalProcess::Scripted(script) => {
                let bodies: Vec<ScriptedBody> = script
                    .iter()
                    .filter(|entry| entry.timestamp == step)
                    .flat_map(|entry| entry.bodies.clone())
                    .collect();
                for body in bodies {
                    match body {
                        ScriptedBody::Issue { class, to, amount } => {
                            let issuer = driver
                                .classes
                                .iter()
                                .find(|(id, _)| *id == class)
                                .and_then(|(_, issuer)| *issuer);
                            if let Some(issuer) = issuer {
                                driver.record(
                                    step,
                                    TxBody::Issue {
                                        asset: class,
                                        to,
                                        amount: Quantity::new(amount),
                                    },
                                    vec![SignerRef {
                                        identity: issuer,
                                        device: device_of(issuer),
                                    }],
                                )?;
                            }
                        }
                        ScriptedBody::Transfer {
                            class,
                            from,
                            to,
                            amount,
                        } => {
                            if let Some((body, _)) =
                                transfer_body(&driver.state, class, from, to, amount)
                            {
                                driver.record(
                                    step,
                                    body,
                                    vec![SignerRef {
                                        identity: from,
                                        device: device_of(from),
                                    }],
                                )?;
                            }
                        }
                    }
                }
            }
        }
        // Adversaries.
        for attempt in adversary_suite() {
            driver.record_adversary(step, attempt)?;
        }
    }

    let final_commitment = driver.state.commitment();
    let mut metrics = Metrics::from_trace(&driver.trace);
    for (class, _) in &driver.classes {
        metrics
            .concentration
            .insert(*class, concentration(&driver.state, *class, &driver.actors));
    }
    Ok(RunReport {
        config_hash: config.hash(),
        trace: driver.trace,
        final_commitment,
        metrics,
    })
}

// ---------------------------------------------------------------------------
// Encoding
// ---------------------------------------------------------------------------

impl Encode for ClassSpec {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(3);
        encoder.uint(1);
        self.symbol.encode(encoder);
        encoder.uint(2);
        encoder.uint(self.decimals as u64);
        encoder.uint(3);
        self.issuer.encode(encoder);
    }
}

impl Decode for ClassSpec {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut symbol = None;
        let mut decimals = None;
        let mut issuer = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => symbol = Some(String::decode(decoder)?),
                2 => decimals = Some(decoder.uint()? as u8),
                3 => issuer = Some(Option::<EntityId>::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown ClassSpec field")),
            }
        }
        reader.finish()?;
        Ok(ClassSpec {
            symbol: symbol.ok_or(UvoError::MissingField("ClassSpec.symbol"))?,
            decimals: decimals.ok_or(UvoError::MissingField("ClassSpec.decimals"))?,
            issuer: issuer.ok_or(UvoError::MissingField("ClassSpec.issuer"))?,
        })
    }
}

impl Encode for IssuanceRule {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        match self {
            IssuanceRule::None => {
                encoder.map(1);
                encoder.uint(1);
                encoder.uint(0);
            }
            IssuanceRule::Fixed { every, amount } => {
                encoder.map(3);
                encoder.uint(1);
                encoder.uint(1);
                encoder.uint(2);
                encoder.uint(*every);
                encoder.uint(3);
                encoder.u128(*amount);
            }
        }
    }
}

impl Decode for IssuanceRule {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut tag = None;
        let mut every = None;
        let mut amount = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => tag = Some(decoder.uint()?),
                2 => every = Some(decoder.uint()?),
                3 => amount = Some(decoder.u128()?),
                _ => return Err(UvoError::Malformed("unknown IssuanceRule field")),
            }
        }
        reader.finish()?;
        match tag.ok_or(UvoError::MissingField("IssuanceRule.tag"))? {
            0 => Ok(IssuanceRule::None),
            1 => Ok(IssuanceRule::Fixed {
                every: every.ok_or(UvoError::MissingField("IssuanceRule.every"))?,
                amount: amount.ok_or(UvoError::MissingField("IssuanceRule.amount"))?,
            }),
            _ => Err(UvoError::Malformed("unknown IssuanceRule kind")),
        }
    }
}

impl Encode for MandateSpec {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(4);
        encoder.uint(1);
        self.principal.encode(encoder);
        encoder.uint(2);
        self.agent.encode(encoder);
        encoder.uint(3);
        encoder.u128(self.limit);
        encoder.uint(4);
        self.expires_at.encode(encoder);
    }
}

impl Decode for MandateSpec {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut principal = None;
        let mut agent = None;
        let mut limit = None;
        let mut expires_at = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => principal = Some(EntityId::decode(decoder)?),
                2 => agent = Some(EntityId::decode(decoder)?),
                3 => limit = Some(decoder.u128()?),
                4 => expires_at = Some(Option::<u64>::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown MandateSpec field")),
            }
        }
        reader.finish()?;
        Ok(MandateSpec {
            principal: principal.ok_or(UvoError::MissingField("MandateSpec.principal"))?,
            agent: agent.ok_or(UvoError::MissingField("MandateSpec.agent"))?,
            limit: limit.ok_or(UvoError::MissingField("MandateSpec.limit"))?,
            expires_at: expires_at.ok_or(UvoError::MissingField("MandateSpec.expires_at"))?,
        })
    }
}

impl Encode for ScriptedBody {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        match self {
            ScriptedBody::Issue { class, to, amount } => {
                encoder.map(4);
                encoder.uint(1);
                encoder.uint(0);
                encoder.uint(2);
                class.encode(encoder);
                encoder.uint(3);
                to.encode(encoder);
                encoder.uint(4);
                encoder.u128(*amount);
            }
            ScriptedBody::Transfer {
                class,
                from,
                to,
                amount,
            } => {
                encoder.map(5);
                encoder.uint(1);
                encoder.uint(1);
                encoder.uint(2);
                class.encode(encoder);
                encoder.uint(3);
                from.encode(encoder);
                encoder.uint(4);
                to.encode(encoder);
                encoder.uint(5);
                encoder.u128(*amount);
            }
        }
    }
}

impl Decode for ScriptedBody {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut tag = None;
        let mut class = None;
        let mut first = None;
        let mut second = None;
        let mut amount = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => tag = Some(decoder.uint()?),
                2 => class = Some(AssetClassId::decode(decoder)?),
                3 => first = Some(EntityId::decode(decoder)?),
                4 => {
                    // Field 4 is an amount for an issue and a recipient for a
                    // transfer; its type follows from the tag (read first).
                    match tag.ok_or(UvoError::MissingField("ScriptedBody.tag"))? {
                        0 => amount = Some(decoder.u128()?),
                        1 => second = Some(EntityId::decode(decoder)?),
                        _ => return Err(UvoError::Malformed("unknown ScriptedBody kind")),
                    }
                }
                5 => amount = Some(decoder.u128()?),
                _ => return Err(UvoError::Malformed("unknown ScriptedBody field")),
            }
        }
        reader.finish()?;
        let class = class.ok_or(UvoError::MissingField("ScriptedBody.class"))?;
        let amount = amount.ok_or(UvoError::MissingField("ScriptedBody.amount"))?;
        match tag.ok_or(UvoError::MissingField("ScriptedBody.tag"))? {
            0 => Ok(ScriptedBody::Issue {
                class,
                to: first.ok_or(UvoError::MissingField("ScriptedBody.to"))?,
                amount,
            }),
            1 => Ok(ScriptedBody::Transfer {
                class,
                from: first.ok_or(UvoError::MissingField("ScriptedBody.from"))?,
                to: second.ok_or(UvoError::MissingField("ScriptedBody.to"))?,
                amount,
            }),
            _ => Err(UvoError::Malformed("unknown ScriptedBody kind")),
        }
    }
}

impl Encode for ScriptedStep {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(2);
        encoder.uint(1);
        encoder.uint(self.timestamp);
        encoder.uint(2);
        self.bodies.encode(encoder);
    }
}

impl Decode for ScriptedStep {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut timestamp = None;
        let mut bodies = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => timestamp = Some(decoder.uint()?),
                2 => bodies = Some(Vec::<ScriptedBody>::decode(decoder)?),
                _ => return Err(UvoError::Malformed("unknown ScriptedStep field")),
            }
        }
        reader.finish()?;
        Ok(ScriptedStep {
            timestamp: timestamp.ok_or(UvoError::MissingField("ScriptedStep.timestamp"))?,
            bodies: bodies.ok_or(UvoError::MissingField("ScriptedStep.bodies"))?,
        })
    }
}

impl Encode for ArrivalProcess {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        match self {
            ArrivalProcess::Motion { lo, hi } => {
                encoder.map(3);
                encoder.uint(1);
                encoder.uint(0);
                encoder.uint(2);
                encoder.u128(*lo);
                encoder.uint(3);
                encoder.u128(*hi);
            }
            ArrivalProcess::Scripted(steps) => {
                encoder.map(2);
                encoder.uint(1);
                encoder.uint(1);
                encoder.uint(2);
                steps.encode(encoder);
            }
        }
    }
}

impl Decode for ArrivalProcess {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut tag = None;
        let mut lo = None;
        let mut hi = None;
        let mut steps = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => tag = Some(decoder.uint()?),
                2 => match tag.ok_or(UvoError::MissingField("ArrivalProcess.tag"))? {
                    0 => lo = Some(decoder.u128()?),
                    1 => steps = Some(Vec::<ScriptedStep>::decode(decoder)?),
                    _ => return Err(UvoError::Malformed("unknown ArrivalProcess kind")),
                },
                3 => hi = Some(decoder.u128()?),
                _ => return Err(UvoError::Malformed("unknown ArrivalProcess field")),
            }
        }
        match tag.ok_or(UvoError::MissingField("ArrivalProcess.tag"))? {
            0 => Ok(ArrivalProcess::Motion {
                lo: lo.ok_or(UvoError::MissingField("ArrivalProcess.lo"))?,
                hi: hi.ok_or(UvoError::MissingField("ArrivalProcess.hi"))?,
            }),
            1 => Ok(ArrivalProcess::Scripted(
                steps.ok_or(UvoError::MissingField("ArrivalProcess.steps"))?,
            )),
            _ => Err(UvoError::Malformed("unknown ArrivalProcess kind")),
        }
    }
}

impl Encode for Config {
    fn encode(&self, encoder: &mut uvo_format::Encoder) {
        encoder.map(8);
        encoder.uint(1);
        encoder.uint(self.seed);
        encoder.uint(2);
        self.domain.encode(encoder);
        encoder.uint(3);
        self.classes.encode(encoder);
        encoder.uint(4);
        self.actors.encode(encoder);
        encoder.uint(5);
        self.issuance.encode(encoder);
        encoder.uint(6);
        self.mandates.encode(encoder);
        encoder.uint(7);
        self.arrivals.encode(encoder);
        encoder.uint(8);
        encoder.uint(self.steps);
    }
}

impl Decode for Config {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut seed = None;
        let mut domain = None;
        let mut classes = None;
        let mut actors = None;
        let mut issuance = None;
        let mut mandates = None;
        let mut arrivals = None;
        let mut steps = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => seed = Some(decoder.uint()?),
                2 => domain = Some(DomainId::decode(decoder)?),
                3 => classes = Some(Vec::<ClassSpec>::decode(decoder)?),
                4 => actors = Some(Vec::<EntityId>::decode(decoder)?),
                5 => issuance = Some(IssuanceRule::decode(decoder)?),
                6 => mandates = Some(Vec::<MandateSpec>::decode(decoder)?),
                7 => arrivals = Some(ArrivalProcess::decode(decoder)?),
                8 => steps = Some(decoder.uint()?),
                _ => return Err(UvoError::Malformed("unknown Config field")),
            }
        }
        reader.finish()?;
        Ok(Config {
            seed: seed.ok_or(UvoError::MissingField("Config.seed"))?,
            domain: domain.ok_or(UvoError::MissingField("Config.domain"))?,
            classes: classes.ok_or(UvoError::MissingField("Config.classes"))?,
            actors: actors.ok_or(UvoError::MissingField("Config.actors"))?,
            issuance: issuance.ok_or(UvoError::MissingField("Config.issuance"))?,
            mandates: mandates.ok_or(UvoError::MissingField("Config.mandates"))?,
            arrivals: arrivals.ok_or(UvoError::MissingField("Config.arrivals"))?,
            steps: steps.ok_or(UvoError::MissingField("Config.steps"))?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix64_is_deterministic() {
        let mut a = SplitMix64::new(42);
        let mut b = SplitMix64::new(42);
        for _ in 0..16 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut c = SplitMix64::new(43);
        assert_ne!(SplitMix64::new(42).next_u64(), c.next_u64());
    }

    #[test]
    fn splitmix64_below_is_in_range() {
        let mut rng = SplitMix64::new(7);
        for modulus in [1u64, 2, 10, 1000] {
            for _ in 0..32 {
                assert!(rng.below(modulus) < modulus);
            }
        }
    }

    #[test]
    #[should_panic(expected = "n > 0")]
    fn splitmix64_below_zero_panics() {
        SplitMix64::new(1).below(0);
    }

    #[test]
    fn config_hash_is_stable_and_seed_sensitive() {
        let base = Config {
            seed: 1,
            domain: DomainId::from_bytes([3u8; 32]),
            classes: vec![ClassSpec {
                symbol: "TEST".to_owned(),
                decimals: 0,
                issuer: Some(EntityId::from_bytes([1u8; 32])),
            }],
            actors: vec![EntityId::from_bytes([1u8; 32])],
            issuance: IssuanceRule::None,
            mandates: vec![],
            arrivals: ArrivalProcess::Motion { lo: 1, hi: 2 },
            steps: 3,
        };
        assert_eq!(base.hash(), base.clone().hash());
        let mut other = base.clone();
        other.seed = 2;
        assert_ne!(base.hash(), other.hash());
    }

    #[test]
    fn config_roundtrips_through_canonical_bytes() {
        let config = Config {
            seed: 9,
            domain: DomainId::from_bytes([4u8; 32]),
            classes: vec![
                ClassSpec {
                    symbol: "TEST".to_owned(),
                    decimals: 2,
                    issuer: Some(EntityId::from_bytes([1u8; 32])),
                },
                ClassSpec {
                    symbol: "FREE".to_owned(),
                    decimals: 0,
                    issuer: None,
                },
            ],
            actors: vec![
                EntityId::from_bytes([1u8; 32]),
                EntityId::from_bytes([2u8; 32]),
            ],
            issuance: IssuanceRule::Fixed {
                every: 2,
                amount: 12345678901234567890,
            },
            mandates: vec![MandateSpec {
                principal: EntityId::from_bytes([2u8; 32]),
                agent: EntityId::from_bytes([3u8; 32]),
                limit: 50,
                expires_at: Some(99),
            }],
            arrivals: ArrivalProcess::Scripted(vec![ScriptedStep {
                timestamp: 0,
                bodies: vec![ScriptedBody::Issue {
                    class: AssetClassId::from_bytes([5u8; 32]),
                    to: EntityId::from_bytes([2u8; 32]),
                    amount: 1000,
                }],
            }]),
            steps: 4,
        };
        let bytes = uvo_format::to_canonical(&config);
        let decoded: Config = uvo_format::from_canonical(&bytes).expect("roundtrip");
        assert_eq!(config, decoded);
    }

    #[test]
    fn ratio_arithmetic() {
        let half = Ratio::new(1, 2);
        assert!(!half.is_zero());
        assert_eq!(half.as_integer(), None);
        assert_eq!(Ratio::new(4, 2).as_integer(), Some(2));
        assert_eq!(Ratio::default(), Ratio::new(0, 1));
        assert!(Ratio::default().is_zero());
    }

    // -----------------------------------------------------------------------
    // The crate-private engine helpers and the run driver's counters, pinned.
    //
    // `select_inputs`, `transfer_body` and `build_adversary` are not exported,
    // and `Driver::record` is only reachable through `run`; these unit tests
    // reach them directly, so every comparison and arithmetic operator in them
    // has a falsifiable, frozen assertion behind it.
    // -----------------------------------------------------------------------

    use uvo_value::ValueObject;

    fn sim_domain() -> DomainId {
        DomainId::from_bytes([9u8; 32])
    }

    fn class_of(symbol: &str, issuer: Option<EntityId>) -> AssetClassId {
        AssetClass::derive_id(symbol, 0, issuer, sim_domain())
    }

    fn make_object(
        id: u8,
        owner: EntityId,
        asset: AssetClassId,
        amount: u128,
        state: ObjectState,
    ) -> (ObjectId, ValueObject) {
        let oid = ObjectId::from_bytes([id; 32]);
        (
            oid,
            ValueObject {
                id: oid,
                asset,
                amount: Quantity::new(amount),
                owner,
                domain: sim_domain(),
                lock: None,
                state,
                created_by: TxId::from_bytes([0u8; 32]),
                index: 0,
            },
        )
    }

    #[test]
    fn select_inputs_pins_the_predicate_and_the_cover() {
        let me = EntityId::from_bytes([2u8; 32]);
        let other = EntityId::from_bytes([3u8; 32]);
        let c1 = class_of("TEST", Some(EntityId::from_bytes([1u8; 32])));
        let c2 = class_of("FREE", None);

        // (a) Nothing owned by `me` of `c1` that is unspent: a spent object, a
        //     wrong-class object and another owner's object must all be
        //     excluded. Relaxing either `&&` to `||` matches one of them.
        let mut state = State::new(sim_domain());
        for (id, owner, asset, st) in [
            (1u8, me, c1, ObjectState::Spent),
            (2u8, me, c2, ObjectState::Unspent),
            (3u8, other, c1, ObjectState::Unspent),
        ] {
            let (oid, object) = make_object(id, owner, asset, 5, st);
            state.objects.insert(oid, object);
        }
        assert_eq!(
            select_inputs(&state, me, c1, 1),
            None,
            "only owner==me AND asset==c1 AND unspent may match"
        );

        // (b) The scan accumulates until the cover is reached, then stops.
        let mut state = State::new(sim_domain());
        let (a, oa) = make_object(1, me, c1, 5, ObjectState::Unspent);
        let (b, ob) = make_object(2, me, c1, 5, ObjectState::Unspent);
        state.objects.insert(a, oa);
        state.objects.insert(b, ob);
        assert_eq!(select_inputs(&state, me, c1, 8), Some((vec![a, b], 10)));
        // No partial cover, and a zero request is refused outright.
        assert_eq!(select_inputs(&state, me, c1, 11), None);
        assert_eq!(select_inputs(&state, me, c1, 0), None);
    }

    #[test]
    fn transfer_body_omits_a_zero_change_output() {
        let me = EntityId::from_bytes([2u8; 32]);
        let you = EntityId::from_bytes([3u8; 32]);
        let c1 = class_of("TEST", Some(EntityId::from_bytes([1u8; 32])));
        let mut state = State::new(sim_domain());
        let (oid, object) = make_object(1, me, c1, 100, ObjectState::Unspent);
        state.objects.insert(oid, object);

        // Exact cover: change == 0, so exactly one output (a `>= 0` guard adds a
        // spurious zero-amount change output).
        let (body, total) = transfer_body(&state, c1, me, you, 100).expect("covered");
        assert_eq!(total, 100);
        match body {
            TxBody::Transfer {
                inputs, outputs, ..
            } => {
                assert_eq!(inputs, vec![oid]);
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].to, you);
                assert_eq!(outputs[0].amount.value(), 100);
            }
            _ => panic!("expected a transfer body"),
        }

        // Over-cover: the change output is present, after the payment.
        let (body, total) = transfer_body(&state, c1, me, you, 30).expect("covered");
        assert_eq!(total, 100);
        match body {
            TxBody::Transfer { outputs, .. } => {
                assert_eq!(outputs.len(), 2);
                assert_eq!(outputs[0].to, you);
                assert_eq!(outputs[0].amount.value(), 30);
                assert_eq!(outputs[1].to, me);
                assert_eq!(outputs[1].amount.value(), 70);
            }
            _ => panic!("expected a transfer body"),
        }
    }

    fn over_limit_mandate(principal: EntityId, delegate: EntityId, asset: AssetClassId) -> Mandate {
        Mandate {
            id: MandateId::ZERO,
            principal,
            delegate,
            permissions: vec![Permission::Transfer],
            // limit 10, so the over-limit amount is exactly 11.
            limit: Some(Quantity::new(10)),
            asset: Some(asset),
            domain: sim_domain(),
            recipients: Recipient::Any,
            valid_from: 0,
            expires_at: None,
            nonce: 1,
            delegatable: false,
            parent: None,
        }
        .with_id()
    }

    #[test]
    fn build_adversary_pins_the_mandate_over_limit_object() {
        let p = EntityId::from_bytes([2u8; 32]);
        let t = EntityId::from_bytes([3u8; 32]);
        let c1 = class_of("TEST", Some(EntityId::from_bytes([1u8; 32])));
        let c2 = class_of("FREE", None);
        let m = over_limit_mandate(p, t, c1);

        // (a) The principal owns nothing, so the attempt cannot be built. Each
        //     object below matches exactly one relaxed `&&`.
        let mut state = State::new(sim_domain());
        for (id, owner, asset, st) in [
            (1u8, t, c1, ObjectState::Unspent),
            (2u8, t, c2, ObjectState::Unspent),
            (3u8, t, c2, ObjectState::Spent),
        ] {
            let (oid, object) = make_object(id, owner, asset, 11, st);
            state.objects.insert(oid, object);
        }
        state.mandates.insert(m.id, m.clone());
        assert!(
            build_adversary(
                &state,
                AdversaryKind::MandateOverLimit,
                &[],
                &[c1],
                &[p, t],
                0,
                1,
            )
            .is_none(),
            "no principal object exists, so no attempt may be built"
        );

        // (b) The principal owns exactly `over`: the change is zero, so one
        //     output (a `>= 0` guard adds a spurious zero change output).
        let mut state = State::new(sim_domain());
        let (oid, object) = make_object(4, p, c1, 11, ObjectState::Unspent);
        state.objects.insert(oid, object);
        state.mandates.insert(m.id, m.clone());
        let tx = build_adversary(
            &state,
            AdversaryKind::MandateOverLimit,
            &[],
            &[c1],
            &[p, t],
            0,
            1,
        )
        .expect("the principal's object covers the over-limit amount");
        match tx.body {
            TxBody::Transfer {
                inputs, outputs, ..
            } => {
                assert_eq!(inputs, vec![oid]);
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].to, t);
                assert_eq!(outputs[0].amount.value(), 11);
            }
            _ => panic!("expected a transfer body"),
        }
    }

    #[test]
    fn record_pins_the_issue_and_burn_counters() {
        let issuer = EntityId::from_bytes([1u8; 32]);
        let to = EntityId::from_bytes([2u8; 32]);
        let c1 = class_of("TEST", Some(issuer));
        let c2 = class_of("FREE", None);

        let mut state = State::new(sim_domain());
        state.register_asset(AssetClass::new("TEST", 0, Some(issuer), sim_domain()));
        state.register_asset(AssetClass::new("FREE", 0, None, sim_domain()));
        for id in [issuer, to] {
            state.identities.insert(
                id,
                IdentitySnapshot {
                    root: root_of(id),
                    devices: vec![device_of(id)],
                    epoch: 0,
                },
            );
        }
        let mut driver = Driver {
            domain: sim_domain(),
            // A class that is never issued, so an `issued >= 0` mutant would
            // create a spurious zero entry for it.
            classes: vec![(c1, Some(issuer)), (c2, None)],
            actors: vec![issuer, to],
            rng: SplitMix64::new(0),
            nonce: 0,
            state,
            trace: Vec::new(),
            accepted: Vec::new(),
            issued: BTreeMap::new(),
            burned: BTreeMap::new(),
        };
        let issuer_signs = || {
            vec![SignerRef {
                identity: issuer,
                device: device_of(issuer),
            }]
        };

        // Two issues accumulate the issued counter and never touch burned.
        driver
            .record(
                0,
                TxBody::Issue {
                    asset: c1,
                    to,
                    amount: Quantity::new(500),
                },
                issuer_signs(),
            )
            .expect("issue applies");
        driver
            .record(
                1,
                TxBody::Issue {
                    asset: c1,
                    to,
                    amount: Quantity::new(500),
                },
                issuer_signs(),
            )
            .expect("issue applies");
        assert_eq!(driver.issued.get(&c1), Some(&1000));
        assert_eq!(
            driver.issued.get(&c2),
            None,
            "a class that never issued must not gain a zero entry"
        );
        assert!(driver.burned.is_empty(), "issuing burns nothing");

        // A burn captures the supply decrease exactly.
        let object = *driver
            .state
            .objects
            .keys()
            .next()
            .expect("an object exists");
        assert_eq!(
            driver
                .state
                .objects
                .get(&object)
                .expect("object")
                .amount
                .value(),
            500
        );
        driver
            .record(
                2,
                TxBody::Burn {
                    objects: vec![object],
                },
                issuer_signs(),
            )
            .expect("burn applies");
        assert_eq!(driver.burned.get(&c1), Some(&500));
        assert_eq!(driver.burned.get(&c2), None);
        assert_eq!(driver.issued.get(&c1), Some(&1000));
    }
}
