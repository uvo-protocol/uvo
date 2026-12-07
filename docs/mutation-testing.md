# Mutation testing of the UVO engine

Mutation testing answers one question the ordinary test suite cannot: **is the
test suite actually testing anything?** cargo-mutants edits the engine's source
(flips a `&&` to `||`, deletes a `!`, replaces a function body with `Ok(())`,
and so on), rebuilds, and re-runs the whole test suite. If the suite still
passes, the mutant **survived** -- the edited behaviour is not pinned by any
test, and the invariant that mutant belongs to is effectively unverified.

For UVO this matters directly: `crates/uvo-execution/tests/invariants.rs` holds
40 tests (INV-01..INV-20, each with a positive and a negative half) that claim to
pin the engine. A surviving mutant in `crates/uvo-execution/src/lib.rs` is an
invariant whose test does not actually test it.

## How to run it

One-time tool install (cargo-mutants is the only extra tool):

    cargo install cargo-mutants        # measured with v27.1.0

Then, from the repository root:

    # Raw run. --timeout is a per-mutant wall-clock bound, in seconds.
    cargo mutants -p uvo-execution --timeout 120

    # The gate wrapper: same run, then FAILS if any mutant survived.
    node scripts/check-mutants.mjs

The wrapper adds `-p uvo-execution` and `--timeout 120` when you do not pass
them, forwards everything else to cargo-mutants, and exits `1` if any mutant
survived, `0` if all were caught, `2` if the run produced no report. It is a
**blocking gate**: the `mutation` job in `.github/workflows/ci.yml` runs it on
every push, so a pull request that leaves a mutant alive fails CI.

Narrow a run while iterating (for example while writing the test that kills one
survivor), or re-check a group with a regex alternation:

    node scripts/check-mutants.mjs -F "delete ! in apply_revoke_mandate"
    node scripts/check-mutants.mjs -F "apply_unlock|in delta|require_known"

The report is written to `target/mutants.out/` (see Configuration). The two
files that matter are `missed.txt` (survivors) and `caught.txt`.

## Configuration

`.cargo/mutants.toml` scopes the run:

- `examine_globs = ["crates/uvo-execution/src/lib.rs"]` -- the engine is the only
  mutation target; the tests are the oracle that must catch each mutant.
- `test_package = ["uvo-execution"]` -- run the crate's own tests: the unit tests
  in `src/lib.rs` plus the tests in `tests/invariants.rs`.
- `output = "target"` -- write the report under `/target/`, which the repository
  already ignores (a bare `mutants.out/` in the repository root is not ignored).
- `minimum_test_timeout = 60.0` -- a floor on the auto-computed test timeout.

Note on cargo-mutants 27.1.0: the configuration file has **no `timeout` key** --
`cargo mutants --emit-schema config` rejects it as an unknown field. The
per-mutant wall-clock bound is the `--timeout` CLI flag, which the wrapper and
the documented commands pass explicitly.

## Latest measured result -- 2026-12-07 (green)

Command:

    cargo mutants -p uvo-execution --timeout 120 -j 4

Environment: cargo-mutants 27.1.0, rustc/cargo 1.99.0, Windows,
`stable-x86_64-pc-windows-msvc`. Runtime: 4m.

Summary line (verbatim):

    74 mutants tested in 4m: 71 caught, 3 unviable

| Outcome   | Count | Meaning                                                          |
| --------- | ----- | ---------------------------------------------------------------- |
| generated | 74    | mutants the tool created from `src/lib.rs`                       |
| caught    | 71    | the suite failed on the mutant -- the mutated behaviour is pinned |
| missed    | 0     | **no survivors** -- every viable mutant is pinned by a test       |
| unviable  | 3     | the mutated code did not compile (not a test-quality signal)      |
| timeout   | 0     | no mutant exceeded the 120 s bound                                |

Mutation score (caught / viable mutants) = **71 / 71 = 100 %**. Counting the
three unviable mutants as generated code, 71 / 74 = 95.9 % of all mutants were
caught.

The three unviable mutants (the mutated expression has no `Default`, so it does
not compile) are unchanged:

    src/lib.rs:147  replace <impl From<UvoError> for Rejection>::from -> Self with Default::default()
    src/lib.rs:166  replace signer_identities -> BTreeSet<EntityId> with BTreeSet::from_iter([Default::default()])
    src/lib.rs:171  replace apply -> Result<State, Rejection> with Ok(Default::default())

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

## Honesty notes

- The run covers **only `crates/uvo-execution/src/lib.rs`**, deliberately: it is
  the engine, the object of the invariant tests. The other ten crates are not
  covered by this run and their mutation scores are unknown. The size of what is
  left is **measured**, not guessed: `cargo mutants --workspace --list` with the
  scope widened to `crates/**/src/**/*.rs` and `apps/**/src/**/*.rs` counts **648
  mutants across 14 files**, of which this gate covers 74 -- `uvo-format` alone
  carries 179. (`--workspace` on its own does NOT widen the run: the
  `examine_globs` in `.cargo/mutants.toml` wins.) Widening `examine_globs` is the
  next honest step, and it is a programme rather than a config edit, because the
  gate must not be left red: survivors in a newly covered crate have to be killed
  first, or the gate has to be scoped per crate.
- The gate is green on this tree, so it is wired as a blocking CI job. On a tree
  where a mutant survives it exits `1` and fails the build -- that is its
  purpose, not an accident.
- The three unviable mutants are excluded from the mutation score; they are the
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
