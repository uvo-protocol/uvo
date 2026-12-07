# Mutation testing of the UVO engine

Mutation testing answers one question the ordinary test suite cannot: **is the
test suite actually testing anything?** cargo-mutants edits the engine's source
(flips a `&&` to `||`, deletes a `!`, replaces a function body with `Ok(())`,
and so on), rebuilds, and re-runs the whole test suite. If the suite still
passes, the mutant **survived** -- the edited behaviour is not pinned by any
test, and the mutant's invariant is effectively unverified.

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
survived, `0` if all were caught, `2` if the run produced no report.

Narrow a run while iterating (for example while writing the test that kills one
survivor):

    node scripts/check-mutants.mjs -F "delete ! in apply_revoke_mandate"

The report is written to `target/mutants.out/` (see Configuration). The two
files that matter are `missed.txt` (survivors) and `caught.txt`.

## Configuration

`.cargo/mutants.toml` scopes the run:

- `examine_globs = ["crates/uvo-execution/src/lib.rs"]` -- the engine is the only
  mutation target; the tests are the oracle that must catch each mutant.
- `test_package = ["uvo-execution"]` -- run the crate's own tests: the unit tests
  in `src/lib.rs` plus the 40 tests in `tests/invariants.rs`.
- `output = "target"` -- write the report under `/target/`, which the repository
  already ignores (a bare `mutants.out/` in the repository root is not ignored).
- `minimum_test_timeout = 60.0` -- a floor on the auto-computed test timeout.

Note on cargo-mutants 27.1.0: the configuration file has **no `timeout` key** --
`cargo mutants --emit-schema config` rejects it as an unknown field. The
per-mutant wall-clock bound is the `--timeout` CLI flag, which the wrapper and
the documented commands pass explicitly.

## Latest measured result -- 2026-12-07

Command:

    cargo mutants -p uvo-execution --timeout 120 -j 4

Environment: cargo-mutants 27.1.0, rustc/cargo 1.99.0, Windows, `stable-x86_64-pc-windows-msvc`.
Runtime: 4m.

Summary line (verbatim):

    74 mutants tested in 4m: 30 missed, 41 caught, 3 unviable

| Outcome   | Count | Meaning                                                             |
| --------- | ----- | ------------------------------------------------------------------- |
| generated | 74    | mutants the tool created from `src/lib.rs`                          |
| caught    | 41    | the suite failed on the mutant -- the mutated behaviour is pinned    |
| missed    | 30    | **survivors** -- the suite still passed; the behaviour is NOT pinned |
| unviable  | 3     | the mutated code did not compile (not a test-quality signal)         |
| timeout   | 0     | no mutant exceeded the 120 s bound                                  |

Mutation score (caught / viable mutants) = **41 / 71 = 57.7 %**. Counting the
three unviable mutants as generated code, 41 / 74 = 55.4 % of all mutants were
caught.

The three unviable mutants (the mutated expression has no `Default`, so it does
not compile):

    src/lib.rs:147  replace <impl From<UvoError> for Rejection>::from -> Self with Default::default()
    src/lib.rs:166  replace signer_identities -> BTreeSet<EntityId> with BTreeSet::from_iter([Default::default()])
    src/lib.rs:171  replace apply -> Result<State, Rejection> with Ok(Default::default())

## The 30 surviving mutants

Each line is `file:line - mutation - why it matters`, grouped by the kind of
gap. "Should be caught by" names the test that does not yet exist.

### Whole function bodies replaced with `Ok(())` / a constant (7)

The function's entire effect is removed and the suite still passes, which means
the function is never asserted on.

    src/lib.rs:248 - replace validate -> Result<(), Rejection> with Ok(())   - `validate` is never called by any test (the tests call `apply`).
    src/lib.rs:543 - replace apply_revoke_mandate -> ... with Ok(())         - RevokeMandate is never exercised (see below).
    src/lib.rs:697 - replace apply_unlock -> Result<(), Rejection> with Ok(()) - Unlock is never exercised (see below).
    src/lib.rs:720 - replace delta -> i128 with 0                            - the `delta` helper is never called.
    src/lib.rs:720 - replace delta -> i128 with -1
    src/lib.rs:720 - replace delta -> i128 with 1
    src/lib.rs:727 - replace total_supply_all -> Quantity with Default::default() - the `total_supply_all` helper is never called.

Should be caught by: a test that calls `validate` and asserts it rejects exactly
what `apply` rejects; a test that calls `delta`/`total_supply_all` and checks the
returned numbers.

### Untested operations -- revoke, unlock, founding bind (the biggest cluster)

`BindIdentity` creation, `RevokeMandate` and `Unlock` are either not submitted at
all, or submitted only in the paths the existing tests already cover:

    src/lib.rs:546 - delete ! in apply_revoke_mandate            - revoking a mandate is never tested: the `revoked_mandates` set is never populated by a test, so no test can observe the guard.
    src/lib.rs:700 - delete ! in apply_unlock                    - unlocking is never tested.
    src/lib.rs:710 - replace == with != in apply_unlock          - the "only unset the lock I hold" comparison.
    src/lib.rs:578 - delete ! in apply_bind_identity             - the founding-bind check (creation branch) is inverted; no test creates an identity.
    src/lib.rs:576 - replace == with != in apply_bind_identity   - the creation-branch self-authorship predicate.
    src/lib.rs:576 - replace && with || in apply_bind_identity   - same predicate.
    src/lib.rs:606 - replace && with || in apply_bind_identity   - the ordinary-update authorisation predicate.
    src/lib.rs:610 - replace && with || in apply_bind_identity   - the same predicate, second conjunct.

Evidence (no test submits these operations, or only the covered path):
`grep -n "RevokeMandate" crates/uvo-execution/tests/invariants.rs` returns
nothing; the tests use `BindIdentity` only on identities pre-registered in
`Ctx::new` (never the creation branch), and never assert on the mandate's
revoked state.

Should be caught by: a test that revokes a mandate and then shows a delegate
transfer is refused (`MandateRevoked`) while the principal can still pay; a test
that locks an object, unlocks it as the holder, and transfers it; a test that
creates a brand-new identity via `BindIdentity` (the founding branch) and one
that tries to create it with a signature from a device that is not in the
declared device set.

### Authorization predicates weakened to be more permissive (6)

The engine accepts more than it should, and no test notices because the existing
negative tests happen to stay rejected even after the weakening:

    src/lib.rs:162:51 - replace && with || in identity_authorised     - "this signer is the right identity AND its device is trusted" becomes OR.
    src/lib.rs:409:17 - replace && with || in apply_transfer          - the mandate `find` predicate (principal).
    src/lib.rs:410:17 - replace && with || in apply_transfer          - the mandate `find` predicate (delegate in the signer set).
    src/lib.rs:411:17 - replace && with || in apply_transfer          - the mandate `find` predicate (not revoked / permission).
    src/lib.rs:655:40 - replace != with == in apply_lock              - the "all covered objects share one owner" check.
    src/lib.rs:655:31 - replace match guard existing != object.owner with true  - same check forced to always mismatch.
    src/lib.rs:655:31 - replace match guard existing != object.owner with false - same check forced to never mismatch.

Should be caught by: INV-03 with a signer whose identity matches but whose device
is untrusted; INV-09 with two mandates present where only one should authorise
the transfer; INV-13 with a lock covering two objects owned by different
identities (must be refused), and a lock covering two objects of the same owner
(must succeed -- which also kills `:359` below).

### Checks that only fire on multi-input / multi-object paths (2)

    src/lib.rs:359:24 - replace match guard a != object.asset with true in apply_transfer - the asset-class-consistency check between inputs. The tests transfer a single input, or a two-input case that expects an error anyway, so a mutant that always reports a mismatch is unnoticed.
    src/lib.rs:624:43 - replace + with * in apply_bind_identity        - `epoch: existing.epoch + 1` becomes `* 1`: the identity epoch never advances. No test asserts the epoch.

Should be caught by: a transfer with two inputs of the SAME asset class (must
succeed), and an assertion that a successful `BindIdentity` update advances the
identity's `epoch` by one.

### State counters (1)

    src/lib.rs:242:14 - replace += with *= in apply                   - `next.seq += 1` becomes `*= 1`: the sequence number never advances. No test asserts `state.seq`.

Should be caught by: asserting `next.seq == state.seq + 1` after an accepted
`apply`.

### Human-readable formatting (2)

    src/lib.rs:115 - replace <impl Display for RejectionCode>::fmt -> ... with Ok(Default::default())
    src/lib.rs:139 - replace <impl Display for Rejection>::fmt -> ... with Ok(Default::default())

No test asserts the rendered text of a rejection. This only matters if the
`Display` output is a contract (log parsing, CLI output, conformance vectors);
if it is, assert it; if it is not, this is the accepted cost of not testing
strings.

## Honesty notes

- The run covered **only `crates/uvo-execution/src/lib.rs`**, deliberately: it is
  the engine, the object of the INV tests. The other crates are not covered by
  this run.
- A surviving mutant is a finding, not a failure of this tooling. The gate
  (`node scripts/check-mutants.mjs`) therefore **fails on the current tree** with
  30 survivors, by design: the gate is meant to turn red until those behaviours
  are pinned by tests.
- The three unviable mutants are excluded from the mutation score; they are the
  tool's "replace body with Default" mutator applied to functions whose return
  type has no `Default`.

## Verifying the gate itself

The wrapper's failure path was proven, not assumed (2026-12-07):

- **Positive control** -- pick one mutant the suite does catch and run it:
  `node scripts/check-mutants.mjs -F "replace trusted -> bool with false"`
  reports `generated 1 / caught 1 / missed 0`, prints `PASS`, and exits `0`.
- **Negative control** -- force that same mutant to survive by giving the test
  run a filter that matches no test:
  `node scripts/check-mutants.mjs -F "replace trusted -> bool with false" -- this_test_does_not_exist`
  reports `generated 1 / caught 0 / missed 1`, prints the surviving mutant, prints
  `FAIL`, and exits `1`.

So the wrapper is red exactly when a mutant survives, and green only when every
selected mutant is caught.

## Next step

Add the tests named in "Should be caught by" above, one cluster at a time
(starting with the automatic-revoke / unlock / founding-bind cluster, which
covers 8 of the 30 survivors), and re-run `node scripts/check-mutants.mjs` after
each. The gate is green only when `missed` reaches 0.
