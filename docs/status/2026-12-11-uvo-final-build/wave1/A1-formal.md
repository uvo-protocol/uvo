# A1 — Formal / verification story: what is achievable LOCALLY in this round

**Author:** read-only research subagent (Researcher), 2026-12-11.
**Repo state at research time:** `E:\gh\uvo`, branch `main`, HEAD `86d39297a16e`, clean tree.
**Ask:** decide the minimal, high-value, non-overclaiming formal/test deliverable for the
"Genesis-complete + Standard-Ready for the frozen vector set" finish line, and give the exact
files, functions and command another agent can implement without re-researching.

Every factual claim below is tagged **VERIFIED** (read or executed here) or **EXPECTED**
(inferred). Commands whose output is pasted were run on this machine.

---

## Summary

- The plan (`docs/00-master-plan.md` §9) promises **Kani** for the byte parser / canonical
  encoding and **TLA+/TLC** for the transition model.
- **Kani is ABSENT on this machine** (VERIFIED: no binary, no cargo subcommand, no rustup
  component). **Java and `tla2tools.jar` are PRESENT** (VERIFIED), and TLC runs the existing
  model to completion with no error (VERIFIED, output pasted).
- The TLA+ model checks **5 of the 20** invariants today: **INV-01, INV-02, INV-04, INV-08,
  INV-12** (VERIFIED by reading `formal/tla/UvoTransition.cfg` and `formal/invariants/invariants.md`).
- The TLA+ model is **NOT gated in CI**: `.github/workflows/ci.yml` has no `formal` job
  (VERIFIED). The model is a one-time manual run, against this repo's own rule that "a level is
  met only if a command shows it".
- **Deliverable chosen (Kani absent → branch (ii) "extend the TLA+ model"):**
  1. extend `formal/tla/UvoTransition.tla` so it also states **INV-03 (every operation is
     authorised)** as a ghost-checked state predicate over the four modelled operations
     (5 → 6 invariants), and
  2. add a blocking **CI gate + local script** (`scripts/check-formal.mjs` + a `formal` job) so
     the model check is enforced and reproducible, not a manual ritual.
- **It does NOT change any status:** level 7 stays **Not met**, no invariant moves from `tested`
  to `proven` — the model is still a MODEL, not a refinement proof. The docs are updated to say
  so honestly (six, not five; enforced, but not proven).
- Nothing here is overclaimed: a local machine cannot prove the Rust refines the model without
  Kani or a refinement proof, both of which are out (Kani absent; refinement proof = weeks).

---

## Tool availability (VERIFIED)

All commands run in `pwsh` on this machine on 2026-12-11. Output pasted verbatim.

### Kani — **ABSENT**

```powershell
Get-Command cargo-kani     # -> (no output: not found)
Get-Command kani           # -> (no output: not found)
cargo kani --version       # -> error: no such command: `kani`
                           #        help: a command with a similar name exists: `yank`
Get-ChildItem "$env:USERPROFILE\.cargo\bin" -Filter "kani*"   # -> (none)
cargo install --list | Select-String kani                     # -> (none)
rustup component list | Select-String kani                    # -> (none)
where.exe kani ; where.exe cargo-kani                          # -> (none)
```

**Verdict: cargo-kani / kani is not installed in any form.** Installing it requires a network
fetch (`cargo install --locked kani-verifier` then `cargo kani setup`, which downloads a CBMC
toolchain) — a heavy, non-local step, and a decision the owner has not taken. So the Kani branch
of the deliverable is **out of reach this round** and must be recorded as deferred (see G-F2).

### Java — **PRESENT**

```powershell
java -version
```

```
openjdk version "21.0.12.1" 2026-08-18 LTS
OpenJDK Runtime Environment Microsoft-14941484 (build 21.0.12.1+1-LTS)
OpenJDK 64-Bit Server VM Microsoft-14941484 (build 21.0.12.1+1-LTS, mixed mode, sharing)
```

**Verdict: Java 21 present.** TLA+ tools (TLC) need Java 11+ (per `formal/tla/README.md`); 21 is fine.

### tla2tools.jar — **PRESENT (inside the repo's scratch dir)**

```powershell
Get-ChildItem E:\gh\uvo -Recurse -Filter "*.jar"
# -> E:\gh\uvo\.copilot-tmp\tla2tools.jar
```

The jar lives at **`E:\gh\uvo\.copilot-tmp\tla2tools.jar`**. `.copilot-tmp/` is globally
git-ignored, so the jar is **not committed** — a CI job must download it (the recipe is already
in `formal/tla/README.md`). The README's run command references `..\..\.copilot-tmp\tla2tools.jar`.

### TLC actually runs the existing model cleanly — **VERIFIED by execution**

Run in a temp directory **outside** the repo (to avoid writing `formal/tla/states/` into the
tree), with the repo's own `.tla` and `.cfg` copied in:

```powershell
java -XX:+UseParallelGC -cp E:\gh\uvo\.copilot-tmp\tla2tools.jar tlc2.TLC `
     -deadlock -workers 4 -config UvoTransition.cfg UvoTransition.tla
```

Tail of the real output:

```
Computing initial states...
Finished computing initial states: 1 distinct state generated at 2026-12-11 10:50:00.
Model checking completed. No error has been found.
  Estimates of the probability that TLC did not check all reachable states
  because two distinct states had the same fingerprint:
  calculated (optimistic):  val = 7.0E-14
3457 states generated, 424 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 4.
The average outdegree of the complete state graph is 1 (minimum is 0, the maximum 31 and the 95th percentile is 5).
Finished in 01s at (2026-12-11 10:50:00)
```

**Verdict:** the documented run (`formal/tla/README.md`) is reproducible — **`No error has been
found`**, **424 distinct states**, depth 4, exit 0. The model+config as committed are green.

### CI has no formal job — **VERIFIED**

```powershell
rg -n "formal|tla|TLC|tla2tools|java" .github/workflows
# -> no matches for TLA/TLC/tla2tools/java/formal in ci.yml or benchmarks.yml
```

`.github/workflows/ci.yml` jobs are: `conformance` (workspace tests + differential conformance
+ spec gate + site pages), `mutation`, `mutation-surfaces`, `mutation-record`, `site`,
`ledger-codwen`. **No job runs TLC.** The formal model is therefore unenforced by automation.

---

## Exact deliverable

**Scope of the round:** make the formal model **cover one more invariant and be enforced**, and
write down honestly what is still not proven. Two parts, both locally runnable.

### Part 1 — Extend the TLA+ model: add INV-03 (authorisation) as a ghost predicate

**Why this invariant.** `formal/invariants/invariants.md` (VERIFIED) lists INV-03 among the
fifteen "not modelled". Unlike INV-05/10/13/16/17/18/19/20, INV-03 needs **no new operation and
no new state type**: the model already has `identities` (device trust), `mandates`
(principal→delegate) and four operations whose guards already encode authorisation. It is the
one further invariant that the *existing* abstraction can genuinely check as a state predicate —
matching the repo's own "why ghosts, not just guards" rationale in `formal/invariants/invariants.md`.

**File:** `formal/tla/UvoTransition.tla`.

1. **Add a ghost variable** to the `VARIABLES` block:

   ```tla
   unauthorized,  \* GHOST: tx ids whose signer was NOT authorised for that operation
   ```

   and to `vars`:

   ```tla
   vars == << objects, identities, mandates, applied,
              issued, consumed, appliedCount, issuers, badTrust, unauthorized >>
   ```

2. **Initialise** it in `Init` (`/\ unauthorized = {}`).

3. **Add one helper predicate** mirroring the Rust authorisation of `apply_transfer`:

   ```tla
   \* Authorisation for a Transfer: the owner, or a mandated delegate, with a trusted device.
   Authorised(owner, sid, sdev) ==
       \/ ( sid = owner /\ Trusted(sid, sdev) )
       \/ ( \E d \in Identities :
               <<owner, d>> \in mandates /\ sid = d /\ Trusted(sid, sdev) )
   ```

4. **In every one of the four operations**, keep the existing guard, and add one conjunct that
   records the operation's authorisation decision into the ghost. Because the guards already
   *require* the condition, the ghost stays `{}` — its job is to become non-empty (and fail the
   invariant) if someone removes a guard. Exactly the `badTrust` pattern.

   - `Transfer`: replace the inline disjunction in the guard with `Authorised(owner, sid, sdev)`
     (semantically identical), then
     ```tla
     /\ unauthorized' = IF Authorised(owner, sid, sdev) THEN unauthorized ELSE unauthorized \cup {t}
     ```
   - `Issue`: `/\ unauthorized' = IF IsIssuer(a, sid) THEN unauthorized ELSE unauthorized \cup {t}`
   - `Delegate`: `/\ unauthorized' = IF sid = principal THEN unauthorized ELSE unauthorized \cup {t}`
   - `BindIdentity`:
     ```tla
     /\ unauthorized' = IF ( ( viaRecovery  => (sid = identity /\ sdev \in newDevices) )
                          /\ ( ~ viaRecovery => (sid = identity /\ sdev \in identities[sid]) ) )
                        THEN unauthorized ELSE unauthorized \cup {t}
     ```

5. **Add the invariant predicate** beside the others:
   ```tla
   \* INV-03: no operation was ever executed by an unauthorised signer.
   Inv03Authorised == unauthorized = {}
   ```

**File:** `formal/tla/UvoTransition.cfg` — add `Inv03Authorised` to the `INVARIANTS` list.

**State-count impact (EXPECTED).** Adding a `SUBSET TxIds` ghost (`TxIds = {1,2,3}`) multiplies
the distinct-state count by up to 2³. The exact number **must be re-measured** by the implementer
and the number in `formal/tla/README.md` ("424 distinct states") updated to the new value; the
model in `formal/tla/states/` is regenerated by TLC. TLC finishes in ~1 s at this size, so the
extension stays trivially fast.

**Command that must exit 0 (VERIFIED shape, re-run after implementing):**

```powershell
cd formal\tla
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC `
     -deadlock -workers 4 -config UvoTransition.cfg UvoTransition.tla
```

Expect the final block to read `Model checking completed. No error has been found.` followed by
`<N> states generated, <M> distinct states found, 0 states left on queue.` and exit 0.

**Docs to update in the SAME commit** (repo rule: an invariant change updates its status file):

- `formal/invariants/invariants.md`: "checks **five** of the twenty invariants" → **six**; add
  the `Inv03Authorised` row to the correspondence table (INV-03 → `uvo-execution::apply` /
  `identity_authorised` → `inv03_authorization_positive` / `_negative`); remove INV-03 from the
  "invariants the model does NOT state" list.
- `formal/tla/README.md`: "five of the twenty" → "six"; add `Inv03Authorised` to the invariant
  list and INV-03 to the "Operations/Invariants" section; update the state count.
- `.github/workflows` note below.

*(OPTIONAL strengthening, not required.* Widen the constants to two assets with two distinct
issuers — `Assets == {"a1","a2"}`, `IssuerOf == [a1 |-> "id1", a2 |-> "id2"]` — which strengthens
INV-01/INV-04 across asset classes and lets a `Inv14AssetsDistinct` predicate be stated. Re-run
TLC to confirm it still finishes in seconds before committing. Marked OPTIONAL because it risks a
larger state space and is not needed to close the covered B-gaps.)*

### Part 2 — Gate the model in CI (make the check enforced, not manual)

**Why.** This repo's stated principle (`governance/LEVELS.md`: "a level is met only if a command
shows it") and its whole mutation/conformance discipline demand that the formal check be a
blocking gate like the others. Today it is a manual recipe.

**File (new):** `scripts/check-formal.mjs` — mirrors the existing `scripts/check-mutants*.mjs`
shape:

1. Locate `tla2tools.jar` (cache dir, e.g. `E:\gh\uvo\.copilot-tmp\tla2tools.jar` locally, a
   temp cache dir in CI); download it if absent
   (`https://github.com/tlaplus/tlaplus/releases/latest/download/tla2tools.jar`).
2. Copy `formal/tla/UvoTransition.{tla,cfg}` to a temp working dir (so TLC's `states/` metadata
   never dirties the tree).
3. Run `java -cp <jar> tlc2.TLC -deadlock -workers 4 -config UvoTransition.cfg UvoTransition.tla`.
4. **Exit 0** iff stdout contains `No error has been found.` and `0 states left on queue`. **Exit
   1** if TLC reports an error / a counterexample trace. **Exit 2** on a setup failure (no jar,
   no java). Print the distinct-state count for the record.

**File:** `.github/workflows/ci.yml` — add a `formal` job:

```yaml
  formal:
    name: TLA+ model check (blocking)
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v5
      - uses: actions/setup-java@v5
        with:
          distribution: temurin
          java-version: '21'
      - uses: actions/setup-node@v4
        with:
          node-version: '24'
      - name: TLA+ model check
        run: node scripts/check-formal.mjs
```

**Command that must exit 0:**

```powershell
node scripts/check-formal.mjs
```

Optionally register the job as a required check on `main` (the repo already makes the two mutation
jobs required — VERIFIED in `governance/LEVELS.md`).

*(OPTIONAL, and explicitly NOT the deliverable — a cheap test-depth increase for G-T3, only if the
owner wants it in this round.)* Add one proptest to `crates/uvo-format/tests/properties.rs`:
canonicality is **closed under decode** — for arbitrary `any::<Vec<u8>>()`, if
`decode_value(bytes).is_ok()` then `to_canonical(&decoded) == bytes`. The generic decoder already
enforces ascending key order by raw-byte comparison (`crates/uvo-format/src/lib.rs:740-751`,
VERIFIED), so this should hold; it is a stronger statement than the existing round-trip test and
costs one function.)

---

## LEVELS + invariants-status text

**Does the deliverable change any status? NO.** It does not prove any Rust invariant (the TLA+
model is not a refinement proof) and touches nothing a level-7 criterion asks for beyond the model
count. So:

- `governance/LEVELS.md` line 32 table row stays **`| 7 | Security Ready | **Not met** |`**.
- `docs/invariants-status.md` — no invariant moves from `tested` to `proven`; the "proven" claim
  stays a negative. The text below is a **prose update only** (evidence + honesty), not a status move.

### EXACT replacement — `governance/LEVELS.md`, §7 (currently lines 135–146)

Replace:

```markdown
## 7. Security Ready — Not met

**Exit criteria.** The cryptography is third-party audited; keys can be held in
hardware; the invariants are machine-checked (proven), not merely tested; the
parser is fuzzed to a production bar.

**Evidence.** `docs/limitations.md` ("Cryptography", "Verification");
`docs/invariants-status.md`.

**Why not met.** "No third-party audit"; "No hardware key protection"; "No
machine-checked proof… No invariant is marked *proven*"; the property and fuzz
suites are "shallow relative to a production system". The 20 invariants are
`tested`, not `proven`.
```

with:

```markdown
## 7. Security Ready — Not met

**Exit criteria.** The cryptography is third-party audited; keys can be held in
hardware; the invariants are machine-checked (proven), not merely tested; the
parser is fuzzed to a production bar.

**Evidence.** `docs/limitations.md` ("Cryptography", "Verification");
`docs/invariants-status.md`; `formal/tla/` (the bounded TLA+ model), now checked
by TLC in CI — the `formal` job runs `node scripts/check-formal.mjs`, which must
print `No error has been found.`

**Why not met.** "No third-party audit"; "No hardware key protection"; "No
machine-checked proof… No invariant is marked *proven*". The 20 invariants are
`tested`, not `proven`. The TLA+ model checks **six** of the twenty invariants
(INV-01, INV-02, INV-03, INV-04, INV-08, INV-12) over every reachable state of a
bounded abstraction, and that check is now a blocking CI gate — but it remains a
**MODEL, not a refinement proof**: it does not prove the Rust implements the
model. `cargo-kani` is not installed on the development machine and no Kani
harness exists, so the Kani target the plan calls for
(`docs/00-master-plan.md` §9, byte parser + canonical encoding) is **deferred, not
delivered**. The property and fuzz suites remain "shallow relative to a
production system".
```

*(The line 32 summary-table row is unchanged. If the implementer prefers, the row's note can gain
a trailing `(**6/20** model-checked in CI)` — cosmetic, not required.)*

### EXACT replacement — `docs/invariants-status.md`, the "proven" bullet (currently lines 41–43)

The deliverable does **not** change what "tested" or "proven" mean. The current text is still
true. Apply this **one-bullet prose addition** so a reader sees the model's real reach:

Replace:

```markdown
- **proven** — nobody has produced a machine-checked proof (`formal/tla/` holds
  the model of the transition function, not a proof of its refinement). No
  invariant is marked *proven*.
```

with:

```markdown
- **proven** — nobody has produced a machine-checked proof (`formal/tla/` holds
  the model of the transition function, not a proof of its refinement). No
  invariant is marked *proven*. The TLA+ model is checked by TLC in CI
  (`scripts/check-formal.mjs`) and states six of the twenty invariants
  (INV-01/02/03/04/08/12) over the reachable states of a bounded abstraction — a
  regression guard on the model, not a proof covering the engine.
```

**Not needed:** `docs/limitations.md` (Verification) — its two claims ("`formal/tla/` … does not
prove the Rust refines the model"; "No invariant is marked *proven*") remain true; no edit
required. (Optionally add the CI-gate sentence for symmetry; cosmetic.)

---

## B-gaps verdicts (from `docs/status/2026-12-11-uvo-final-research/B-gaps-inventory.md`)

| id | Verdict | One line |
|---|---|---|
| **G-T1** | **OUT** (documented, unchanged) | "No invariant is machine-checked" needs a refinement proof or Kani — Kani is absent (VERIFIED), a refinement proof is weeks (L). The deliverable changes no invariant to `proven`; the gap stays in `docs/limitations.md`. |
| **G-T2** | **IN (partial)** | Model coverage 5 → **6 of 20** (INV-03 added over the four modelled operations); the other 14 still need locks/expiry/mandates/multi-signer/class-mixing operations (L) — out of this round. |
| **G-F1** | **IN (partial)** | Model coverage 5 → 6 and now **CI-gated** so the model cannot silently rot; the refinement proof (Rust ⊑ TLA+) is OUT (L). |
| **G-F2** | **OUT** (recorded, deferred) | `cargo-kani`/`kani` is absent on this machine (VERIFIED) and installing it is a heavy network step; no Kani harness is delivered. The deliverable records the exact absence + install recipe so a future round can close it. |
| **G-Z1** | **OUT** | A production fuzz bar means unbounded/continuous campaigns (M, infra + wall-clock); not achievable or meaningful as a one-round local deliverable. |
| **G-T3** | **IN (partial, OPTIONAL)** | The optional canonicality-closed-under-decode proptest deepens the property suite locally; the "production bar" for fuzz remains OUT (see G-Z1). |

Net: this round closes **T2** and **F1** partially (coverage + enforcement), records **T1/F2/Z1**
as out-of-scope with exact reasons, and leaves **T3** optionally improved — no overclaim, and the
master plan's Kani promise is neither silently dropped nor falsely marked done.
