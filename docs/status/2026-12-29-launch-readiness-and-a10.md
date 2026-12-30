# Launch readiness, and A10: the store's recorded line of saves (2026-12-29)

- Date: 2026-12-29. Repository: `E:\gh\uvo`. Round: the launch-readiness pass -
  A10 closed, the Genesis release act, and the mutation record re-measured over
  the grown scope (one full-scope run, `node scripts/check-mutants.mjs --jobs 12`,
  job `20261229-030723-80ae`).
- Claim tags: VERIFIED = measured on this machine or read in the named file;
  EXPECTED = reasoned from what was read. No number here is invented.

## 1. The finish line, and where it stands

`governance/LEVELS.md` records the chosen finish line (owner decision,
2026-12-11): Genesis-complete + Standard-Ready for the frozen vector set -
every level whose exit criteria a local, single-writer, deterministic engine
can reach. Levels 1 (Concept), 2 (Specification), 3 (Prototype), 4 (Research)
and 11 (Standard) are **Met**, each with the command that shows it in that
file. Levels 5 to 10 - a deployed network, a third-party audit and hardware
keys, a monetary policy, legal readiness, an operated service - are
deliberately outside the line, and each is a named limitation in
`docs/limitations.md`, not an unfinished promise.

## 2. A10 closed: cross-store conflicting-branch detection (VERIFIED)

The codeable gap inventory (`docs/status/2026-12-15-codeable-gap-inventory.md`,
row A10) named the last codeable gap: `uvo-storage` could not detect a copied
or forked store, so a divergent second copy opened clean. Closed 2026-12-29
(commit `4df7142`):

- every `Store::save_state` now appends one `parent tip` entry to
  `state.lineage` - the commitment that save replaced (none for a store that
  was empty) and the commitment it wrote - recording what actually stood on
  disk, so a save over a state another copy left behind shows up as a break in
  the line rather than being papered over. The save refuses to overwrite a
  state it cannot read, because the replaced tip has to be known before it is
  destroyed.
- `Store::open_checked` refuses a store whose line is not a single chain, or
  whose state does not continue the line's last recorded tip, with
  `StorageError::LineageBreak`. A store from before the line existed carries
  none and the check starts with its next save; a malformed entry is an error,
  never skipped.
- `crates/uvo-storage/tests/lineage.rs`, 7 tests, including the measured
  control: two copies that share a history and diverge without exchanging
  files are each internally consistent and each open clean. The fork becomes
  visible the moment one directory's state pair is moved onto the other, and
  the checked open names both tips. The residual limit - a directory whose
  files were ALL replaced is another line entirely - is stated in
  `docs/limitations.md` (and its site mirror), which replace the old "no
  cross-store conflicting-branch detection" sentence with exactly that
  boundary.

## 3. The release act

The version surfaces move together in one change - the set the
`release.surfaces` attestation in `codwen.standard.json` names, now updated to
the full list: `Cargo.toml` (workspace version and the internal dependency
pins; `Cargo.lock` regenerated), `package.json`, `site/package.json`,
`sdk/node/package.json`, `sdk/python/pyproject.toml`,
`sdk/python/src/codwen_uvo/__init__.py`, `sdk/wasm/Cargo.toml` (its own lock
regenerated), `benchmarks/Cargo.toml` (its own lock regenerated), `sbom.json`
and the `README.md` status line. `CHANGELOG.md` carries the
`[1.0.0] - 2026-12-29` release with its notes, and the tag `v1.0.0` marks the
final commit of the act, whose Definition of Done is green
(`node scripts/verify.mjs`).

## 4. What stays open (each outside a local code change)

- **ART-07** - the SDK macOS aarch64 artifacts: needs an Apple silicon
  machine; the tooling is arm64-ready and the procedure is on the row.
- **WP-11** - the private-cash programme: in progress by design in
  `E:\gh\uvocash` (a separate repository consuming this specification); its
  own open rows live in that repository's
  `docs/status/2026-12-15-coverage-matrix-and-ideas.md` and are owner-gated
  (store accounts, counsel, publishing credentials, an auditor, a fiat
  partner, a transport deployment).
- The owner-gated rows **OWN-1** and **OWN-4** (trademark clearance, the
  governance council), **OWN-5** and **OWN-6** (the cryptographic audit and
  the operated transparency log), **OWN-7** (the clock authority policy),
  **OWN-8** (a second independent author) and **OWN-9** (the monetary
  policy) - each with its package on file; none is a code change.

## 5. Evidence map

- A10: commit `4df7142`; `crates/uvo-storage/tests/lineage.rs`;
  `docs/status/2026-12-15-codeable-gap-inventory.md` row A10;
  `docs/limitations.md` and `site/src/content/docs/limitations.mdx`.
- The record re-measure: the 2026-12-29 numbers (2020/1706/314) came from job
  `20261229-053058-b62d` (179m), which `docs/mutation-latest.json` then cited;
  the run that supersedes those tokens is in the 2026-12-31 section below, and
  the numbers land in `docs/mutation-latest.json` with the documents that quote
  them.

## 6. Dated update -- 2026-12-31: the follower fix, a false-pass gate run, and the record re-measured

- **`89fa014` (`fix(net)`): a follower takes the block of the next view's
  leader instead of sitting the view out.** `crates/uvo-net/src/wire.rs` gains
  `leads_a_later_view` (the leader of a view is a function of round and view, so
  the claim is checked, not trusted) and `clock_of` (a view a message carries the
  node into gets its own whole deadline). Measured: silent-leader runs taking two
  deadlines fell from 3 of 30 to 0 of 30 locally and from 2 of 10 to 0 of 10 on
  two cores. The change touched a file in the mutation scope, so the recorded
  numbers were superseded and the record was re-measured.
- **A false PASS, measured, and the wrapper defect it exposed.** Job
  `20261230-205228-15ab` (this session) ran the gate while another full run held
  the same `target/mutants.out`: cargo-mutants aborted at 1008 of 2041 mutants
  (`Error: The file exists. (os error 80)`, twelve worker failures) and the
  wrapper of that day printed `PASS` and exited 0, because it counted the outcome
  files and read nothing else. The wrapper now refuses a run that did not finish:
  its verdict is a pure function (`verdictOf`) pinned by a nine-fixture
  `--self-test` (the measured truncated run among the fixtures), run as a step of
  the `mutation numbers` job, and `duration.txt` is written only for a complete
  run. One full gate at a time in a clone.
- **The record re-measured, alone on the clone.** 2041 mutants over the 35
  files: **1723 caught, 315 unviable, 0 missed, 3 timeouts, 112 minutes**
  (2026-12-30 23:48 to 2026-12-31 01:44 local). The three timeouts are the load
  class the 300 s per-mutant bound documents; no mutant survived anywhere. The
  numbers are transcribed into `docs/mutation-testing.md`, `docs/limitations.md`
  and its site mirror, `docs/README.md`, `CHANGELOG.md` and
  `.github/workflows/mutation.yml` in this act's record commit.
- **Doc-truth fixes published with this round** (found by the launch-readiness
  audit): `010e08c` aligns `spec/README.md` and `governance/LEVELS.md` to the
  build axis `spec/registry.json` records (UVO-0007/0008/0015 are `partial`) and
  records the CI split as two workflows; `6b78704` aligns the federated section
  of `docs/trust-model.md` to the same tokens.
