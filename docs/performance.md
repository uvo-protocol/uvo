# Gate, hook and CI budgets

The budget for each feedback loop in this repository, and the rule that applies when one is exceeded.
Budgets are **policy** (a target we defend); the measured value is supplied by `codwen perf`, which reads
the "Measured" table below and compares it with `codwen.standard.json` → `perf.baseline`.

## Budgets

| lane           | scope                                                    | budget | enforced by        |
| -------------- | -------------------------------------------------------- | ------ | ------------------ |
| pre-commit     | staged files only — format + fast lint + secrets scan    | 5 s    | developer patience |
| pre-push       | affected packages — typecheck + unit tests               | 45 s   | developer patience |
| CI (pull req.) | affected packages — full lint/typecheck/test/build, warm | 3 min  | PR check           |
| CI (main)      | everything; a cold, uncached run is allowed              | 10 min | release gate       |

A lane over budget is **not** made slower to become stricter: move the check up the scale
(pre-commit → pre-push → CI), which is parallel and cached.

## Measured

Fill this from `codwen perf` (one `| <lane> | <seconds> |` row per lane). It is what the regression
detector compares against; leave a lane out until it has a real measurement — an invented number is worse
than an empty cell.

| lane        | seconds | note |
| ----------- | ------- | ---- |
| spec-status | 0.33    | `node scripts/check-spec-status.mjs` (a repository gate, not one of the four budget lanes) — measured 2026-12-11 on the development machine (Windows 11, PowerShell 7), **warm cache**; a cold CI run will be slower. |

The four budget lanes (`pre-commit`, `pre-push`, CI pull-request, CI main) are **hook/CI** lanes and
are **not** recorded yet: a real hook/CI run is needed to time them, so per the rule above each stays
out until it has a measurement. `spec-status` is the one repository-local gate timed in this pass; the
differential conformance harness (`node conformance/harness/run.mjs --require-complete`) was started
but had not returned within the bounded wait, so no figure is recorded for it — an unmeasured cell
beats a guessed one.

```bash
codwen perf --root <repo>            # each lane's wall time against its baseline
codwen perf --root <repo> --update   # record the measured values into codwen.standard.json
codwen perf --root <repo> --strict   # fail CI when a lane grew past perf.tolerancePct
```

## Levers

- [ ] **Remote cache** — Turbo/Nx remote cache (`npx turbo login && npx turbo link`, or `TURBO_TOKEN` +
	`TURBO_TEAM`), or `actions/cache`. The dominant CI saving.
- [ ] **Affected-only** — CI runs only the packages the change touches (`--filter` / `--affected`).
- [ ] **Staged scope** — the pre-commit hook filters to staged files (`lint-staged`, `{staged_files}`).
- [ ] **Parallel** — independent hook commands and gates run concurrently (`lefthook parallel: true`).

## Budget rule

A lane whose budget is exceeded gets a comment on the pull request naming the lane and the overrun; it is
not silently accepted. Silence is not a policy — an unnamed budget is a number nobody defends.
