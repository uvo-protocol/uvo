# The Definition of Done in one command, with the mutation gate

- **Prepared:** 2026-12-13.
- **Command:** `node scripts/verify.mjs --with-mutation` - every step, nothing skipped.
- **Tree measured:** `591af56` (591af569c0cad8d79ae5d3a45950d202e0ce09ee) at the moment the run finished.
- **Result: exit 0** - 15 passed, 0 failed, 0 skipped.
- **Why this file exists:** the repository's own rule is that a level holds only
  if a command shows it, and `governance/LEVELS.md` points at the verifier for
  that. This records one complete run of it, with the long mutation gate included,
  so the claim "the whole set is green on this tree" is a measurement with a date
  rather than a habit. The run is also the one that shows why the verifier exists:
  its first end-to-end run found a defect in the verifier itself (the `site` step
  spawned `pnpm` without a shell, which on Windows is a `.cmd` shim Node refuses
  to spawn, so the step had reported a spawn failure as a build result).

## The steps, in the order they ran

| Step | Verdict |
|---|---|
| `cargo` | PASS |
| `conformance` | PASS |
| `ledger` | PASS |
| `spec-status` | PASS |
| `formal` | PASS |
| `mutation-doc` | PASS |
| `mutant-scope` | PASS |
| `edge-files` | PASS |
| `key-material` | PASS |
| `audit-scope` | PASS |
| `decision-records` | PASS |
| `owner-rows` | PASS |
| `verify-coverage` | PASS |
| `mutation` | PASS |
| `mutation-surfaces` | PASS |

## The mutation gate

- generated **1142**, caught **998**, missed **0**,
  unviable **144**, timeout **0**, measured runtime **76m**.
- The recorded run in `docs/mutation-latest.json` is the same measurement; the
  gate here exists to fail if a mutant survives, and it did not.

## The same gate in CI, on the same sources

- The blocking workflow `.github/workflows/mutation.yml` ran the same gate on
  commits `258c0ab` and `07451f3`: both completed with the mutation step
  **success** and the following `Mutant scope against the record` step
  **success** - so the record's declared scope matches what `cargo mutants`
  enumerates there, not only here.

## What this does not show

- It does not show that the security conditions in `docs/audit-scope.md` hold: no
  audit is commissioned, no key is held by an element, no transparency log is
  operated. Those are decisions recorded in `governance/DECISIONS.md`.
- It says nothing about a tree other than the one named above.