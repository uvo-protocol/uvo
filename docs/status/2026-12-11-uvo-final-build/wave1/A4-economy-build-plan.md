# A4 — Economy build plan: UVO-0018 (simulation) + UVO-0018b (accounting)

**Question.** Turn the two economy documents that are *specified, not built* but
**buildable locally** — `spec/economy/simulation.md` (UVO-0018) and
`spec/economy/accounting.md` (UVO-0018b) — into a concrete, no-more-research build
plan a later agent executes: which crate/module, exact public signatures, which
engine seams are reused, the deterministic-output requirement, the tests, the
`spec/registry.json` **build**-axis change, the CLI subcommand, and the exact
command that must exit 0.

**Baseline.** Repo `E:\gh\uvo`, branch `main`, HEAD == origin/main == `86d39297a16e`,
clean. Read-only this turn; the only file written is this one. Date 2026-12-11.

**Verdicts (B-gaps).** G-S6 (UVO-0018) **IN** — plan §2. G-S7 (UVO-0018b) **IN** —
plan §3. G-S5 (UVO-0011 monetary policy) **OUT** — §6.

Legend: **VERIFIED** = read the file / saw it. **EXPECTED** = reasoned, must be
confirmed by running the command.

---

## 1. Engine seams to reuse (VERIFIED — read this turn)

Both deliverables are thin *readings* over the existing engine; neither
reimplements a transition (`simulation.md` §3.3 "Reuse, not reimplementation").

| Seam | Location | What it gives the new code |
|---|---|---|
| `apply(&State, &Transaction, &AuthReport) -> Result<State, Rejection>` | `crates/uvo-execution/src/lib.rs:193` | the one and only state function `F(S,T)=S'` |
| `validate(...) -> Result<(), Rejection>` | `crates/uvo-execution/src/lib.rs:291` | dry-run (rarely needed) |
| `delta(&State, &State, EntityId, AssetClassId) -> i128` | `crates/uvo-execution/src/lib.rs:1573` | per-identity signed delta — the accounting core |
| `total_supply_all(&State) -> Quantity` | `crates/uvo-execution/src/lib.rs:1580` | audit helper |
| `RejectionCode` (32 codes) + `Rejection` | `crates/uvo-execution/src/lib.rs:64` | the exact refusal code a scenario asserts |
| `AuthReport::{new, mark_verified}` | `crates/uvo-execution/src/lib.rs:40,44` | models signature validity without HIDE (allowed, `simulation.md` §3.3) |
| `apply_issue`/`apply_transfer`/`apply_burn`/`apply_consume`/`apply_redeem`/`apply_exchange` | `lib.rs:307,356,1187,1236,1283,1509` | the per-instruction effects the accounting profile reads |
| `State::{new, register_asset, balance_of, total_supply, commitment, to_bytes, from_bytes}` | `crates/uvo-state/src/lib.rs:172,190,196,210,223` | state construction + the per-step commitment |
| `State` fields `objects/assets/identities/mandates/applied/...` (all `pub`) | `crates/uvo-state/src/lib.rs:142` | iterate identities/classes for the journal projection |
| `IdentitySnapshot { root, devices, epoch }` | `crates/uvo-state/src/lib.rs:23` | register actors |
| `AssetClass::{new, derive_id}`, `ValueObject`, `ObjectState`, `derive_object_id` | `crates/uvo-value/src/lib.rs:23,38,58,124,133,266` | class/object model |
| `Transaction{domain,chain,timestamp,nonce,body,signers}`, `id()`, `SignerRef`, `TxBody` (16 variants), `Output`, `Leg` | `crates/uvo-transaction/src/lib.rs:689,706,660,153,102,144` | candidate transactions |
| `Quantity(pub u128)`, `Hash32`, id newtypes | `crates/uvo-types/src/lib.rs` | exact integers only |

**CLI pattern** — `apps/uvo-cli/src/main.rs` uses `clap` derive: a `Command`
enum (`Genesis`, `Conformance{…}`, `State{…}`) dispatching to modules
`genesis.rs` / `conformance.rs`. A new subcommand is one enum variant + one
module file. **VERIFIED** (`main.rs:31-48`).

**Existing INV-19 tests already exist** and MUST stay green:
`inv19_accounting_positive` / `inv19_accounting_negative` at
`crates/uvo-execution/tests/invariants.rs:713,724`. They assert the Σ-deltas = 0
property and the `ConservationViolation` refusal — the *property*, not the
posting projection. The accounting crate below ADDS the projection (R1–R9); it
does not move or duplicate those tests.

---

## 2. UVO-0018b — accounting profile (crate `crates/uvo-accounting`)

### 2.1 Smallest honest deliverable
A new **library crate `uvo-accounting`** exposing the deterministic **posting
rule** `post(before, after, tx) -> Vec<JournalEntry>` and the **balance-sheet
reading** `balance_sheet(state, class)`, plus the hard check `assert_balanced`.
That is the exact "not built" part (`accounting.md` §3 rules R1–R9; B-gaps G-S7
"build the posting-rule/journal projection over the engine"). The engine already
enforces the precondition (INV-01) and the two named tests exist; this crate
*exhibits* it in accounting terms and gives the projection a covering test.

### 2.2 Public API (exact)
```rust
// crates/uvo-accounting/src/lib.rs
#![forbid(unsafe_code)]
//! UVO-0018b — the accounting profile: the double-entry reading of a UVO state.

use std::collections::BTreeMap;
use uvo_state::State;
use uvo_transaction::Transaction;
use uvo_types::{AssetClassId, EntityId};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum AccountKind { Asset, Liability, Equity }                 // R2: asset + (debit), liability − (credit)

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Account { pub identity: EntityId, pub class: AssetClassId, pub kind: AccountKind } // R1: one class each

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct JournalEntry { pub account: Account, pub delta: i128 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BalanceSheet { pub class: AssetClassId, pub assets: i128, pub liabilities: i128, pub equity: i128 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccountingError { DeltaOverflow }                        // §4: overflow is refused, never wrapped

/// Post one applied transaction into journal entries, per class (R3/R4/R5).
pub fn post(before: &State, after: &State, tx: &Transaction) -> Result<Vec<JournalEntry>, AccountingError>;

/// The balance-sheet reading of a whole state for one class (R2/R9).
pub fn balance_sheet(state: &State, class: AssetClassId) -> Result<BalanceSheet, AccountingError>;

/// The hard check: the entries of one class sum to exactly 0 (R6, INV-19).
pub fn assert_balanced(entries: &[JournalEntry], class: AssetClassId) -> Result<(), AccountingError>;

/// The per-class signed-delta sum, the value `assert_balanced` must find 0.
pub fn class_net(entries: &[JournalEntry], class: AssetClassId) -> Result<i128, AccountingError>;
```

### 2.3 `post` semantics (exact, so no re-research)
For each class `a` in `before.assets` ∪ `after.assets`:
1. **Asset entries** — for every owner id in `before.identities` ∪ `after.identities`:
   `d = uvo_execution::delta(before, after, owner, a)`; if `d != 0`, push
   `JournalEntry { account: {owner, a, Asset}, delta: d }`.
2. **Liability entry** — if `after.assets[a].issuer == Some(iss)` (R9: an
   issuerless class gets **no** liability account): `dSupply = (after.total_supply(a) - before.total_supply(a))`
   as `i128`; if `dSupply != 0`, push `{ account: {iss, a, Liability}, delta: -dSupply }`.
   (Issue → holder `+amount`, issuer liability `−amount`: R4. Burn/Consume/Redeem
   → holder `−amount`, issuer liability `+amount`: R5.)
3. **Equity** is derived (`Assets − Liabilities`), never posted — under the engine
   it is always `0` (R6).

All arithmetic on `i128` with `checked_sub`/`checked_neg`; any overflow →
`Err(AccountingError::DeltaOverflow)`. **No `f64`, no rounding** (§1 type split;
`decimals` is display-only). `class_net` = `checked` sum of the deltas of one
class; `assert_balanced` = `class_net == Ok(0)`.

`balance_sheet(state, class)`: `assets = Σ owners balance_of(·, class)`,
`liabilities = total_supply(class)` (the issuer's outstanding issue, a credit),
`equity = assets − liabilities` (always 0). Per-class only (R1/INV-14).

### 2.4 Tests — `crates/uvo-accounting/tests/journal.rs`
Reuse the `Ctx` harness shape from `crates/uvo-execution/tests/invariants.rs`
(identities `eid(n)`, `asset() = AssetClass::new("TEST",0,Some(eid(1)),domain()).id`,
`issue`/`transfer` helpers).
- `golden_two_entry_example` — reproduce `accounting.md` §5 exactly: Issue 1000 to
  alice, Transfer 300 alice→bob, Transfer 40 alice→provider; assert the six
  postings, `class_net == 0` per class, and `balance_sheet == {assets:1000,
  liabilities:1000, equity:0}` (`660 + 300 + 40 = 1000`).
- `transfer_is_pure_movement` (R3) — a transfer posts asset entries only; **no**
  liability entry; supply unchanged.
- `issue_posts_a_counterparty` (R4) — an issue posts exactly two entries
  (`+amount` asset, `−amount` liability). **Mutation-check:** remove the liability
  push and this test must fail.
- `burn_is_symmetric_destruction` (R5) — a `Burn` posts `−amount` asset and
  `+amount` liability.
- `issuerless_class_has_no_liability` (R9) — an issue on an issuerless class is
  refused (`UnauthorizedIssuance`); `post` yields the empty set for it;
  `balance_sheet.liabilities == 0`.
- `per_class_scope_is_respected` (R1) — two classes; entries never summed across
  classes; `assert_balanced` holds for each independently.
- `overflow_is_refused` — a crafted pair whose delta overflows `i128` →
  `Err(DeltaOverflow)`.
- `unbalanced_is_rejected` (INV-19 negative, mirror) — a hand-built entry set with
  `class_net != 0` fails `assert_balanced` (proves the check is not tautological).

---

## 3. UVO-0018 — deterministic offline simulation harness (crate `crates/uvo-sim`)

### 3.1 Smallest honest deliverable
A new **library crate `uvo-sim`** exposing `run(&Config) -> Result<RunReport,
SimError>`: it builds a synthetic world, drives every candidate transaction
through `uvo_execution::apply` (reused verbatim, §3.3), records the trace
`(step, tx_id, outcome, RejectionCode?)` + per-step `State::commitment()` +
per-class supply, and computes the §6 metrics **from the trace alone**. It is
offline, deterministic, single-writer, and models no price (§3.5). The CLI
(`uvo simulate`) exposes a golden scenario.

### 3.2 Determinism contract (the whole point)
- **One PRNG, seeded once.** No wall clock, no OS entropy, no network, no
  filesystem, no FFI inside `run` (§3.2). Time is a field: the harness supplies
  `Transaction.timestamp` (= the step). The engine reads no clock.
- **Same seed + same config ⇒ byte-identical per-step commitments and trace.** A
  different seed ⇒ a different trace.
- **Config is content-hashed** (§2): `Config::hash()` is the frozen identity of the
  experiment.
- **NO FLOAT, EVER** (AGENTS.md invariant; INV-15). Metrics that are ratios
  (velocity proxy, concentration) are **exact rationals** `Ratio { num: i128, den:
  i128 }`, never `f64`. A `f64` in any economic field fails the run.

### 3.3 Public API (exact)
```rust
// crates/uvo-sim/src/lib.rs
#![forbid(unsafe_code)]
//! UVO-0018 — the deterministic, offline economic simulation harness.

use std::collections::BTreeMap;
use uvo_execution::RejectionCode;
use uvo_types::{AssetClassId, DomainId, EntityId, Hash32, TxId};

/// A non-cryptographic, fully deterministic PRNG (SplitMix64). Seeded once.
/// Determinism, not security, is the requirement (AGENTS.md: invent no crypto).
pub struct SplitMix64 { state: u64 }
impl SplitMix64 {
    pub fn new(seed: u64) -> Self;
    pub fn next_u64(&mut self) -> u64;
    /// Uniform in `0..n` by rejection-free modulo of a 64-bit draw (n > 0).
    pub fn below(&mut self, n: u64) -> u64;
}

pub struct ClassSpec { pub symbol: String, pub decimals: u8, pub issuer: Option<EntityId> }
pub enum IssuanceRule { None, Fixed { every: u64, amount: u128 } }        // subset of UVO-0011 §2.1
pub struct MandateSpec { pub principal: EntityId, pub agent: EntityId, pub limit: u128, pub expires_at: Option<u64> }
pub enum ArrivalProcess {
    Motion { lo: u128, hi: u128 },          // seeded transfers (uses the PRNG)
    Scripted(Vec<ScriptedStep>),            // explicit schedule (the worked example)
}
pub struct ScriptedStep { pub timestamp: u64, pub bodies: Vec<ScriptedBody> } // Issue / Transfer specs

pub struct Config {
    pub seed: u64,
    pub domain: DomainId,
    pub classes: Vec<ClassSpec>,
    pub actors: Vec<EntityId>,
    pub issuance: IssuanceRule,
    pub mandates: Vec<MandateSpec>,
    pub arrivals: ArrivalProcess,
    pub steps: u64,
}
impl Config {
    /// The frozen identity of the experiment: sha256 over the canonical encoding.
    pub fn hash(&self) -> Hash32;   // == Hash32::from_hash(uvo_crypto::sha256(&uvo_format::to_canonical(self)))
}
// `Config` (and ClassSpec/MandateSpec/… ) implement uvo_format::Encode + Decode.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ratio { pub num: i128, pub den: i128 }               // never f64

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StepRecord {
    pub step: u64,
    pub tx_id: TxId,
    pub accepted: bool,
    pub rejection: Option<RejectionCode>,
    pub commitment: Hash32,
    pub supply_by_class: Vec<(AssetClassId, u128)>,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Metrics {
    pub final_supply: BTreeMap<AssetClassId, u128>,
    pub issued: BTreeMap<AssetClassId, u128>,
    pub burned: BTreeMap<AssetClassId, u128>,
    pub transfers: u64,
    pub velocity_proxy: Ratio,                                  // transfers / mean supply (label kept)
    pub rejection_profile: BTreeMap<RejectionCode, u64>,
    pub concentration: BTreeMap<AssetClassId, Ratio>,           // Gini-style, DESCRIPTIVE
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RunReport {
    pub config_hash: Hash32,
    pub trace: Vec<StepRecord>,
    pub final_commitment: Hash32,
    pub metrics: Metrics,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SimError {
    ConservationViolation { class: AssetClassId, step: u64 },   // §3.6 hard abort
    NonDeterministic,                                           // guarded in tests
    AdversaryAccepted { step: u64, code: RejectionCode },       // an attempt "succeeded"
    OutOfScopeFigure,                                           // a price/float was produced
}

/// Run one experiment. Deterministic: same Config ⇒ same RunReport.
pub fn run(config: &Config) -> Result<RunReport, SimError>;

/// The scripted adversary attempts, each paired with its expected RejectionCode.
pub fn adversary_suite() -> Vec<AdversaryAttempt>;
```

### 3.4 `run` semantics (exact)
1. Build the initial `State`: `State::new(domain)`, `register_asset` for each
   `ClassSpec`, insert an `IdentitySnapshot` per actor (a synthetic root + one
   device). Register mandates via a `Delegate` transaction applied through `apply`.
2. Seed `SplitMix64` once. `nonce`/`clock` are local, monotone counters.
3. For `step` in `0..steps`:
   - derive candidate bodies: an `IssuanceRule::Fixed` issue (`t % every == 0`),
     the arrival process (`Motion` picks payer/recipient/amount from the PRNG +
     current balances; `Scripted` yields the explicit bodies), and the
     `adversary_suite()` attempts.
   - build a `Transaction` (`timestamp = step`), an `AuthReport` (mark every
     declared signer verified — modelled signature validity, §3.3), call
     `uvo_execution::apply`; push a `StepRecord`; if the attempt is a scripted
     adversary, assert the code equals the expected one (else `AdversaryAccepted`).
   - **conservation hard-assert** (§3.6): for every class,
     `supply_after == supply_before + issued − burned`; else `SimError::
     ConservationViolation` (abort immediately).
   - carry the accepted state forward.
4. Compute `Metrics` from the trace; return `RunReport`.
`Scripted` supports the `simulation.md` §7 worked example (seed 42, 2 steps,
`alice 700 / bob 300`, supply 1000) byte-exactly.

### 3.5 Tests — `crates/uvo-sim/tests/simulation.rs` (the §8 assertions verbatim)
1. `identical_runs_are_equal` — `run(42,cfg).trace == run(42,cfg).trace` (per-step
   commitments equal). **Falsifier:** any per-step commitment differs.
2. `seed_sensitivity` — `run(42,cfg).trace != run(43,cfg).trace`. **Falsifier:** same
   trace for a different seed.
3. `conservation_abort` — a crafted inconsistent step is refused by the checker
   (`Err(ConservationViolation)`); the checker is not tautological.
4. `adversaries_are_refused` — each `adversary_suite()` attempt is refused with the
   **exact** `RejectionCode` (replay → `Replay`; reuse a spent object →
   `DoubleSpend`; spend over a mandate limit → `MandateDenied`; an untrusted device
   → `UntrustedDevice`). **Falsifier:** accepted, or a different code.
5. `a_rule_change_moves_an_aggregate` — mutate `IssuanceRule::Fixed{every,amount}`
   → `final_supply` **changes** (a metric named for a property changes when the
   property breaks). **Falsifier:** the aggregate is unchanged.
6. `golden_genesis_trace` — `run(genesis_config())` reproduces the §7 worked
   example and its `final_commitment` equals a pinned hex value (recorded once
   from a run, then frozen; a regression pin, not a self-comparison).
7. `no_float_metric` — every ratio is a `Ratio`; a grep-level guard that no `f64`
   appears in `crates/uvo-sim/src/`.

Unit tests in `src/lib.rs`: `SplitMix64` determinism + range, `Config::hash`
stability, `Ratio` arithmetic.

---

## 4. Cross-crate rules (Cargo / lints / mutation gate)

- **Workspace membership is automatic.** Root `Cargo.toml` has
  `members = ["crates/*", "apps/uvo-cli"]` (**VERIFIED**), so a new
  `crates/uvo-accounting/` or `crates/uvo-sim/` is picked up by
  `cargo test --workspace` with **no manifest `members` edit**.
- **Add both to `[workspace.dependencies]`** and use `= { workspace = true }`
  (the pattern of the 11 existing crates; VERIFIED in root `Cargo.toml`).
  `uvo-sim` deps: `uvo-types, uvo-format, uvo-crypto, uvo-value, uvo-state,
  uvo-transaction, uvo-execution, uvo-authority`. `uvo-accounting` deps:
  `uvo-types, uvo-state, uvo-transaction, uvo-value` (+ `uvo-execution` for
  `delta`). No new external dependency (AGENTS.md: no new deps unless a workspace
  dep; the PRNG is hand-written and std-only). Each crate's `Cargo.toml` carries
  `[lints] workspace = true` (⇒ `unsafe_code = "forbid"`, `missing_docs = "warn"`).
- **`#![forbid(unsafe_code)]`** at the top of each `lib.rs` (as every crate does).
- **Mutation gate** — `scripts/check-mutants.mjs` runs `cargo mutants --workspace`
  over the **explicit** `examine_globs` in `.cargo/mutants.toml` (currently 14
  files, **VERIFIED**). A new crate is NOT covered until its source files are
  listed. The project's standard is: widen only after a preliminary run reports
  `missed 0` (`docs/mutation-testing.md` §"Programme history"). **Obligation:**
  add `crates/uvo-accounting/src/lib.rs`, `crates/uvo-sim/src/lib.rs`, and any
  module files (`src/rng.rs` etc.), plus the new CLI module files, to
  `examine_globs`; run `node scripts/check-mutants.mjs`; kill every survivor with a
  test, or (only if *provably equivalent*, as the existing three are) add a
  documented `exclude_re` line with the proof.
  - Ripple: adding a scope entry changes the scope size, which
    `scripts/check-mutation-doc.mjs` couples to `docs/mutation-testing.md` and
    `docs/mutation-latest.json`. Re-record with
    `node scripts/check-mutation-doc.mjs --from-target --runtime <t> --source "local run"`.
  - `scripts/check-mutants-surfaces.mjs` (benchmarks / sdk-wasm / fuzz) is
    **unchanged** — the new crates are ordinary workspace crates, not surfaces.

---

## 5. Registry, spec text, CLI, and the full churn list

### 5.1 `spec/registry.json` — the **build** axis flips (the required change)
> `build` is implementation state; `status` is document maturity; they are
> independent (GD-0003). The precedent for "status `specified` + build
> `implemented`" is UVO-0001 / UVO-0001b (**VERIFIED**).

- `UVO-0018` (`economy/simulation.md`): **`"build": "not built"` → `"build": "implemented"`**. `status` stays `"specified"`.
- `UVO-0018b` (`economy/accounting.md`): **`"build": "not built"` → `"build": "implemented"`**. `status` stays `"specified"`.
- `UVO-0011` (monetary): **unchanged** (`not built`) — see §6.

`node scripts/check-spec-status.mjs` stays exit 0 (build is not cross-checked
against code; VERIFIED by reading the script). Keep `status: specified` so the
Markdown `**Status:**` header rule is satisfied without editing it into
`implemented`.

### 5.2 Ripple (every file to touch, none skipped)
1. `spec/registry.json` — two `build` values (§5.1).
2. `spec/economy/simulation.md` — status note §"two axes" and header
   `- **Status:** specified (code **not built**)` → `… (code built)`; §8
   "No code is built" reworded to name the built crate + command.
3. `spec/economy/accounting.md` — header `Status`; §3 R5 "this profile's journal
   entries … remain unbuilt" → built; §6 testability now names
   `cargo test -p uvo-accounting`.
4. `spec/README.md:23-25` — the build column for UVO-0018 / UVO-0018b.
5. `docs/limitations.md` — "Economic engine" and "What is demonstrated" (add the
   sim + accounting commands).
6. `governance/LEVELS.md` — level 8 "Economic Ready" reason (simulation now runs;
   still **Not met** because no monetary policy is chosen); level 3 evidence.
7. `site/src/content/docs/specifications.mdx:27-28` — the registry mirror
   (note: row 28 currently says `draft`, already stale — set both to the registry
   build state). Mirrors under `site/dist/` are generated output; do not hand-edit.
8. `.cargo/mutants.toml` — `examine_globs` (+ `exclude_re` if needed).
9. `docs/mutation-testing.md` + `docs/mutation-latest.json` — re-record scope.
10. Root `Cargo.toml` — `[workspace.dependencies]` entries for the two crates.
11. New: `crates/uvo-accounting/{Cargo.toml,src/lib.rs,tests/journal.rs}`,
    `crates/uvo-sim/{Cargo.toml,src/lib.rs,tests/simulation.rs}`,
    CLI modules for `uvo simulate` / `uvo accounting`.

### 5.3 CLI subcommands
Add to `apps/uvo-cli/src/main.rs` (clap `Command` enum) two variants + modules:
- **`uvo simulate [--scenario genesis|random] [--seed N] [--steps N] [--json]`**
  → builds a `Config`, calls `uvo_sim::run`, prints the per-step
  `(step, tx_id, accepted, code, commitment)`, the `final_commitment` and the
  metrics. Exit 0.
- **`uvo accounting [--scenario genesis]`** → runs the Genesis scenario, projects
  the trace through `uvo_accounting::post`, prints the journal and the balance
  sheet `Assets = Liabilities + Equity` (i.e. `660 + 300 + 40 = 1000`). Exit 0.
New CLI files (add to `examine_globs`): `apps/uvo-cli/src/simulate.rs`,
`apps/uvo-cli/src/ledger.rs` (avoid the name `accounting` colliding with the
crate).

### 5.4 The exact commands that MUST exit 0
```powershell
cargo test --workspace                                                   # unit + INV-19 + sim/accounting suites
cargo run -p uvo-cli -- accounting --scenario genesis                    # 660 + 300 + 40 = 1000
cargo run -p uvo-cli -- simulate --scenario genesis                      # deterministic trace + final commitment
node conformance/harness/run.mjs --require-complete                      # no regression in the frozen set
node scripts/check-spec-status.mjs                                       # registry still consistent
node scripts/check-mutants.mjs                                           # no survivor in the (widened) workspace scope
node scripts/check-mutants-surfaces.mjs                                  # surfaces unchanged, still green
node scripts/check-mutation-doc.mjs                                      # scope/doc agree after the re-record
node E:\gh\standard\bin\codwen.mjs check --root .                        # Codwen Standard facets
```
(`overflow-checks = true` in the release profile is a second net for the `i128`
arithmetic; VERIFIED in root `Cargo.toml`.)

---

## 6. B-gaps verdicts

| Gap | Verdict | Reason |
|---|---|---|
| **G-S6** — UVO-0018 simulation not built | **IN** | Fully specified; buildable offline with `uvo-execution::apply`; no network/consensus needed. Plan §3. |
| **G-S7** — UVO-0018b accounting not built | **IN** | Fully specified as a mapping; reuses `balance_of`/`total_supply`/`delta`; the two named INV-19 tests already exist. Plan §2. |
| **G-S5** — UVO-0011 monetary policy unchosen | **OUT** | A deliberate **owner/legal non-choice** (`monetary-models.md` §1: "UVO … does NOT provide a monetary policy"; B-gaps "Owner decision — out of engineering scope"). Building a policy would contradict the protocol's neutrality and the "this implementation issues nothing" invariant. Registry `build` stays `not built`; `status` stays `specified`. |

---

## 7. Ordered execution checklist (no re-research needed)
1. `crates/uvo-accounting` (Cargo.toml + lib.rs per §2.2/§2.3) + tests (§2.4).
2. `crates/uvo-sim` (Cargo.toml + lib.rs per §3.3/§3.4) + tests (§3.5);
   record the golden commitment once.
3. Root `Cargo.toml`: add both to `[workspace.dependencies]`.
4. CLI: `simulate.rs` + `ledger.rs` + enum variants in `main.rs`.
5. `cargo test --workspace` → green (record the golden hex + the `660…` line).
6. Registry + spec + docs ripple (§5.1, §5.2).
7. `.cargo/mutants.toml` widen; `node scripts/check-mutants.mjs` → `missed 0`;
   re-record `docs/mutation-testing.md` + `docs/mutation-latest.json`.
8. Run every command in §5.4; commit via `agentq commit -Paths …` (pathspec only).

## Fix plan / Next step
Execute §7 top-to-bottom. Done = §5.4 exits 0 on every command and
`spec/registry.json` shows `build: implemented` for UVO-0018 and UVO-0018b.
The two deliverables are independent crates and can be built by two agents in
parallel; only the root `Cargo.toml`, `.cargo/mutants.toml`, the registry and the
spec/docs ripple are shared files (serialise those).
