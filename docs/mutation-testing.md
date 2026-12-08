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

The report is written to `target/mutants.out/` (see Configuration). The two
files that matter are `missed.txt` (survivors) and `caught.txt`.

## Configuration

`.cargo/mutants.toml` scopes the run:

- `examine_globs` -- the 14 mutation targets: the eleven library crates that
  carry logic (`uvo-execution`, `uvo-types`, `uvo-crypto`, `uvo-ownership`,
  `uvo-value`, `uvo-state`, `uvo-storage`, `uvo-authority`, `uvo-transaction`,
  `uvo-format`, `uvo-hide`) and the CLI's three sources (`main.rs`, `genesis.rs`,
  `conformance.rs`). Only library and binary sources: the tests are the oracle
  that must catch each mutant, so mutating them would prove nothing.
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

## Latest measured result -- 2026-12-07 (green)

Command -- the gate, exactly as CI runs it:

  node scripts/check-mutants.mjs

Environment: cargo-mutants 27.1.0, rustc/cargo 1.99.0, Windows,
`stable-x86_64-pc-windows-msvc`. Runtime: **30m for the whole 14-file scope**.

Summary line (verbatim):

  643 mutants tested in 30m: 573 caught, 70 unviable

The wrapper's own summary (verbatim), and its exit status:

  check-mutants summary
    generated : 643
    caught    : 573
    missed    : 0
    unviable  : 70
    timeout   : 0

  check-mutants: PASS - every generated mutant was caught.
  GATE_EXIT=0

| Outcome   | Count | Meaning                                                          |
| --------- | ----- | ---------------------------------------------------------------- |
| generated | 643   | mutants the tool created from the 14 files in the scope           |
| caught    | 573   | the suite failed on the mutant -- the mutated behaviour is pinned |
| missed    | 0     | **no survivors** -- every viable mutant is pinned by a test       |
| unviable  | 70    | the mutated code did not compile (not a test-quality signal)      |
| timeout   | 0     | no mutant exceeded the 120 s bound                                |

Mutation score (caught / viable mutants) = **573 / 573 = 100 %**. Counting the
70 unviable mutants as generated code, 573 / 643 = 89.1 % of all mutants were
caught.

The 70 unviable mutants are all the same mutator -- "replace the body with
`Default::default()`" -- applied to a function whose return type has no
`Default` (`Device`, `Identity`, `Signature`, `VerifyingIdentity`, `TxBody`,
`Decision`, and the id newtypes, none of which derive it). They are not a
test-quality signal: there is no behaviour to pin, because the mutant does not
compile.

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
| all | the 14 files, the gate itself | 643 | 573 | 70 | 0 |

Slices 1-5 are cumulative (slice 3 covers the nine files of slices 0-3), so the
"all" row is the gate over the union of every slice.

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

| Mutant (all in `crates/uvo-execution/src/lib.rs`) | Killed by |
| --- | --- |
| `115:9` `Display for RejectionCode::fmt` -> `Ok(default)` | `a_rejection_renders_as_code_and_detail` |
| `139:9` `Display for Rejection::fmt` -> `Ok(default)` | `a_rejection_renders_as_code_and_detail` |
| `162:51` `&& -> \|\|` in `identity_authorised` | `a_device_alone_does_not_authorise_a_signer` |
| `242:14` `+= -> *=` in `apply` | `the_sequence_number_advances_on_every_applied_transaction` |
| `248:5` `validate` -> `Ok(())` | `validate_rejects_exactly_what_apply_rejects` |
| `252:5` `require_known` -> `Ok(())` | `an_output_to_an_unknown_identity_is_refused` |
| `359:24` `a != object.asset` -> `true` | `two_inputs_of_the_same_asset_may_be_transferred_together` |
| `409:17`, `410:17`, `411:17` `&& -> \|\|` in the mandate `find` | `a_mandate_authorises_only_its_principals_objects` |
| `543:5` `apply_revoke_mandate` -> `Ok(())` | `revoking_a_mandate_stops_the_delegate` |
| `546:8` `delete !` in `apply_revoke_mandate` | `revoking_a_mandate_stops_the_delegate` |
| `576:33` `== -> !=` in `apply_bind_identity` | `a_founding_bind_must_be_signed_by_its_own_device` |
| `576:45` `&& -> \|\|` in `apply_bind_identity` | `a_founding_bind_must_be_signed_by_its_own_device` |
| `578:16` `delete !` in `apply_bind_identity` | `a_founding_bind_must_be_signed_by_its_own_device` |
| `606:63` `&& -> \|\|` in `apply_bind_identity` (recovery branch) | `an_identity_update_needs_a_device_of_that_identity` |
| `610:49` `&& -> \|\|` in `apply_bind_identity` (ordinary branch) | `an_identity_update_needs_a_device_of_that_identity` |
| `624:43` `+ -> *` in `apply_bind_identity` | `an_accepted_identity_update_advances_the_epoch` |
| `655:31` guard `existing != object.owner` -> `true` | `a_lock_may_cover_two_objects_of_one_owner` |
| `655:31` guard -> `false` | `a_lock_may_not_cover_objects_of_different_owners` |
| `655:40` `!= -> ==` in `apply_lock` | `a_lock_may_cover_two_objects_of_one_owner` |
| `697:5` `apply_unlock` -> `Ok(())` | `unlock_by_the_holder_frees_the_object` |
| `700:8` `delete !` in `apply_unlock` | `unlock_by_the_holder_frees_the_object` |
| `710:28` `== -> !=` in `apply_unlock` | `unlock_by_the_holder_frees_the_object` |
| `720:5` `delta` -> `0`, `1`, `-1` (three mutants) | `delta_and_total_supply_all_report_the_movement` |
| `722:7` `- -> +`, `- -> /` in `delta` | `delta_and_total_supply_all_report_the_movement` |
| `727:5` `total_supply_all` -> `Default` | `delta_and_total_supply_all_report_the_movement` |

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
