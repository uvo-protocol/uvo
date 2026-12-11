# UVO-0018 — Economic simulation

- **ID:** UVO-0018
- **Status:** specified (code built)
- **Crate(s):** `uvo-sim` (`crates/uvo-sim`) — reuses `uvo-state` (`State`,
  `State::commitment`), `uvo-value` (`AssetClass`, `ValueObject`),
  `uvo-transaction` (`Transaction`), `uvo-execution` (`apply`, `RejectionCode`)
- **Depends on:** UVO-0001b, UVO-0005, UVO-0011, UVO-0018b
- **Invariants:** INV-01, INV-04, INV-05, INV-09, INV-17, INV-18, INV-19

**Status note — two axes, both true at once.** On the **spec axis** this
document is `specified`: an implementer can build to it without guessing, and
every input, output and assertion below is fixed. On the **code axis** it is
**built** — the harness is the crate `crates/uvo-sim`, run with
`uvo simulate --scenario genesis` (`spec/README.md`; `docs/limitations.md`).
Neither fact may be read out of the other.

**Normative.** The key words **MUST**, **MUST NOT**, **SHOULD** and **MAY** are
interpreted as described in RFC 2119.

A **deterministic, offline harness** runs the UVO transition rules over synthetic
agents and measures the economic behaviour of a **rule set** — not of a market.
It simulates the **supply side**: how issuance rules, authority (mandates) and
domain separation shape the quantity, distribution and movement of value over
many steps and many actors. It does **not** model price, demand, market impact or
stability. This scope is deliberate and comes from the concept itself — the
monetary laboratory "simulates issuance only, not price, demand or the stability
of the currency" (`research/web-research.md` §8.1). The only lever a protocol
actually holds is a **rule on issuance and authority** (UVO-0011); the harness
isolates that lever and measures its consequences.

---

## 1. Definitions

- **Harness** — the deterministic offline program specified by this document.
- **Step** — discrete simulation time, `t = 0, 1, 2, …`. There is no continuous
  time and no wall clock.
- **Simulation time** — `Transaction.timestamp`, an exact integer **field**
  supplied by the harness (UVO-0005b §3); it is the only "now" the engine sees.
- **Config** — the experiment's identity (§2): the seed; the domains; the asset
  classes (symbol, decimals, issuer or none); an issuance rule set; a mandate
  graph; per-agent deterministic policies; an arrival process.
- **Seed** — the single integer input to the PRNG.
- **PRNG** — the deterministic pseudo-random generator, seeded once per run.
- **Issuance rule set** — the deployment-chosen rules deciding which `Issue`
  transactions an issuer emits, when, and for how much (a subset of the axes of
  UVO-0011 §2.1). The harness measures the supply such rules produce.
- **Mandate graph** — the set of `Mandate` objects and their sub-mandate
  `parent` links.
- **Arrival process** — the deterministic schedule of candidate transactions,
  derived from the seed.
- **Policy** — a deterministic function of the state an agent can see (its
  balances, its mandates, its inbox of candidate transactions). It contains no
  randomness beyond the seeded PRNG.
- **Actor** — a model entity mapped onto an existing UVO object (§4); the harness
  adds policy, never a new protocol construct.
- **State function** — `F(S, T) = S'`, i.e. `uvo-execution::apply`, reused
  verbatim; the harness MUST NOT reimplement it.
- **Trace** — the ordered run record: `(step, tx_id, outcome, RejectionCode?)`
  plus the `State::commitment()` per step.
- **Commitment** — `uvo_state::State::commitment()`, the SHA-256 of the canonical
  state encoding (UVO-0001b §1).
- **Metric** — a value computed from the trace (§6).
- **Velocity proxy** — transfers per period ÷ mean supply; explicitly **not**
  `MV = PY`, and labelled as a proxy wherever reported.
- **Concentration** — a Gini-style coefficient and top-k share over balances, per
  class; **descriptive only**.

---

## 2. Inputs (the config)

The harness takes exactly one input: a **config**, which is the experiment's
identity (§3). The config comprises:

1. the **seed** — one integer;
2. the **domains** (`DomainId`s, INV-10);
3. the **asset classes** — each `(symbol, decimals, issuer-or-none)`, from which
   `AssetClass::derive_id` fixes the id;
4. an **issuance rule set** (UVO-0011 §2.1);
5. a **mandate graph** — the mandates and their sub-mandate links;
6. per-agent **deterministic policies**;
7. an **arrival process** (seeded), producing the candidate transactions of each
   step;
8. the number of **steps** to run.

The config **MUST** be content-hashed so a result can be named and reproduced
exactly; the hash is the frozen identity of the experiment, like a conformance
vector.

---

## 3. Normative rules

### 3.1 Determinism

- The harness **MUST** be deterministic: **same seed + same config ⇒
  byte-identical `State::commitment()` at every step and a byte-identical
  trace.** Two runs with the same config **MUST** diff clean.
- A **different** seed **MUST** produce a different trace.
- The harness **MUST** be re-runnable and diffable: a trace is the sequence
  `(step, tx_id, outcome, RejectionCode?)` plus the per-step commitment.

### 3.2 RNG policy — NONE from the environment

- The RNG policy **MUST** be **NONE** with respect to the environment:
  **no wall clock, no OS entropy, no network, no filesystem read, no FFI during
  the run.** Determinism forbids it (`F(S,T)=S'`, INV-05; UVO-0005b §2–3).
- All variability **MUST** be a pure function of the single explicit **seed**:
  there is exactly one PRNG, seeded once. A result that depends on anything else
  is non-deterministic and fails §3.1.
- Time **MUST** be a field: the harness supplies `Transaction.timestamp`; the
  engine reads no clock (INV-05).

### 3.3 Reuse, not reimplementation

- The harness **MUST** apply each candidate transaction through
  `uvo-execution::apply` and **MUST NOT** reimplement the transition or its rules.
- Signature validity **MAY** be *modelled*, exactly as the conformance reference
  does (`docs/limitations.md` § *Verification*), by supplying an `AuthReport`;
  changing the report changes the result (UVO-0005b §1.3).
- The objects used **MUST** be verbatim: `uvo-state::State`,
  `uvo-value::ValueObject`, `uvo-transaction::Transaction`,
  `uvo-execution::{apply, RejectionCode}`.

### 3.4 Outputs and metrics

- The harness **MUST** record, per step, `(step, tx_id, outcome,
  RejectionCode?)` and the `State::commitment()`.
- Every metric **MUST** be computed from the trace alone.
- A metric named for a property **MUST** change when that property is broken
  (mutation check; §3.6).

### 3.5 Scope — what the harness MUST NOT do

- It **MUST NOT** model price, an order book, an exchange, market impact, demand,
  or stability, and **MUST NOT** report any figure as a price.
- It **MUST NOT** read external data (no oracle, no network, no environment).
- It **MUST NOT** run a network, a consensus, or more than one writer; the
  reference engine is single-writer (`docs/limitations.md`).
- It **MUST NOT** claim security or correctness from a passing run; that is the
  invariants' and the vectors' job.
- It **MUST NOT** report the velocity proxy without its label, nor concentration
  and the activity graph as anything but **descriptive**.

### 3.6 Falsification (the harness MUST be able to fail)

- **Determinism:** two runs of the same config produce identical per-step
  commitments; a different seed produces a different trace.
- **Mutation:** changing one rule (e.g. the issuance schedule) **MUST** move a
  **specific** aggregate — a metric named for a property must change when that
  property breaks, the same rule the property suite follows
  (`docs/00-master-plan.md` §9).
- **Adversarial set:** every scripted adversary attempt **MUST** be refused with
  the **exact** expected `RejectionCode`; an attempt that "succeeds" fails the
  run.
- **Conservation as a hard assertion:** any `Q_out ≠ Q_in + I − B` for any class
  aborts the run immediately.

---

## 4. Actors and their UVO mapping

Every actor maps onto an existing UVO object; the harness adds policy, not new
protocol.

| Actor | UVO construction | What it does |
|---|---|---|
| **Issuer / emitter** | an identity that is the `AssetClass.issuer` | emits `Issue` (INV-04) |
| **Holder** | an identity with a `balance_of(owner, a)` | emits `Transfer` |
| **Delegate** (AI agent / mandate) | a `uvo-authority::Mandate` with `Permission::Transfer` and a `limit` | spends **within limit** on a principal's behalf (INV-09) |
| **Provider** | an identity that receives payment | a transfer recipient |
| **Domain** | a `DomainId` (INV-10) | a separately-finalised space; value does not silently cross it |
| **Adversary** (optional) | any identity | replay, double-spend, over-limit mandate, revoked device — each **MUST** be refused |
| **Recovery / revocation events** | `BindIdentity` via recovery (INV-18), `RevokeMandate` (INV-09) | model continuity and authority withdrawal |

---

## 5. Refusals

This is a harness, so its "refusals" are conditions under which it **MUST abort
or fail the run** — it never silently continues past a broken invariant.

| Condition | The harness MUST |
|---|---|
| `Q_out(a) ≠ Q_in(a) + I_a − B_a` for any class at any step (INV-01, INV-19) | abort the run immediately |
| two runs with the same seed + config differ in any per-step commitment (INV-05) | fail the run as non-deterministic |
| a scripted adversary attempt is accepted (INV-09, INV-12, INV-13, INV-17) | fail the run |
| any step reads a clock, OS entropy, the network or the environment (INV-05) | fail the run |
| a figure is produced that is reported as a price, demand or stability | fail the run (out of scope) |
| the config cannot be content-hashed and frozen | fail to start |

---

## 6. Metrics — measurable outputs

Each metric is computed from the trace and, where relevant, exercises a named
invariant.

| Metric | How it is computed | Invariant it exercises |
|---|---|---|
| **Supply per class over time** | `State::total_supply(a)` at each step | INV-01 |
| **Conservation** | per class, Σ over identities of signed deltas = 0 after every step; and `Q_out = Q_in + I − B` | INV-19, INV-01 |
| **Velocity proxy** | transfers per period ÷ mean supply — a **proxy**, explicitly not `MV = PY`, labelled wherever reported | descriptive |
| **Issuance / credit aggregate** | cumulative `I_a` per class, and which identity issued it | INV-04 |
| **Mandate utilisation** | per-mandate spend vs `limit`; near-limit and denied-by-limit counts; sub-mandate no-amplification checks | INV-09, INV-17 |
| **Rejection profile** | counts per `RejectionCode` (`DoubleSpend`, `Replay`, `MandateDenied`, `ConservationViolation`, …) | the rule each code maps to |
| **Concentration** | a Gini-style coefficient and top-k share over balances, per class | descriptive |
| **Activity graph** | transfers between identities; degree distribution | descriptive |
| **Continuity** | positions preserved across a modelled recovery | INV-18 |

Concentration and the activity graph are **descriptive** and carry no normative
weight; they are reported so a reader can see *shape*, not to endorse a
distribution.

---

## 7. A model of a run and a worked example

**The model.** Steps `t = 0, 1, 2, …`. Each step: generate a set of candidate
transactions from the config; produce an `AuthReport` (signature validity may be
modelled); apply each with `uvo-execution::apply`; record accept/reject and the
`RejectionCode`; carry the resulting state forward. Outputs: the trace and the
final `State::commitment()`. A policy is a deterministic function of the state an
agent can see, with no randomness beyond the seeded PRNG.

**Worked example (concrete, minimal).** A config with:

- `seed = 42`; one domain `D`; one class `TEST` with `decimals = 0`, `issuer = E`;
- actors `E`, `alice`, `bob`; two steps; a trivial schedule.

| step | candidate transaction | `apply` outcome | `RejectionCode` | `supply(TEST)` | note |
|---|---|---|---|---|---|
| 0 | `Issue` `E` → `alice`, 1000 `TEST`, `timestamp = 0` | accepted | — | `1000` | INV-04 authorises `E` |
| 1 | `Transfer` `alice` → `bob`, 300 `TEST`, `timestamp = 1` | accepted | — | `1000` | INV-01; `I = B = 0` |

Per step the conservation check `Q_out = Q_in + I − B` holds: step 0
`1000 = 0 + 1000 − 0`, step 1 `1000 = 1000 + 0 − 0`. Positions after step 1:
`alice 700`, `bob 300` (sum `1000`). The run's trace is

```
(0, txE, accepted, -)      commitment: c0
(1, txA, accepted, -)      commitment: c1
```

and re-running with `seed = 42` MUST reproduce `c0`, `c1` byte-for-byte, while
`seed = 43` MUST produce a different trace. This is the exact shape a harness
emits; the quantities are the Genesis figures (UVO-0011 §4).

---

## 8. Testability — the assertion a future harness MUST make

The harness is built as `crates/uvo-sim` (run it with
`uvo simulate --scenario genesis`), so this section states the exact assertions
it MUST satisfy; each is falsifiable and MUST fail when its property breaks.

1. **Identical runs (INV-05).** For a fixed `(seed, config)`:

   ```
   assert_eq!( run(seed, config).commitments(), run(seed, config).commitments() );
   ```

   **Falsifier:** any per-step commitment differs between two identical runs.
2. **Seed sensitivity.** `assert_ne!( run(42, config).trace(), run(43, config).trace() );`
   **Falsifier:** a different seed yields the same trace (a broken PRNG or a read
   of OS entropy).
3. **Conservation abort (INV-01, INV-19).** After every step, for every class:

   ```
   assert_eq!( q_out, q_in + issued - burned );
   ```

   and the harness aborts on violation. **Falsifier:** a run completes despite
   `q_out ≠ q_in + issued − burned`.
4. **Adversary refusal.** For each scripted adversary attempt, the recorded
   `RejectionCode` equals the expected code exactly. **Falsifier:** an attempt is
   accepted, or refused with a different code.
5. **Mutation.** Changing one rule (e.g. the issuance schedule) moves a specific
   aggregate. **Falsifier:** the named aggregate is unchanged after the mutation.

A test that merely re-runs the harness and compares output with itself pins
nothing; each assertion above MUST break when its property is broken, or it is
not testing the rule it names.

---

## 9. Relationship to the rest of the verification surface

- The **property suite** (proptest) checks individual rules; the **simulation**
  checks aggregate behaviour across many steps and actors. Both are
  falsification; neither replaces the other.
- The **accounting profile (UVO-0018b)** is a reading of the same trace — the
  simulation can emit, per step, the double-entry view and assert `Σ deltas = 0`
  (INV-19).
- The **monetary models (UVO-0011)** define the quantity law the simulation
  measures; the simulation never invents a policy UVO-0011 does not allow.
- The **conformance vectors** are constraints the simulation MUST NOT contradict:
  a modelled transaction must be accepted or rejected exactly as the vectors say.
- The **TLA+ model** (`formal/tla/`) models the same transition function; the
  simulation is an executable companion to that model, not a proof.

---

## 10. References

- `spec/README.md` — this document's index row (UVO-0018).
- `docs/limitations.md` — single-writer/no-network scope; the modelled signature
  validity of the conformance reference.
- `docs/00-master-plan.md` §9 (verification discipline), §11 (per-profile levels).
- `docs/invariants-status.md` — INV-01, INV-04, INV-05, INV-09, INV-17, INV-18,
  INV-19.
- `spec/economy/monetary-models.md` (UVO-0011) — the quantity law measured here
  and the axes of an issuance rule set.
- `spec/economy/accounting.md` (UVO-0018b) — the double-entry reading of a trace.
- `spec/execution/determinism.md` (UVO-0005b) — no float, no external read, time
  as a field.
- `research/web-research.md` §8.1 — why the harness studies issuance rules, not
  money supply.
- `docs/02-parallel-build-plan.md` S3.7 — the separate performance benchmark.
