# The mutation gate: four shards, and the two ways it was lying (2026-12-24)

This note records what the mutation-gate round built, the commands that verify
it, and the defects the round found -- two in the gate's own plumbing, one in a
test's timing, and one in the scope's platform split. The machine-readable
numbers live in `docs/mutation-latest.json`; the narrative is
`docs/mutation-testing.md`, which `scripts/check-mutation-doc.mjs` keeps in
agreement with the record.

## What changed

| Piece | Change | Why |
|---|---|---|
| `.github/workflows/mutation.yml` | The gate runs as four `--shard k/4` jobs (round-robin) plus one aggregating job that keeps the name `mutation testing (blocking)` | The scope holds 2011 mutants and the 2026-12-17 single-job run was canceled at its bound with no verdict. Round-robin interleaves the heavy `uvo-net`/`uvo-transport` suites; the aggregate job owns the required check, because a matrix alone renames every produced check and would leave `main` waiting for a context that no longer exists. |
| `scripts/check-mutants.mjs` | The report directory is removed before the run | The report lives under `target/`, which the CI cache restores; a run that wrote no report was scored on the previous run's files (see Defect 1). |
| `.cargo/mutants.toml` | Four exclusions for the keystore's Windows half | `keystore.rs` carries `#[cfg(windows)]` / `#[cfg(unix)]` twins; each compiles on one platform only, so on the other every mutant inside it survives (see Defect 3). |
| `crates/uvo-net/tests/wire.rs` | The silent-leader view deadline: 2 s -> 10 s | A deadline is a liveness bound (NR-19), not a schedule; 2 s made the test fail on a saturated runner (see Defect 2). |

## Defect 1: a failed run could pass on a cached report

`check-mutants.mjs` ran `cargo-mutants`, then read `target/mutants.out/*.txt`.
`target/` is cache-restored in CI, so the report of an EARLIER run is present
when a new one starts. A `cargo-mutants` invocation that exits before writing a
report therefore leaves the previous run's files in place, and the wrapper reads
them.

Measured 2026-12-18, on the first sharded run: shard `4/4` was rejected by
`cargo-mutants` in under a second ("invalid value '4/4' ... shard k must be less
than n"), the wrapper found the report restored from the 2026-12-15 run (0
missed), and the job printed `PASS - every generated mutant was caught` in 27
seconds.

Proved A/B on the wrapper itself, with an artificial report in place and the same
invalid argument:

- before the fix: `PASS - every generated mutant was caught`, exit 0;
- after the fix (`rmSync(outDir, { recursive: true, force: true })` before the
  spawn): `no mutants.out found at target/mutants.out`, exit 2.

## Defect 2: the shard matrix was 1-based

`cargo-mutants` numbers shards from 0 (`--shard k/n` requires `k < n`), so the
matrix `[1, 2, 3, 4]` made the fourth job fail instantly. The matrix is now
`[0, 1, 2, 3]`, and the scope step runs on shard 0 only.

## Defect 3: the keystore's platform split was excluded in one direction only

`crates/uvo-hide/src/keystore.rs` implements `protection_kind`, `seal`, `unseal`
and the store permission check once per platform, plus a `dpapi` module behind
`#[cfg(windows)]`. An exclusion list is shared between the Windows gate and the
Linux gate, so BOTH halves need their entry: the unix half was listed (correctly)
and the Windows half was not, because the list was written on Windows, where only
the unix half can survive and no local run can show the problem.

The condition to see it is a full CI run whose scope includes this file. Measured
2026-12-18, the first such run: 17 survivors on Linux, every one of them the
`dpapi` block (`wide_nul`, `protect`, `unprotect`, both `ok == 0` comparisons) or
a `#[cfg(windows)]` twin.

The four new entries were validated two ways: against the exact survivor names
from that CI log (all 17 covered, the two unix twins not swallowed), and against
`cargo mutants --list`, which applies `exclude_re` itself -- 2028 -> 2011, exactly
-17.

## The re-measured record

The re-record command, run after the exclusions landed:

    node scripts/check-mutants.mjs --jobs 12
    node scripts/check-mutation-doc.mjs --from-target --source "..."

Measured 2026-12-24: **2011 generated, 1699 caught, 0 missed, 312 unviable,
0 timeout, 85m** over the 35 files of the scope. The same scope took 43m at
`-j 12` on 2026-12-18, so the spread is the machine's other load, not the gate.
`node scripts/check-mutant-scope.mjs` passes against the new record (count and
digest), and `check-mutation-doc.mjs` reports the seven prose statements of the
totals in `docs/limitations.md`, its site mirror and `docs/README.md` agree.

## What this round deliberately did not do

- No mutant count was reduced by weakening a test: the 17 removed mutants were
  excluded because no test on the recorded platform can execute them, which is
  the same category and the same stated-as-a-gap reasoning as the liveness probe
  and directory flush entries already in the config.
- The pre-recording run and the recording run are separate executions with a
  clean `mutants.out` between them: the wrapper now deletes the directory, so a
  recording can never mix two runs.
- The sharded workflow has no `concurrency` block, on purpose, exactly as the
  single-job version it replaces: a newer push must not cancel a long gate whose
  verdict is the product.

## Traps paid (durable)

- **A validator that reads an artifact under `target/` in CI must invalidate it
  BEFORE the run.** The cache restores `target/`, so "the file is there" says
  nothing about the current run. This class is now closed at the wrapper; any
  future tool that reads a cache-restored artifact inherits the lesson.
- **`cargo-mutants --list` applies `exclude_re` itself.** It is therefore the
  cheapest way to prove an exclusion set removes exactly the intended mutants --
  and it is also why a local `--list` can never show a mutant whose function is
  `#[cfg]`-compiled out on the local platform: the entry never appears in the list
  to be matched.
- **A shard argument is 0-based; a shell loop that feeds it `1..N` runs nothing
  for the last job** and, on this wrapper before the fix, printed PASS doing it.
- **A generous deadline on a `run_plan` test is not a flake mask.** The deadline
  cannot change what is agreed (the agreed values are pinned by digest), so the
  only thing a tight deadline can do is convert machine load into a red build.
