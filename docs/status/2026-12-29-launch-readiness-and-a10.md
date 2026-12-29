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
- The record re-measure: job `20261229-030723-80ae`, log
  `E:\gh\uvo\.copilot-tmp\jobs\20261229-030723-80ae.log`; the numbers land in
  `docs/mutation-latest.json` with the documents that quote them.
