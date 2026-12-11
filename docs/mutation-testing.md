# Mutation testing of the UVO codebase

Mutation testing answers one question the ordinary test suite cannot: **is the
test suite actually testing anything?** cargo-mutants edits the source under
test (flips a `&&` to `||`, deletes a `!`, replaces a function body with `Ok(())`,
and so on), rebuilds, and re-runs the whole test suite. If the suite still
passes, the mutant **survived** -- the edited behaviour is not pinned by any
test, and the invariant that mutant belongs to is effectively unverified.

For UVO this matters directly: `crates/uvo-execution/tests/invariants.rs` holds
40 tests (INV-01..INV-20, each with a positive and a negative half) that claim to
pin the engine, so a surviving mutant in `crates/uvo-execution/src/lib.rs` is an
invariant whose test does not actually test it. The gate now covers **every
library crate and the CLI** -- 14 files, listed under Configuration -- because
the same question applies to the canonical codec, the authority rules, the
transaction model, the HIDE adapter and the conformance runner.

## How to run it

One-time tool install (cargo-mutants is the only extra tool):

    cargo install cargo-mutants        # measured with v27.1.0

Then, from the repository root:

    # Raw run. --timeout is a per-mutant wall-clock bound, in seconds; which
    # files are mutated comes from .cargo/mutants.toml.
    cargo mutants --workspace --timeout 120

    # The gate wrapper: same run, then FAILS if any mutant survived.
    node scripts/check-mutants.mjs

The wrapper adds `--workspace` and `--timeout 120` when you do not pass them,
forwards everything else to cargo-mutants, and exits `1` if any mutant survived,
`0` if all were caught, `2` if the run produced no report. `--workspace` is not
decoration: the scope spans several packages, and a single `-p` would mutate only
one of them while the gate still reported success. It is a **blocking gate**: the
`mutation` job in `.github/workflows/ci.yml` runs it on every push, so a pull
request that leaves a mutant alive fails CI.

Narrow a run while iterating (for example while writing the test that kills one
survivor), or re-check a group with a regex alternation:

    node scripts/check-mutants.mjs -F "delete ! in apply_revoke_mandate"
    node scripts/check-mutants.mjs -F "apply_unlock|in delta|require_known"

When the CLI is what changed, the CLI slice is the pre-push check: 91 mutants,
measured at five minutes on the development machine, and it is the same scope CI
gates.

    node scripts/check-mutants.mjs -F apps/uvo-cli

The report is written to `target/mutants.out/` (see Configuration). The two
files that matter are `missed.txt` (survivors) and `caught.txt`. Transcribing the
summary into this document is what `scripts/check-mutation-doc.mjs` checks, in
its own CI job: the block below, the headline line and the "all" row of the
per-slice table must agree with the recorded run in `docs/mutation-latest.json`,
and the size of the scope must agree with `.cargo/mutants.toml`. After a local
run, record it and let the guard tell you which statement is still behind:

    node scripts/check-mutation-doc.mjs --from-target --runtime 34m --source "local run"

## Configuration

`.cargo/mutants.toml` scopes the run:

- `examine_globs` -- the 14 mutation targets: the eleven library crates that
  carry logic (`uvo-execution`, `uvo-types`, `uvo-crypto`, `uvo-ownership`,
  `uvo-value`, `uvo-state`, `uvo-storage`, `uvo-authority`, `uvo-transaction`,
  `uvo-format`, `uvo-hide`) and the CLI's three sources (`main.rs`, `genesis.rs`,
  `conformance.rs`). Only library and binary sources: the tests are the oracle
  that must catch each mutant, so mutating them would prove nothing.
  The two 2026-12-11 economic-engine crates (`uvo-sim`, `uvo-accounting`) are
  NOT in the recorded scope yet: their internals are pinned by exact frozen-value
  tests and a narrowed run over them reports 237 mutants / 0 missed
  (`node scripts/check-mutants.mjs -F "uvo-sim|uvo-accounting"`), but folding them
  into the single full-scope run is a separate ~60-minute quiet-machine
  re-measurement, so the recorded totals stay coherent at 14 targets until then.
- `test_package` is **deliberately NOT set**. It runs ONE package's tests for
  EVERY mutant, which is wrong the moment the scope spans more than one crate;
  with it unset, cargo-mutants runs the tests of the package each mutant belongs
  to, which is what the gate needs.
- `exclude_re` -- the mutants that are **provably equivalent**, each with the
  reason it cannot be killed. Today there are three classes: the five
  `replace | with ^ in Encoder::write_head` and the one in `Encoder::bool`
  (OR and XOR agree because the `major << 5` bits and the additional-information
  bits never overlap), and
  `HybridVerifier::algorithm -> u16 with 1` (the constant it returns IS 1).
  Nothing else is excluded: an exclusion without a proof is a hidden survivor.
- `output = "target"` -- write the report under `/target/`, which the repository
  already ignores (a bare `mutants.out/` in the repository root is not ignored).
- `minimum_test_timeout = 60.0` -- a floor on the auto-computed test timeout.

Adding a file here is the LAST step for its crate, never the first: the gate must
be green at every commit, so the survivors in a newly covered file have to be
killed (by tests, not by exclusion) before the file is listed.

Note on cargo-mutants 27.1.0: the configuration file has **no `timeout` key** --
`cargo mutants --emit-schema config` rejects it as an unknown field. The
per-mutant wall-clock bound is the `--timeout` CLI flag, which the wrapper and
the documented commands pass explicitly.

## Latest measured result -- 2026-12-11 (green)

Command -- the gate, exactly as the wrapper runs it:

  node scripts/check-mutants.mjs

Environment: cargo-mutants 27.1.0, the workspace's stable toolchain, a warm
`target` directory. Runtime: **67m for the whole 14-file scope** (on a loaded
development machine, with other agents building beside it). Source: a local gate run
on 2026-12-11 -- the same numbers the machine-readable record
`docs/mutation-latest.json` holds, which `scripts/check-mutation-doc.mjs` checks
this section against.

Summary line (verbatim):

  792 mutants tested in 67m: 714 caught, 78 unviable

The wrapper's own summary (verbatim), and its exit status:

  check-mutants summary
    generated : 792
    caught    : 714
    missed    : 0
    unviable  : 78
    timeout   : 0

  check-mutants: PASS - every generated mutant was caught.
  GATE_EXIT=0

| Outcome   | Count | Meaning                                                          |
| --------- | ----- | ---------------------------------------------------------------- |
| generated | 792   | mutants the tool created from the 14 files in the scope           |
| caught    | 714   | the suite failed on the mutant -- the mutated behaviour is pinned |
| missed    | 0     | **no survivors** -- every viable mutant is pinned by a test       |
| unviable  | 78    | the mutated code did not compile (not a test-quality signal)      |
| timeout   | 0     | no mutant exceeded the 120 s bound                                |

Mutation score (caught / viable mutants) = **714 / 714 = 100 %**. Counting the
78 unviable mutants as generated code, 714 / 792 = 90.2 % of all mutants were
caught.

The unviable mutants are all the same mutator family -- "replace the body
with a `Default::default()`-based value" -- applied to a function whose return
type has no `Default` (`Device`, `Identity`, `Signature`, `VerifyingIdentity`,
`TxBody`, `&ValueObject`, `Leg`, `AssetClassId`, and the id newtypes, none of
which derive it). They are not a test-quality signal: there is no behaviour to
pin, because the mutant does not compile. The one added by the BURN/CONSUME wave is
`resolve_destroyable -> Ok(vec![Box::leak(Box::new(Default::default()))])`, which
cannot compile because `&ValueObject` has no `Default`. The two added by the
EXCHANGE wave (GD-0006) are `resolve_leg -> Ok(Default::default())` (its
`AssetClassId` result has no `Default`) and
`run_scenario::build_exchange_leg -> Ok(Default::default())` (its `Leg` result
has none either). They also include the **11 the LEASE wave (GD-0007) added** on
2026-12-10: `apply_lease`, the `LeaseExpired` and `LeaseToOwner` codes, the
`TxBody::Lease` variant, the `Lease` discriminant and its encoder arm, the
`lease` scenario op -- every one caught by the tests added in
`crates/uvo-execution/tests/invariants.rs` and
`crates/uvo-transaction/tests/mutation_coverage.rs`, with no survivor on the
first run.

The PLEDGE wave (GD-0008) added 6 more generated mutants on 2026-12-10 -- the
run went from 724 generated / 651 caught to 730 / 657, with the unviable count
unchanged at 73, so every one of the six is pinned by a test. The code the wave
added is `apply_pledge` and the `encumbrance_prelude` it shares with LEASE, the
`PledgeToOwner` rejection code, the `TxBody::Pledge` codec arms and the `pledge`
scenario op.

The LEND wave (GD-0009) added 26 more on the same day -- 730 / 657 → **756 /
682**, with the unviable count moving 73 → 74 -- so 25 of the 26 are pinned by
tests on the first run. It is the largest wave of this family and the first whose
state encoding changed: `apply_lend`, `discharge_repaid_loans` (the repayment
rule inside `apply_transfer`), the four codes (`ObjectOnLoan`, `LendToOwner`,
`LoanDue`, `BorrowerInDefault`), the `Loan` record and its `is_defaulted`
predicate, the `TxBody::Lend` codec arms, the eleventh `State` field and the
`lend` scenario op. The 13 tests added to
`crates/uvo-execution/tests/invariants.rs`, the `Loan` round-trip in
`crates/uvo-ownership` and the codec cases in
`crates/uvo-transaction/tests/mutation_coverage.rs` pin them.

The ATTEST wave (GD-0010) added 17 more on the same day -- 756 / 682 → **773 /
697**, with the unviable count moving 74 → 76. The first run over it left
**one survivor**, and it is the most instructive of the whole series: the CLI's
`attest` op validates the digest length with a match guard
(`Ok(bytes) if bytes.len() == 32`), and a mutant that replaces the guard's
condition with `true` changes no *acceptance* decision at all -- every digest the
scenario uses is the right length -- it only decides whether a short digest is
reported or copied into a fixed-size buffer (which would panic and take the whole
run down with it). The scenario could not see it because the scenario never sends
a malformed digest. It was killed by `a_short_attest_digest_is_reported_not_panicked`,
a CLI test that feeds a 2-byte digest and asserts the run REPORTS the length
problem rather than panicking; the kill was verified by hand, with an explicit
`false` check on both sides. The code the wave added is `apply_attest`, the
`AttestationExists` code, the `Attestation` record, its `derive_id` and the
twelfth `State` field, the `TxBody::Attest` codec arms, the `attest` scenario op
and the digest-length arm of that op.

The PROVE wave (GD-0011) added 8 more on the same day -- 773 / 697 → **781 /
705**, the unviable count unchanged at 76. The first run over it left **one
survivor of exactly the same shape as ATTEST's**: pasting the id-parsing arm into
the CLI's `prove` op reproduced the `Ok(bytes) if bytes.len() == 32` guard, whose
replacement by `true` panics on a short id instead of reporting it, and which no
scenario can see because no scenario sends a malformed id. It was killed by
`a_bad_prove_attestation_id_is_reported_not_panicked`, a CLI test that feeds a
2-hex-character id AND a non-hex id and requires both to be reported (kill
verified by hand, with an explicit `false` check on both sides). The code the
wave added is `apply_prove`, the `AttestationNotFound` code, the `TxBody::Prove`
codec arms (a two-field body, the shortest in the registry), the `prove` scenario
op in the CLI and the id-parsing arm it shares with the frozen-vector tests. No
state field: a proof records nothing.

The 683 generated mutants include the **22 the BURN/CONSUME wave added**
(GD-0004): `apply_burn`, `apply_consume`, `resolve_destroyable`, the
`UnauthorizedBurn` code, the two new `TxBody` variants and the two new
`Instruction` discriminants -- every one caught by the tests added in
`crates/uvo-execution/tests/invariants.rs` and
`crates/uvo-transaction/tests/mutation_coverage.rs`. They also include the **4
the conformance-runner change added** on 2026-12-08 (`run_path`, `run_default`
and the vector-collecting walk in `apps/uvo-cli/src/conformance.rs`), all four
caught by `apps/uvo-cli/tests/cli.rs` and the unit tests beside the runner.
They also include the **14 the REDEEM wave (GD-0005) added** on 2026-12-10:
`apply_redeem`, the `UnauthorizedRedemption` code, the `TxBody::Redeem` variant,
the `Redeem` discriminant and its encoder arm -- every one caught by the tests
added in `crates/uvo-execution/tests/invariants.rs` and
`crates/uvo-transaction/tests/mutation_coverage.rs`. They also include the **30
the EXCHANGE wave (GD-0006) added** on 2026-12-10: `apply_exchange`, `resolve_leg`,
`authorise_leg`, the `Leg` type, the `TxBody::Exchange` variant, the `Exchange`
discriminant and its encoder arms, and the `exchange` scenario op in the CLI.
The first run over them left **11 survivors** -- the whole mandate/authority
branch of `authorise_leg` (the `principal`, `revoked` and `permissions` clauses
and the delegate-device check), the `output.to != owner` charge, the per-leg
class guard, and the two output-index increments -- and seven tests were added to
`crates/uvo-execution/tests/invariants.rs` to kill every one of them (a
mandate-authorised exchange and its four refusals, a merge of two same-class
inputs in one leg, and two equal outputs numbered apart). Nothing is excluded to
make the gate pass.

## Programme history: how the scope was widened crate by crate

The gate was never left red between slices. Each file was added to
`examine_globs` only once a preliminary run over it reported `missed 0`, and the
slice was then re-run as a whole before being committed. The measured per-slice
totals, each from its own run:

| Slice | Files covered | Mutants tested | Caught | Unviable | Missed |
| --- | --- | --- | --- | --- | --- |
| 0 | `uvo-execution` (the engine) | 74 | 71 | 3 | 0 |
| 1 | + `uvo-types`, `uvo-crypto`, `uvo-ownership` | 131 | 119 | 12 | 0 |
| 2 | + `uvo-value`, `uvo-state`, `uvo-storage` | 228 | 202 | 26 | 0 |
| 3 | + `uvo-authority`, `uvo-transaction` | 361 | 318 | 43 | 0 |
| 4 | + `uvo-format` | 173 | 167 | 6 | 0 |
| 5 | + `uvo-hide`, the CLI | 109 | 88 | 21 | 0 |
| all | the 14 files, the gate itself | 792 | 714 | 78 | 0 |

Slices 1-5 are cumulative (slice 3 covers the nine files of slices 0-3), so the
"all" row is the gate over the union of every slice. It is re-measured whenever
the covered code changes; the value above is the 2026-12-10 run, re-measured
after the LEASE (GD-0007), PLEDGE (GD-0008) and LEND (GD-0009) waves added code
to `uvo-execution`, `uvo-transaction`, `uvo-state` and the CLI. It was re-measured
again on 2026-12-11, after the mandate-chain verifier added 11 mutants to
`uvo-authority` (781 → 792); every one is caught. The date, the numbers and the size of the scope are
checked against `docs/mutation-latest.json` by `scripts/check-mutation-doc.mjs`
in CI, so this table cannot drift from the recorded run unnoticed.

The kinds of survivor that turned up, and what now pins each:

- **Codec boundaries** (`uvo-format`): every header boundary (23/24, 255/256,
  65535/65536, 2^32), every documented rejection, and the size limits -- which
  needed a byte string of *exactly* `MAX_BYTES` to distinguish `>` from `>=`.
- **A transaction id must bind every field** (`uvo-transaction`): the test
  recomputes the id from domain, chain, timestamp, nonce, body and signers and
  compares, so dropping any input from the hash is caught.
- **Conjunctions that only ever see `true`** (the CLI's `run_genesis`): the
  conservation check was five `&&`-ed comparisons, and the scenario only reaches
  an input where every term is true, so `&& -> ||` survived every test. It is now
  a named function, `conservation_holds`, tested with each term made wrong in
  turn.
- **The process entry point** (`main.rs`): `fn main` decides the exit status and
  `std::process::ExitCode` exposes no value, so no in-process test can observe
  it. `apps/uvo-cli/tests/cli.rs` spawns the real binary -- which cargo-mutants
  rebuilds for each mutant -- and asserts the exit status and stdout of every
  command, including the refusal paths.
- **A clock that must advance** (the conformance runner): the scenario clock is
  what makes two otherwise byte-identical operations two different transactions,
  so the test asserts that a repeated issue is accepted twice instead of being
  refused as a replay of itself.
- **An identity named by the scenario must not also be aliased**: the runner
  keeps an `anon-<hex8>` alias for signers the scenario never named, and a
  crafted scenario shows the alias cannot be used to reach a named identity.

## History: the 30 mutants that survived once, and the test that now kills each

An earlier run of the same command reported **41 caught / 30 missed** (a 57.7 %
score). That list was kept rather than hidden, because it is the audit trail of
what the suite was not checking. Every one of those 30 is caught now; the table
names the test added to `tests/invariants.rs` for it. Nothing in the engine was
changed to make a mutant "unreachable" -- only tests were added.

The mutants are identified by their cargo-mutants **description**, which is the
durable identifier. The earlier revision of this table also carried a
`line:col` for each row; the BURN/CONSUME wave (GD-0004) added code to
`crates/uvo-execution/src/lib.rs` (`resolve_destroyable`, `apply_burn`,
`apply_consume`, the `UnauthorizedBurn` code) and moved those positions, so they
are not reprinted rather than reprinted wrong.

| Mutant (all in `crates/uvo-execution/src/lib.rs`) | Killed by |
| --- | --- |
| `Display for RejectionCode::fmt` -> `Ok(default)` | `a_rejection_renders_as_code_and_detail` |
| `Display for Rejection::fmt` -> `Ok(default)` | `a_rejection_renders_as_code_and_detail` |
| `&& -> \|\|` in `identity_authorised` | `a_device_alone_does_not_authorise_a_signer` |
| `+= -> *=` in `apply` | `the_sequence_number_advances_on_every_applied_transaction` |
| `validate` -> `Ok(())` | `validate_rejects_exactly_what_apply_rejects` |
| `require_known` -> `Ok(())` | `an_output_to_an_unknown_identity_is_refused` |
| `a != object.asset` -> `true` | `two_inputs_of_the_same_asset_may_be_transferred_together` |
| `&& -> \|\|` in the mandate `find` (three mutants) | `a_mandate_authorises_only_its_principals_objects` |
| `apply_revoke_mandate` -> `Ok(())` | `revoking_a_mandate_stops_the_delegate` |
| `delete !` in `apply_revoke_mandate` | `revoking_a_mandate_stops_the_delegate` |
| `== -> !=` in `apply_bind_identity` (founding branch) | `a_founding_bind_must_be_signed_by_its_own_device` |
| `&& -> \|\|` in `apply_bind_identity` (founding branch) | `a_founding_bind_must_be_signed_by_its_own_device` |
| `delete !` in `apply_bind_identity` (founding branch) | `a_founding_bind_must_be_signed_by_its_own_device` |
| `&& -> \|\|` in `apply_bind_identity` (recovery branch) | `an_identity_update_needs_a_device_of_that_identity` |
| `&& -> \|\|` in `apply_bind_identity` (ordinary branch) | `an_identity_update_needs_a_device_of_that_identity` |
| `+ -> *` in `apply_bind_identity` | `an_accepted_identity_update_advances_the_epoch` |
| guard `existing != object.owner` -> `true` | `a_lock_may_cover_two_objects_of_one_owner` |
| guard `existing != object.owner` -> `false` | `a_lock_may_not_cover_objects_of_different_owners` |
| `!= -> ==` in `apply_lock` | `a_lock_may_cover_two_objects_of_one_owner` |
| `apply_unlock` -> `Ok(())` | `unlock_by_the_holder_frees_the_object` |
| `delete !` in `apply_unlock` | `unlock_by_the_holder_frees_the_object` |
| `== -> !=` in `apply_unlock` | `unlock_by_the_holder_frees_the_object` |
| `delta` -> `0`, `1`, `-1` (three mutants) | `delta_and_total_supply_all_report_the_movement` |
| `- -> +`, `- -> /` in `delta` | `delta_and_total_supply_all_report_the_movement` |
| `total_supply_all` -> `Default` | `delta_and_total_supply_all_report_the_movement` |

Three of these were correctness gaps rather than coverage gaps, and they are the
reason this work mattered: a `&& -> ||` in the mandate `find` or in
`identity_authorised` makes the engine **more permissive** (it would accept an
authority it should refuse), and `apply_revoke_mandate -> Ok(())` would have left
the `revoked_mandates` set empty, so a revoked mandate kept working. The suite
was green through all of it.

## The out-of-workspace surfaces (gated separately)

Three surfaces are their own cargo workspaces, so they can never ride in the
`--workspace` run: `benchmarks` (a standalone measurement harness), `sdk/wasm`
(the wasm32 target, excluded in the root `Cargo.toml`) and `fuzz` (its own
workspace). Each carries its own `.cargo/mutants.toml`, and one wrapper runs all
three and fails on any survivor:

    node scripts/check-mutants-surfaces.mjs

or one surface at a time, from its own directory:

    cd benchmarks      && cargo mutants --timeout 120
    cd sdk/wasm        && cargo mutants --timeout 120
    cd fuzz            && cargo mutants --timeout 120

Measured result (2026-12-08, the wrapper):

| Surface      | Generated | Caught | Unviable | Missed | Excluded (equivalent)                    |
| ------------ | --------- | ------ | -------- | ------ | ---------------------------------------- |
| `benchmarks` | 82        | 64     | 18       | 0      | 1 -- `< -> <=` in `run_state_growth`     |
| `sdk/wasm`   | 57        | 56     | 1        | 0      | 0                                        |
| `fuzz`       | 10        | 10     | 0        | 0      | 1 -- `\| -> ^` in `amount_from`          |

Each surface needed something beyond a config:

- **`benchmarks`** is a binary crate with no tests, so its oracle is an in-file
  `#[cfg(test)] mod tests` (cargo-mutants never mutates test code) plus a
  `tests/cli.rs` that spawns the built binary for the `fn main` mutant. The timing
  functions are pinned only for their *shape* -- throughput `> 1.0`, latency
  `> 0`, the `u128::MAX` encoding `== 18` bytes -- because a timing sample has no
  exact value. The nonce policy (`1_000_000 + i`, ...) was **extracted** into
  named `issue_nonce` / `transfer_nonce` / `growth_nonce` functions (behaviour
  unchanged) so the offset arithmetic is pinned by a test instead of being buried
  in a timing loop no assertion could reach. The one excluded mutant is a guard
  comparison whose only possible difference is a panic that provably cannot occur
  (proof in `benchmarks/.cargo/mutants.toml`).
- **`sdk/wasm`** compiles on the host -- wasm-bindgen 0.2's `JsValue` is a stub
  off wasm -- so its 57 mutants are pinned by in-file unit tests over the
  bindings' real logic (20 tests), with no exclusion.
- **`fuzz`** cannot be reached by `cargo test` at all: every `[[bin]]` is
  `test = false` and its code sits behind a `#![no_main]` `fuzz_target!` macro, so
  before the crate had a library its `cargo test` ran zero tests. The three shared
  helpers now live in a `src/lib.rs` that the two targets needing them import and
  test. The target *bodies* stay inline on purpose: as a plain `fn ...()`
  returning `()`, a body is a "replace with `()`" mutation target -- a no-op no
  test can distinguish -- so moving one would add an unkillable mutant rather than
  cover anything.

## Honesty notes

- The gate covers **every library and binary source of the cargo workspace** --
  the 14 files listed in `.cargo/mutants.toml` -- and reports `missed 0` over all
  of them. Three further surfaces are their own cargo workspaces and are gated
  separately (see the section above). Every `tests/` file is outside the scope
  **by design**: those are the oracles, and mutating them would prove nothing
  about the code they check.
- (`--workspace` alone does NOT widen the run: the `examine_globs` in
  `.cargo/mutants.toml` decides the file set. The wrapper still passes it because
  a single `-p` would mutate one package while the gate reported success.)
- The gate is green on this tree, so it is wired as a blocking CI job. On a tree
  where a mutant survives it exits `1` and fails the build -- that is its
  purpose, not an accident.
- The 70 unviable mutants are excluded from the mutation score; they are all the
  tool's "replace body with `Default`" mutator applied to functions whose return
  type has no `Default`.
- A mutation score is a statement about the *tests*, not about the code being
  correct: it says no simple edit of the engine goes unnoticed, not that the
  engine has no bugs. `docs/limitations.md` remains the place where what is not
  proven is recorded.

## Verifying the gate itself

The wrapper's failure path was proven, not assumed (2026-12-07):

- **Positive control** -- pick one mutant the suite catches and run it:
  `node scripts/check-mutants.mjs -F "replace trusted -> bool with false"`
  reports `generated 1 / caught 1 / missed 0`, prints `PASS`, and exits `0`.
- **Negative control** -- force that same mutant to survive by giving the test
  run a filter that matches no test:
  `node scripts/check-mutants.mjs -F "replace trusted -> bool with false" -- this_test_does_not_exist`
  reports `generated 1 / caught 0 / missed 1`, prints the surviving mutant, prints
  `FAIL`, and exits `1`.

So the wrapper is red exactly when a mutant survives, and green only when every
selected mutant is caught.
