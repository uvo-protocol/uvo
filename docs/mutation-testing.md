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
library crate and the CLI, including the network crates of 2026-12-15 and the
wave-B modules of 2026-12-16 -- 35 files, listed under Configuration -- because
the same question applies to the canonical codec, the authority rules, the
transaction model, the HIDE adapter and the conformance runner.

## How to run it

One-time tool install (cargo-mutants is the only extra tool):

    cargo install cargo-mutants        # measured with v27.1.0

Then, from the repository root:

    # Raw run. --timeout is a per-mutant wall-clock bound, in seconds; which
    # files are mutated comes from .cargo/mutants.toml.
    cargo mutants --workspace --timeout 300

    # The gate wrapper: same run, then FAILS if any mutant survived.
    node scripts/check-mutants.mjs

The wrapper adds `--workspace` and `--timeout 300` when you do not pass them,
forwards everything else to cargo-mutants, and exits `1` if any mutant survived,
`0` if all were caught, `2` if the run produced no report or did not finish
(cargo-mutants exited without a verdict, or the report holds an outcome for
fewer mutants than the run listed: measured 2026-12-30, two gate runs shared
`target/mutants.out`, the tool aborted at 1008 of 2041 mutants and the wrapper
of that day still printed PASS; `--self-test` now pins the case). One gate at
a time in a clone: the wrapper takes `target/mutants.gate.lock` before it
removes the old report, and a second gate exits `2` naming the first instead of
deleting its report directory under it. **The bound also covers
the unmutated baseline**, which is one `cargo test --workspace`: it was raised
from 120 s to 300 s in the wire round (GD-0023), when that suite began carrying
real loopback sockets and a process-per-member test and 115 s of measured test
time left 120 s a coin toss; 300 s keeps a hanging mutant bounded. `--workspace` is not
decoration: the scope spans several packages, and a single `-p` would mutate only
one of them while the gate still reported success. It is a **blocking gate**: the
`mutation` job runs it on every push, so a pull request that leaves a mutant alive
fails CI. That job lives in its own workflow, `.github/workflows/mutation.yml`,
**deliberately without a `concurrency` block**: measured 2026-12-13, three
consecutive pushes to `main` cancelled three mutation runs through `ci.yml`'s
`cancel-in-progress`, so the gate delivered no verdict at all. Since 2026-12-18
the workflow runs the gate as **four `--shard k/4` jobs with round-robin
distribution** - the heavy `uvo-net`/`uvo-transport` suites interleave instead of
forming one slow shard - plus one aggregating job that keeps the exact name
branch protection requires, `mutation testing (blocking)`; a matrix alone renames
every produced check and would leave `main` waiting for a context that no longer
exists. The reason for the split: the scope holds 2060 mutants (2041 at the 2026-12-30 record, 2020 at the
2026-12-29 record, 2011 at the 2026-12-27 one, 2028 before the keystore
platform-split exclusions) and the
2026-12-17 single-job run was canceled at its bound with no verdict at all. The
two cheap mutation checks (`mutation-surfaces`, `mutation-record`) stay in
`ci.yml`, where a cancellation costs seconds.

Narrow a run while iterating (for example while writing the test that kills one
survivor), or re-check a group with a regex alternation:

    node scripts/check-mutants.mjs -F "delete ! in apply_revoke_mandate"
    node scripts/check-mutants.mjs -F "apply_unlock|in delta|require_known"

When the CLI is what changed, the CLI slice is the pre-push check: 154 mutants,
measured at 13m on the development machine, and it is the same scope CI
gates.

    node scripts/check-mutants.mjs -F apps/uvo-cli

  **A trap when a flaky network test is measured by repetition** (measured
  2026-12-31 on the Windows development machine, while looking for the cause of
  a `uvo-net` join failure). Every world of the join suite opens real loopback
  connections, and a closed connection keeps its port in TimeWait for a while.
  Running the join test binary in many parallel lanes, back to back, used up the
  machine's 13977 dynamic ports: 12318 connections were in TimeWait after 49 s.
  From then on `connect` returns WSAEADDRINUSE (10048), which the suite reports
  as `Link(Io { op: "connect" })` -- a failure of the measurement, not of the
  protocol. The first comparisons made that way (150 failures of 480 runs) were
  discarded for this reason. A repetition count is valid only when each batch
  starts after the TimeWait count has fallen back (the runs that were kept waited
  for fewer than 1500), and a failure that names `connect` is checked against the
  port count before it is counted. The same applies to several mutation gates or
  shards run side by side on one machine.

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

- `examine_globs` -- the 35 mutation targets: the seventeen library crates that
  carry logic -- the first eleven (`uvo-execution`, `uvo-types`, `uvo-crypto`,
  `uvo-ownership`, `uvo-value`, `uvo-state`, `uvo-storage`, `uvo-authority`,
  `uvo-transaction`, `uvo-format`, `uvo-hide`) plus the six that joined in the
  rounds described below -- and the CLI's five sources (`main.rs`, `genesis.rs`,
  `conformance.rs`, and wave B's `escrow.rs` and `audit.rs`). Only library and binary sources: the tests are the oracle
  that must catch each mutant, so mutating them would prove nothing.
  The two 2026-12-11 economic-engine crates (`uvo-sim`, `uvo-accounting`) joined
  the scope on 2026-12-11, once their internals had been pinned by exact
  frozen-value tests in `crates/uvo-sim/tests/simulation.rs` and
  `crates/uvo-accounting/tests/journal.rs`.
  The two programme crates of the same round -- `uvo-net` (the deterministic
  node simulator: the quorum arithmetic, the equivocation split-view check, the
  view-change trigger, the canonical envelope encoding) and `uvo-escrow` (the
  escrow protocol over existing instructions: the derived identity, the pledge
  legs, the deadline branch, the closed-escrow refusal) -- joined on the same
  day, pinned by frozen-value tests in `crates/uvo-net/tests/ordering.rs` and
  `crates/uvo-escrow/tests/escrow.rs`.
  The two network crates of the WP-7 round joined on 2026-12-15: `uvo-hotstuff`
  (the direct 3-chain commit rule) and `uvo-transport`'s seven library modules
  (peer authentication, the canonical frame scanner, synchronisation, the static
  directory), pinned by `crates/uvo-transport/tests/refusals.rs` (one test per
  UVO-0008 §3 row) and `crates/uvo-transport/tests/surface.rs` (every wire type's
  exact encoding, every accessor, every scanner bound measured AT the bound).
  Their `src/bin/net-refusals.rs` is deliberately NOT in the scope: it is the
  vector runner, the oracle the refusal tests assert against, and with it in all
  24 of the extra mutants survive by construction. `scripts/check-mutant-scope.mjs`
  now refuses a crate under `crates/` that is neither named here nor excused by a
  `# scope-gap:` line.
  The wave-B round (2026-12-16) added six focused files: the CLI's `escrow.rs`
  and `audit.rs`, `uvo-hide`'s `keystore.rs`, `uvo-state`'s `compaction.rs`,
  `uvo-net`'s `cross_domain.rs` and `uvo-storage`'s `audit_log.rs` -- each pinned
  by the tests its own round added (the wave's per-feature status notes under
  `docs/status/` name them).
  The wire round (2026-12-16, GD-0023) added the two files the network layer
  gained: `uvo-transport/src/stream.rs` (the socket, the length bound and the
  NR-5 challenge-response over a byte stream, pinned by
  `crates/uvo-transport/tests/stream.rs`) and `uvo-net/src/wire.rs` (the chained
  driver: block/vote/certificate handling, the quorum and its refusal, the view
  change and the commit bookkeeping, pinned by `tests/wire.rs`,
  `tests/wire_process.rs` and the CLI's `net --tcp` test). Its
  `src/bin/wire-node.rs` is deliberately NOT named, for the same reason as
  `net-refusals.rs`: it is the process harness the process test drives, not
  protocol logic.
- `test_package` is **deliberately NOT set**. It runs ONE package's tests for
  EVERY mutant, which is wrong the moment the scope spans more than one crate;
  with it unset, cargo-mutants runs the tests of the package each mutant belongs
  to, which is what the gate needs.
- `exclude_re` -- the mutants that are **provably equivalent**, each with the
  - `exclude_re` -- mutants that cannot be killed, in two categories, each entry
    carrying its reason.
    1. **Provably equivalent.** The five `replace | with ^ in
      Encoder::write_head` and the one in `Encoder::bool` (OR and XOR agree
      because the `major << 5` bits and the additional-information bits never
      overlap), and `HybridVerifier::algorithm -> u16 with 1` (the constant it
      returns IS 1). None of these is a coverage gap: no test could ever tell the
      difference, and the surrounding behaviour is pinned elsewhere.
    2. **Unreachable on the platform the gate runs on** -- weaker, and this is the
      honest place to say so. `probe_input` has one variant per platform (Linux
      reads `/proc/<pid>/stat`, Windows runs `Get-Process`, any other platform
      reports "unsupported") and `sync_dir` flushes a directory entry on Unix and
      is a no-op elsewhere. The gate runs on Windows here and on Linux in CI, so
      for each of those functions one platform does not compile the code at all
      and passes every mutant in it: on Windows the Linux and "unsupported"
      variants survive, on Linux the Windows one does. They are excluded in both
      directions so the gate is green on both, and what is excluded is platform
      plumbing only: every DECISION those variants feed -- the classification of a
      probe result ([`classify_probe`]), the two text formats
      ([`interpret_probe_text`]), the error taxonomy and the lock claim -- is
      compiled on every platform and pinned by tests in
      `crates/uvo-storage/src/lib.rs`.
    Nothing else is excluded: an exclusion without a reason is a hidden survivor.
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

## How this record is kept true

The numbers below are a **measurement, not a description**: they belong to one
run, and the machine-readable record of that run is `docs/mutation-latest.json`.
Three things keep the two from drifting apart, and each exists because the other
two cannot see one class of change:

1. **`node scripts/check-mutants.mjs`** runs the gate and measures the wall clock
  itself, writing it to `target/mutants.out/duration.txt` beside the outcome
  files, so the runtime in the record is read and not retyped.
2. **`node scripts/check-mutation-doc.mjs --from-target`** records that finished
  run: the counts from the outcome files, the runtime from the file above, the
  **commit sha** it measured (`git rev-parse HEAD`, or `--sha`), and a **digest
  of the mutant list** from `mutants.json`. The same command then checks that
  this document, `docs/limitations.md`, its site mirror and `docs/README.md`
  still quote those numbers, and that the sha is an ancestor of `HEAD`.
3. **`node scripts/check-mutant-scope.mjs`** is the cheap half: `cargo mutants
  --list` enumerates the scope in seconds, with no build, and the count (and the
  digest, when the record carries one) must match. This is what catches a change
  *inside* the scope — measured 2026-12-13, the signer seam added three functions
  to `crates/uvo-hide/src/lib.rs`, the count moved 1139 → 1142, and every
  document quoting 1139 became a description of a scope that no longer existed
  while every gate stayed green.

So the order after a change in the scope is: run the gate, record it with
`--from-target`, transcribe the digits into this document and the three prose
copies the recorder names, then let the guards agree. A numbers change that
skips the transcription fails `check-mutation-doc.mjs`; a scope change that skips
the run fails `check-mutant-scope.mjs`.

## Latest measured result -- 2026-12-31 (green)

Command -- the gate, exactly as the wrapper runs it:

  node scripts/check-mutants.mjs

Environment: cargo-mutants 27.1.0, the workspace's stable toolchain, a warm
`target` directory, `-j 12`. Runtime: **211m for the whole 35-file scope** on
2026-12-31, beside other sessions' builds on the same workstation, which stood at
90-100 % CPU when it was sampled during the run; the same scope took **112m** on
2026-12-30, **179m** on 2026-12-29, **154m** on 2026-12-27,
**85m** on 2026-12-24 and
**43m** at `-j 12` on 2026-12-18, so the spread is what else the machine was
doing, not the gate. The 26-file run of 2026-12-16 took **95 minutes** cold and
**27 minutes** warm, the same lesson: a run's wall clock here is dominated by
whether the first build is paid and by the machine's other load. Source: a local gate run
on 2026-12-31 at `b5b7322` -- the same numbers the machine-readable record
`docs/mutation-latest.json` holds, which `scripts/check-mutation-doc.mjs` checks
this section against.

Summary line (the tool's counts; the time is the wrapper's wall clock, from
`target/mutants.out/duration.txt`):

  2060 mutants tested in 211m: 1745 caught, 315 unviable

The wrapper's own summary (verbatim), and its exit status:

  check-mutants summary
    generated : 2060
    caught    : 1745
    missed    : 0
    unviable  : 315
    timeout   : 0

  check-mutants: PASS - every generated mutant was caught.
  GATE-EXIT=0

This run carries no `timeout` entry: each of the 2060 mutants returned a
verdict, so the wrapper's "every generated mutant was caught" line holds for all
1745 viable ones. The 2026-12-30 run at `89fa014` carried three, all in
`crates/uvo-net` -- a timeout is not a survivor, and it is not a verdict either.
Those three, with the tool's own timings:

- `src/join.rs:466:16` `replace += with -= in serve_join` -- 190 s build + 300 s test;
- `src/wire.rs:207:9` `replace WireReport::committed_logs -> Vec<&Vec<Hash32>> with vec![Box::leak(Box::new(vec![]))]` -- 260 s build + 307 s test;
- `src/wire.rs:320:5` `replace deadline_of -> Duration with Default::default()` -- 231 s build + 302 s test.

A mutant of this crate builds in about 7 s on the same machine when it is idle;
190-260 s is the machine's other load, the class the 300 s bound itself
documents. The 2026-12-27 run carried six of the same class, all in
`crates/uvo-storage` (the `read_log` and `spends_objects` mutants: 14-112 s of
build, then 300-433 s of suite), and on 2026-12-29 those returned a verdict
inside the bound; the 2026-12-29 run had no `timeout` entry at all.

Run again alone right after that gate, at the same tree and with `-j 3`, each of
the three was **caught** (job `20261230-234235-c1d6`, a separate report under
`.copilot-tmp/`, six minutes). That was a second measurement, kept apart on
purpose; the record and the numbers in this section are those of the one full
2026-12-31 run, which needed no such re-run.

| Outcome   | Count | Meaning                                                          |
| --------- | ----- | ---------------------------------------------------------------- |
| generated | 2060  | mutants the tool created from the 35 files in the scope           |
| caught    | 1745  | the suite failed on the mutant -- the mutated behaviour is pinned |
| missed    | 0     | **no survivors** -- no mutant passed the suite                    |
| unviable  | 315   | the mutated code did not compile (not a test-quality signal)      |
| timeout   | 0     | none hit the 300 s bound: every mutant returned a verdict         |

Mutation score (caught / mutants that returned a verdict) = **1745 / 1745 =
100.0 %**, with no timeout to set aside. Counting the 315 unviable mutants as
generated code, 1745 / 2060 = 84.7 % of all mutants were caught.

The **previous** record (1468 mutants, earlier on 2026-12-16) is the one that
carried two timeouts rather than verdicts, named rather than hidden behind a
round 100 %: `apps/uvo-cli/src/conformance.rs:78:5` (`replace run_path ->
Result<String, String> with Ok(String::new())`) and `:91:5` (`replace run_default
-> Result<String, String> with Ok(String::new())`), the CLI's two entry wrappers.
Both ran their test phase while all eight worker trees were still linking the CLI
test binary for the first time - the phase that made that run's baseline cost
55 s of build and 30 s of test, where the same baseline on a warm machine costs
28 s and 1 s - so the bound was starvation, not behaviour, and a warm re-run of
the slice caught both: they were pinned by the tests all along. **The current
record has no timeouts at all** (0 of 1762), and the CLI slice was re-measured
over the grown CLI on the same warm machine: `node scripts/check-mutants.mjs -F
apps/uvo-cli`, 13m, 154 mutants, 120 caught, 34 unviable, no timeout, exit 0.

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

The signer seam (2026-12-13) added **three more of this same family**, and none of
them can compile: `DeviceSigner::id` returning `DeviceId`, and the `Device`
implementation's `verifying()` returning `VerifyingIdentity` and `sign()` returning
`Signature`. Each was checked rather than assumed: `DeviceId` comes from
`id_newtype`, which derives `Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash`,
and `Signature` (`crates/uvo-crypto`) and `VerifyingIdentity` (`hide-sign 0.10.0`)
derive `Clone` and nothing else — none of the three has a `Default`. The seam
therefore **adds no mutant a test has to kill**, which is why the caught count is
the thing to watch when this paragraph changes.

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
| 6 | + `uvo-sim`, `uvo-accounting` (the economic engine) | 237 | 210 | 27 | 0 |
| 7 | + `uvo-net`, `uvo-escrow` (the programme crates) | 73 | 47 | 26 | 0 |
| 8 | + `uvo-hotstuff`, `uvo-transport` (the network crates, 2026-12-15) | 312 | 263 | 49 | 0 |
| 9 | + `uvo-transport/src/stream.rs`, `uvo-net/src/wire.rs`, `uvo-net/src/join.rs` (the wire and join round, 2026-12-17) | 266 | 211 | 55 | 0 |
| all | the 35 files, the gate itself | 2060 | 1745 | 315 | 0 |

Slices 1-5 are cumulative (slice 3 covers the nine files of slices 0-3), so the
"all" row is the gate over the union of every slice. It is re-measured whenever
the covered code changes. Earlier values were 1150/1002/148 over the 18 files of
slices 0-7: the 2026-12-10 run, re-measured after the LEASE (GD-0007), PLEDGE
(GD-0008) and LEND (GD-0009) waves added code
to `uvo-execution`, `uvo-transaction`, `uvo-state` and the CLI. It was re-measured
again on 2026-12-11, after the mandate-chain verifier added 11 mutants to
`uvo-authority` (781 → 792) and the two economic-engine crates (`uvo-sim`,
`uvo-accounting`) joined the scope (792 → 1029). A third round that day added the
two programme crates of `GD-0012` and `GD-0013` (`uvo-net`, `uvo-escrow`, slice
7): its preliminary run reported **19 survivors, all in `uvo-escrow`** -- the
identifier's rendering, the two accessors, the `status` guards, the boundary of
the expiry comparison, the pairwise-distinctness rule and the two `Plan`
accessors -- and seven tests in `crates/uvo-escrow/tests/escrow.rs` kill every
one of them. The 2026-12-24 run, after the keystore's platform-split exclusions
removed the 17 mutants no test on the recorded platform could kill, had 2011
mutants; the 2026-12-29 run at `f6b3348`, the first after
`crates/uvo-storage/src/lib.rs` changed, had 2020 (1706 caught, 314 unviable).
The 2026-12-30 run at `89fa014`, the first after
`crates/uvo-net/src/wire.rs` changed (a follower takes the block of the next
view's leader), had 2041 (1723 caught, 315 unviable, three timeouts under load).
The current row is the 2026-12-31 run at `b5b7322`, the first after `wire.rs`
changed again (a held block for a round already behind frees its slot; the
`round_is_already_held` predicate) and after `cargo fmt` and the clippy fixes
touched the scope: `cargo mutants --list` reports **2060
generated mutants over the 35 files**, and the full run over that scope caught
**1745 of the 1745** viable ones
in **211m** (the wrapper's wall clock), with no survivor and no timeout. The date,
the numbers and the size of the scope are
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

## History: this round's survivors (2026-12-11)

Two waves of new code went through the gate on the same day, and both found
survivors. They are recorded here for the same reason as the table above: a
survivor is a behaviour nothing pinned, and the fix is a test, never a lower bar.

**The programme crates.** The first preliminary run over `crates/uvo-net` and
`crates/uvo-escrow` (slice 7) reported **19 survivors, all in `uvo-escrow`**: the
identifier's rendering, the escrow's accessors, every error message, the three
conjuncts of `Escrow::status`, the deadline comparison in `Escrow::expire`, the
two pairwise-distinctness comparisons in `resolve`, and the two `Plan` accessors
that could return `Ok` without checking anything. Seven tests in
`crates/uvo-escrow/tests/escrow.rs` now kill all of them
(`an_escrow_id_renders_as_its_lower_case_hex`,
`the_escrow_reports_the_parameters_it_opened_with`,
`escrow_error_messages_are_stable`,
`expire_is_allowed_at_the_deadline_and_refused_before_it`,
`the_three_parties_must_be_pairwise_distinct`,
`the_status_is_read_from_the_state_and_never_assumed`,
`submit_returns_every_leg_and_verify_refuses_a_drifted_state`). `uvo-net`
reported none: its seeded simulator digest already pins the whole round.

**The durability work in `uvo-storage`.** The full run then reported **15
survivors** there, and they were of two kinds. The first kind was ordinary
unpinned behaviour -- the `Display` of `Holder` and of `StorageError`, the
`self_marker` cache, the `NotFound` arm of `stored_commitment`, and the
`AlreadyExists` guard of `LockClaim::acquire` (which, with the guard forced
true, would report a *second writer* for a lock path it simply could not
create). Ten tests in the crate's own `#[cfg(test)]` modules now pin each one;
they live in `crates/uvo-storage/src/lib.rs` rather than in `tests/` because
they exercise private items, which is also why the mutation run -- which runs
the tests of the package a mutant belongs to -- reaches them.

The second kind is the interesting one. `probe_process` had been written as
three platform variants (Linux, Windows, neither), and a mutant inside a
variant that the host does not compile is **unreachable**: it cannot be killed
by any test on that platform. The probe was therefore restructured so that only
the reading is platform-specific: `classify_probe` (what an error means) and
`interpret_probe_text` (both text formats) are compiled everywhere and pinned by
tests, and the three shells that remain are excluded with their reason -- see
the second category of `exclude_re` under Configuration. That is a stated
coverage gap, and it is why it is written down rather than left implicit.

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
  the 35 files listed in `.cargo/mutants.toml` -- and reports `missed 0` over all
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
