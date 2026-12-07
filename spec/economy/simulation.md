# UVO-0018 — Economic simulation

> **Status: specified, not built.** No code exists for this component
> (`spec/README.md`; `docs/limitations.md`). This document states the intended
> harness precisely enough that an implementation can be built against it, and
> says what it would measure.

---

## 1. Purpose

A **deterministic, offline harness** that runs the UVO transition rules over
synthetic agents and measures the economic behaviour of a **rule set** — not of
a market.

It simulates the **supply side**: how issuance rules, authority (mandates) and
domain separation shape the quantity, distribution and movement of value over
many steps and many actors. It does **not** model price, demand, market impact
or stability. This scope is deliberate and comes from the concept itself — the
monetary laboratory "simulates issuance only, not price, demand or the stability
of the currency" (`research/web-research.md` §8.1).

Why a *rule set* rather than a money supply: UVO has no monetary policy
(UVO-0011). The only lever a protocol actually holds is a **rule on issuance and
authority**. The harness isolates that lever and measures its consequences.

---

## 2. Non-goals (stated up front, to prevent scope creep)

- **No price, order book, exchange or market impact.** Nothing here produces a
  price, and no result may be described as one.
- **No external data.** No oracle, no network fetch; the engine performs no
  external reads (`F(S,T)=S'`, INV-05).
- **No network, no consensus, no multi-writer.** The reference engine is a
  single-writer local engine (`docs/limitations.md` § *Consensus, network,
  settlement*). The harness runs it directly, not over a transport.
- **No security claim.** A passing simulation proves nothing about safety or
  correctness; those are the invariants' and the vectors' job.
- **Not the performance benchmark.** Throughput, latency and state growth are a
  separate tool (`docs/02-parallel-build-plan.md` S3.7). This harness measures
  *economic* aggregates, not machine performance.

---

## 3. Determinism contract

Determinism is what makes this a scientific harness rather than a random walk.
It must hold absolutely:

- **Same seed + same config ⇒ byte-identical `State::commitment()` at every
  step.** The trace and the per-step commitment are the run's outputs.
- **Time is a field.** `Transaction.timestamp` is *simulation time*, an exact
  integer supplied by the harness. The engine has no clock
  (`docs/limitations.md` § *Economic engine*; INV-05).
- **One seeded PRNG.** All randomness (arrivals, policy choices) derives from a
  single seed. No wall clock and no OS entropy is read at run time.
- **Re-runnable and diffable.** A trace is a sequence of
  `(step, tx_id, outcome, RejectionCode?)` plus the state commitment per step;
  two runs with the same config must diff clean.
- The config **is** the experiment's identity and should be content-hashed so
  that a result can be named and reproduced exactly.

---

## 4. Actors and their UVO mapping

Every actor maps onto an existing UVO object; the harness adds policy, not new
protocol.

| Actor | UVO construction | What it does |
|---|---|---|
| **Issuer / emitter** | an identity that is the `AssetClass.issuer` | emits `Issue` (INV-04) |
| **Holder** | an identity with a `balance_of(owner, a)` | emits `Transfer` |
| **Delegate** (AI agent / mandate) | a `uvo-authority::Mandate` with `Permission::Transfer` and `spendingLimits` | spends **within limit** on a principal's behalf (INV-09) — UVO-A08 made mechanical |
| **Provider** | an identity that receives payment | a transfer recipient |
| **Domain** | a `DomainId` (INV-10) | a separately-finalised space; value does not silently cross it |
| **Adversary** (optional) | any identity | replay, double-spend, over-limit mandate, revoked device — each **must** be refused |
| **Recovery / revocation events** | `BindIdentity` via recovery (INV-18), `RevokeMandate` (INV-09) | model continuity and authority withdrawal |

Objects used verbatim: `uvo-state::State`, `uvo-value::ValueObject`,
`uvo-transaction::Transaction`, `uvo-execution::{apply, RejectionCode}`.

---

## 5. Model of a run

1. **Steps** `t = 0, 1, 2, …`, discrete.
2. **Config** (the experiment): the seed; the domains; the asset classes
   (symbol, decimals, issuer or none); an **issuance rule set**; a **mandate
   graph**; per-agent **deterministic policies**; an arrival process (seeded).
3. **Each step:** generate a set of candidate transactions; produce an
   `AuthReport` (for a purely economic study, signature validity may be
   *modelled*, exactly as the conformance reference does —
   `docs/limitations.md` § *Verification*); apply each with
   `uvo-execution::apply`; record accept/reject and the `RejectionCode`; carry
   the resulting state forward.
4. **Outputs:** the trace and the final `State::commitment()`.

A *policy* is a deterministic function of the state a given agent can see
(its balances, its mandates, its inbox of candidate transactions). It contains no
randomness beyond the seeded PRNG.

---

## 6. What it would measure

Each metric is computed from the trace and, where relevant, exercises a named
invariant.

| Metric | How it is computed | Invariant it exercises |
|---|---|---|
| **Supply per class over time** | `State::total_supply(a)` at each step | INV-01 |
| **Conservation** | after every step, per class, Σ over identities of signed deltas = 0; and `Q_out = Q_in + I − B` (UVO-0011) | INV-19, INV-01 |
| **Velocity proxy** | transfers per period ÷ mean supply — a **proxy**, explicitly *not* `MV = PY`, and labelled as such wherever it is reported | descriptive |
| **Issuance / credit aggregate** | cumulative `I` per class, and which identity issued it | INV-04 |
| **Mandate utilisation** | per-mandate spend vs `spendingLimits`; near-limit and denied-by-limit counts; sub-mandate no-amplification checks | INV-09, INV-17 |
| **Rejection profile** | counts per `RejectionCode` (`DoubleSpend`, `Replay`, `MandateDenied`, `ConservationViolation`, …) — a direct readout of how often each rule fires | the rule each code maps to |
| **Concentration** | a Gini-style coefficient and top-k share over balances, per class | descriptive |
| **Activity graph** | transfers between identities; degree distribution | descriptive |
| **Continuity** | positions preserved across a modelled recovery | INV-18 |

Concentration and the activity graph are **descriptive** and carry no normative
weight; they are reported so a reader can see *shape*, not to endorse a
distribution.

---

## 7. Falsification and self-checks (the harness must be able to fail)

A harness that cannot fail is not evidence. These checks are mandatory:

- **Determinism:** two runs with the same seed produce identical per-step
  commitments; a different seed produces a different trace.
- **Mutation:** change one rule (e.g. the issuance schedule) and require a
  **specific** aggregate to move — a metric named for a property must change when
  that property is broken. This is the same rule the property suite follows
  (`docs/00-master-plan.md` §9).
- **Adversarial set:** every scripted adversary attempt is refused with the
  **exact** expected `RejectionCode`; an attempt that "succeeds" fails the run.
- **Conservation as a hard assertion:** any `Q_out ≠ Q_in + I − B` for any class
  aborts the run immediately.

---

## 8. What a result means — and does not

A simulation result is a statement about **the modelled agents under the modelled
rules**, and nothing more. It is not a claim about price, welfare, adoption or
security, and it must never be reported as one. Results are comparable only
across runs that share the same config schema; because the config is the
experiment's identity, it should be content-hashed and frozen like a conformance
vector.

---

## 9. Relationship to the rest of the verification surface

- The **property suite** (proptest) checks individual rules; the **simulation**
  checks aggregate behaviour across many steps and actors. Both are
  falsification; neither replaces the other.
- The **accounting profile (UVO-0018b)** is a reading of the same trace — the
  simulation can emit, per step, the double-entry view and assert
  `Σ deltas = 0` (INV-19).
- The **monetary models (UVO-0011)** define the quantity law the simulation
  measures; the simulation never invents a policy UVO-0011 does not allow.
- The **conformance vectors** are constraints the simulation must not contradict:
  a modelled transaction must be accepted or rejected exactly as the vectors say.
- The **TLA+ model** (`formal/tla/`) models the same transition function; the
  simulation is an executable companion to that model, not a proof.

---

## References

- `spec/README.md` — this document's index row (UVO-0018, *not built*).
- `docs/limitations.md` — single-writer/no-network scope; the modelled signature
  validity of the conformance reference.
- `docs/00-master-plan.md` §9 (verification discipline), §11 (per-profile levels).
- `docs/invariants-status.md` — INV-01, INV-04, INV-09, INV-17, INV-18, INV-19.
- `spec/economy/monetary-models.md` (UVO-0011) — the quantity law measured here.
- `spec/economy/accounting.md` (UVO-0018b) — the double-entry reading of a trace.
- `research/web-research.md` §8.1 — why the harness studies issuance rules, not
  money supply.
- `docs/02-parallel-build-plan.md` S3.7 — the separate performance benchmark.
