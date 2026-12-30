# Changelog

All notable changes to UVO are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

UVO is **1.0.0**: the Genesis release. `governance/LEVELS.md` states the finish
line - Genesis-complete plus Standard-Ready for the frozen vector set - and the
levels deliberately outside it (a network, an audit and hardware keys, an
economic policy, legal readiness, an operated service), each carried as a named
limitation in `docs/limitations.md` rather than as an unfinished promise. From
1.0.0 the version follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html): a breaking change to
the wire format, a specification document or an SDK surface is a major version,
and every such change is listed explicitly below under a `### Changed` /
`### Removed` heading, so an upgrade is a decision and not a surprise.

## [1.0.0] - 2026-12-29

The Genesis release: the local, deterministic engine only, as decided (D2 in
`governance/DECISIONS.md`).

### Added

- **The store's recorded line of saves (A10).** `uvo-storage::Store::save_state`
  appends one `parent tip` entry to `state.lineage` - the commitment it replaced
  and the commitment it wrote - and `Store::open_checked` refuses a store whose
  line is not a single chain, or whose state does not continue the line's last
  recorded tip, with `StorageError::LineageBreak`. A directory whose artefacts
  were half-replaced from another copy is refused instead of opened clean; two
  copies that diverge without exchanging files remain outside any local check,
  and the test suite states that as a measured control
  (`crates/uvo-storage/tests/lineage.rs`).
- **The private-cash programme, and the evidence base for it.** At the owner's
  request, seven research files under `research/2026-12-13-*.md` (Monero and the
  privacy frontier; post-quantum ledger cryptography; consensus and scaling; EU
  regulation for privacy assets; the client surface and the store policies; the
  pre-Bitcoin lineage and the features worth subsuming; fee-less designs, which
  included reading the two local `H:` archives and finding nothing reusable in
  them) plus `docs/status/2026-12-13-privacy-currency-programme-decision-input.md`,
  which states the six axes with the property each option protects and what it
  costs. The six decisions the owner took on 2026-12-13 are recorded as
  **GD-0018** (`docs/decisions/0018-private-cash-programme.md`): the programme is
  a **separate repository** (`E:\gh\uvocash`) consuming this specification, with a
  hybrid of Chaumian ecash and a shielded pool, a fee-less block lattice, a
  recoverable-privacy design with a voluntary disclosure path, an optional
  unlinkable credential, and all client surfaces in parallel. This repository
  still issues nothing. Tracker row `WP-11` carries the state.
- **The programme is named where honesty claims are made.** `docs/limitations.md`
  and its site mirror now state that a programme which would issue a coin exists
  in a separate repository that consumes this specification, so a reader of the
  limitations page can tell what this repository is and is not evidence for; both
  name **GD-0018** and give the reason `spec/registry.json` is unchanged by it
  (the decision adds no document to the standard).
- **Three more guards, so the documents that carry decisions cannot drift.**
  `scripts/check-decision-records.mjs` requires every `GD-` row of
  `governance/DECISIONS.md` to name a record file that exists, and refuses a record
  no row names; `scripts/check-owner-rows.mjs` requires every open owner decision to
  have a section outside the table saying what would close it and naming an artifact
  that exists; `scripts/check-site-numbers.mjs` checks the **rendered** site page
  against `docs/mutation-latest.json`, so the published mirror cannot drift from the
  measurement. Each carries a `--self-test` with fixtures; the first two run in the
  `guards` job, the land gate and the pre-push hook, the third in the site job after
  the build.
- **The hardware-key platform is decided** (**GD-0017**, record
  `docs/decisions/0017-hardware-key-platform.md`): one secure element per key,
  holding both halves of the hybrid signature, because the two halves cannot be
  joined through the pinned HIDE interface. Condition (2) of `docs/audit-scope.md`
  stays **not met**, the software seed stays exportable, and no vendor is chosen.
- **`docs/decisions/0001-decision-log.md`** — the founding row (`GD-0001`) now
  carries its record too, so every `GD-` row has one and the new guard has no
  exemption list to rot.
- **A traceability table in `docs/audit-scope.md`** — each of the three security
  conditions with its measured evidence as of 2026-12-13 and the check that keeps it
  honest, including the one condition no script can close.
- **A defect in the one-command verifier, found by running it**: its `site` step
  spawned `pnpm` without a shell, and on Windows `pnpm` is a `.cmd` shim that Node
  refuses to spawn that way, so the step reported `FAIL (exit null)` — a spawn
  failure presented as a build result, which had never once succeeded. A step may now
  declare `shell: true` (the site step does, with the reason in the code), and a
  failure line names the spawn error instead of `null`.
- **A signing seam, so a key held by a device can replace the software one.**
  `crates/uvo-hide` gains `DeviceSigner` — the public half, a signing operation and
  a device id — implemented by the software `Device`, and deliberately carrying
  **no key-material accessor** (`Device::seed` is not on it), so an implementation
  that cannot export its key is possible. Two negative tests pin it:
  `crates/uvo-hide/tests/signer_abstraction.rs` (a signer that is not a `Device`
  signs every entry point; the hybrid blob carries both halves and neither half
  alone verifies) and `crates/uvo-net/tests/signer_seam.rs` (the envelope path).
  The seam satisfies no security condition: no device-backed implementation exists,
  the seed is still exportable through `Device::seed`, and the reported limitations
  say so.
- **Two source-level guards**, wired as a new `document guards` CI job:
  `scripts/check-key-material-sites.mjs` (a new place that materialises signing key
  material must carry an explicit `key-material-ok: <reason>`, on its line or the
  line above) and `scripts/check-audit-scope-symbols.mjs` (every path and symbol
  named in `docs/audit-scope.md` must still exist). Both carry a `--self-test` with
  fixtures and a population floor, so a rule that had gone deaf fails instead of
  passing in silence.
- **`scripts/verify.mjs`** — the Definition of Done in one command: the workspace
  suite, the differential conformance harness and the document gates, one verdict
  per step, non-zero if any step failed (`--with-site`, `--with-mutation` and
  `--skip <step>` extend it). Node rather than a shell script, because the
  repository is developed on Windows and built on Linux.
- **`scripts/check-mutant-scope.mjs`** — a cheap guard that compares the scope
  `cargo mutants --list` enumerates today (seconds, no build) against the recorded
  run, so a change *inside* the mutation scope is detected without a full run. It
  exists because the signer seam added three mutants and every document kept
  quoting the old count while every existing gate stayed green.
- **`.husky/pre-push`** — the two cheap document guards run before a push, where
  `git config core.hooksPath .husky` enables them, with `UVO_SKIP_PUSH_CHECKS=1`
  as the documented skip.
- **`docs/status/2026-12-13-hybrid-split-designs.md`** — the three ways a hybrid
  signature can be split between a device and software, what each one holds and what
  it leaves unprotected, and the measured limit that shapes all three: through the
  pinned `hide-sign 0.10.0` the two halves sign a payload built by a private
  binding, and the half lengths are private, so a signature assembled from two
  separately-held halves is not expressible through that interface.
- **`docs/legal/cover-notes-2026-12-13.md`** — the cover note for each engagement
  already prepared: the trademark clearance request to counsel (OWN-1) and the
  request for proposal to an audit firm (OWN-5 (b)).
- **A third independent implementation**
  (`conformance/implementations/independent-python/run.py`, Python standard library
  only, importing no `uvo-*` crate). The differential harness now compares the Rust
  reference, three independent implementations (JavaScript, Go, Python) and three
  SDK harnesses (`sdk-node`, `sdk-python`, `sdk-go`) over the frozen vectors, so
  Level 11 (Standard Ready) is met for the frozen set.
- **`crates/uvo-sim`** — the deterministic economic simulator (UVO-0018): a seeded
  `Config`, an exact-rational metric set (no float anywhere) and the
  `uvo simulate` CLI command. `spec/registry.json` build axis: `implemented`.
- **`crates/uvo-accounting`** — the accounting profile (UVO-0018b):
  `post`/`balance_sheet`/`assert_balanced` over the engine, with the
  `Assets = Liabilities + Equity` golden check. `spec/registry.json` build axis:
  `implemented`.
- **Full delegation-chain evaluation** in `uvo-authority`
  (`verify_delegation_chain`): a sub-mandate is checked against its whole ancestry to
  the root principal, with no amplification at any hop and a bounded depth.
- **`crates/uvo-net`** — a loopback-only, in-process prototype of one multi-writer
  ordering round (GD-0012): a fixed leader, a quorum of `2f+1` of `3f+1` signing the
  same `State::commitment`, a view change on leader silence, and equivocation
  detected as a split view. It binds no socket outside its own tests, no consensus
  protocol is committed to, and nothing is deployed; `uvo net --simulate` prints the
  agreed commitment.
- **`crates/uvo-escrow`** — escrow with a conditional release, as a protocol over
  the instructions the engine already has (GD-0013): a derived escrow identity, a
  bounded `Delegate` mandate and a `PLEDGE` as the hold, with the arbiter releasing
  or refunding before the deadline and only the payee able to claim after it. No new
  `TxBody` variant, wire discriminant or state field, and no cross-domain escrow
  (that needs the per-domain finality proof of SR-11).
- The TLA+ model now checks **twelve** of the twenty invariants
  (INV-01/02/03/04/08/09/10/12/13/14/18/20) and is enforced by a blocking CI job
  (`scripts/check-formal.mjs`). The model's `Transfer` action had been dead — its
  bounds forced two outputs where the encoding allowed one, so INV-01 and INV-02
  were vacuous there — and was fixed.
- **Five governance records** for the open programme rows (`GD-0012`..`GD-0016` and
  `docs/decisions/0012..0016`), with the index at
  `docs/status/2026-12-11-uvo-final-build/WP-programmes.md`.
- **`docs/legal/`** — a MiCA classification brief for counsel, carrying the
  regulation's own article numbers (retrieved from the EU Publications Office
  Cellar), and the public-register evidence for the open naming decision.
- `scripts/land_gate.ps1` (the `agentq` land gate) and the Codwen-Standard
  conformance files (`codwen.platform.json` real facts, `attestations`,
  `CHANGELOG.md`, `.github/instructions/`, `.github/skills/`, `THIRD-PARTY-NOTICES.md`,
  `sbom.json`, `package.json`).
- **The TLA+ model now covers every instruction, and there is a second model for
  ordering.** `formal/tla/UvoTransition.tla` gained the ten instructions that were
  outside it (Burn, Consume, Redeem, Exchange, Lease, Pledge, Lend, Attest, Prove,
  RevokeMandate), so all sixteen `TxBody` variants are machine-checked over a bounded
  abstraction (twelve of the twenty invariants, ~1620 states); a new
  `formal/tla/UvoOrdering.tla` models one agreement round with an equivocation guard
  and states `Agreement` and `NoSplitView`. Removing any new guard makes TLC print
  the matching invariant. `scripts/check-formal.mjs` checks both models.
- **The engine walks the whole delegation chain, not only the direct parent.**
  `uvo-execution::apply` resolves a signer's mandate chain to the root principal and
  refuses a missing ancestor, a validity-window fault, an amplification, a broken
  linkage, a cycle or an over-depth chain at any hop, drawing down every ancestor's
  `mandate_spent` -- so a cumulative limit cannot be evaded behind a deeper grant.
  Backed by `uvo-authority::verify_delegation_chain_unsigned` and six new tests in
  `crates/uvo-execution/tests/invariants.rs`; `the_unsigned_walk_enforces_the_validity_window`
  pins the unsigned walk's `valid_from`/expiry boundary
  (`crates/uvo-authority/tests/mutation_coverage.rs`).
- **A mutation scope-drift guard, and the record re-measured.** `scripts/check-mutation-doc.mjs`
  now fails when a file in the mutation scope changed between the recorded commit and
  HEAD (the record's numbers then describe a tree the scope no longer matches), with
  self-test fixtures; the full gate was re-measured and re-recorded at
  **1150 mutants, 1002 caught, 148 unviable, 0 missed, in 16m**
  (`node scripts/check-mutants.mjs -j 8`).
- **`docs/status/2026-12-15-performance-and-verification.md`** -- the round's
  verification result and the benchmark ratchet, as a dated status document.
- **Quorum-intersection safety in the ordering model, and a gate that proves the
  prototype's equivocation guard is load-bearing.** `formal/tla/UvoOrdering.tla` gained
  a vote/quorum layer and the `QuorumAgreement` predicate (no two distinct commitments
  both reach a `2f + 1` of `3f + 1` quorum), beside the equivocation refusal; TLC checks
  four predicates over 648 distinct states, and removing any guard trips the matching
  invariant. `scripts/check-net-guard.mjs` (its own `--self-test`, eight fixtures)
  mutates the split-view guard in `crates/uvo-net/src/sim.rs`, requires
  `an_equivocating_leader_is_detected_as_a_split_view` to FAIL, and restores the file
  byte-exact; it is the `net-guard` step of `scripts/verify.mjs`. WP-7 (a named
  consensus protocol with its proof, plus transport, discovery, synchronisation and
  partition protection) stays open and owner-funded.
- **The network layer's protocol is named -- HotStuff -- with a conforming-peer
  foundation, a commit-rule model, and two new TLA+ models.** `docs/decisions/0019-hotstuff.md`
  (**GD-0019**) names **HotStuff** (chained BFT: a leader proposes, a quorum certificate is
  a `2f + 1` of `3f + 1` votes, and a block is committed by the **direct 3-chain** rule),
  with the fault threshold `f = floor((n - 1) / 3)`; the protocol's proof is the paper's
  (Yin et al., PODC 2019), and what is machine-checked here is a **bounded model** of the
  commit rule, not that proof. New: `crates/uvo-transport` (a conforming-peer foundation --
  peer authentication NR-1..NR-8, canonical framing NR-9..NR-12, synchronisation
  NR-13..NR-16, a **static** peer list, and the typed refusals **R-1..R-11**, one test per
  row); `crates/uvo-hotstuff` (a deterministic in-process model of the 3-chain commit rule);
  `formal/tla/UvoHotstuff.tla` (`CommittedAgreement`) and `formal/tla/UvoPartition.tla`
  (`NoTwoConflictingFinal`, NR-17..NR-19), both mutation-proven. Everything is loopback or
  in-process: **no network is deployed**, discovery is a static list, partition protection
  is a model, and `spec/registry.json` keeps UVO-0007/UVO-0008 at their existing tokens.
  WP-7 stays open (a real transport, richer discovery, wire synchronisation and the full
  HotStuff protocol remain).

### Changed

- **The mutation gate moved to `.github/workflows/mutation.yml`, deliberately
  without a `concurrency` block.** In `ci.yml` the twenty-nine-to-forty-four-minute
  job sat behind `cancel-in-progress`, and on 2026-12-13 three consecutive pushes
  cancelled three mutation runs, so the gate delivered no verdict at all. The
  cheap mutation checks (`mutation-surfaces`, `mutation-record`) stay in `ci.yml`.
- **`sign_tx`, `sign_mandate` and `Envelope::sign` take `&dyn DeviceSigner` instead
  of `&Device`** — a breaking signature change for a caller that names the concrete
  type; the software path is unchanged behind it. `crates/uvo-hide` re-exports
  `uvo_crypto`, so an implementor outside the crate can name the signature type it
  must return.
- **`uvo-storage` durability.** `save_state` now replaces the state atomically (a
  temp file in the same directory, `sync_all`, then `rename`) and the commitment is
  derived from the state bytes and re-verified by `open_checked`; `Store::open`
  takes an exclusive single-writer claim and releases it on drop, and `break_lock`
  reclaims a stale lock while refusing a live holder. Two limitations stated in
  `spec/consensus/finality.md` §2 are closed and the residual ones are re-stated
  there.
- The documentation site gained a `Programmes` page publishing the five programme
  rows and the condition that closes each one.
- Every external-standard claim in `spec/` now cites its source (RFC 8949 §4.2.1 and
  §4.2.2, FIPS 204, W3C VC 2.0, RDFC-1.0, ISO 20022, MiCA); the "one canonical
  encoding" claim is scoped to UVO's CBOR, and the Ed25519 + ML-DSA signature
  combiner is stated as UVO/HIDE's own construction, not a standardised scheme.
- `apps/uvo-node` runs its child processes asynchronously with a bounded timeout, so
  `/health` and `/v1/specs` answer during a long conformance run.
- `governance/LEVELS.md` records the chosen finish line (Genesis-complete +
  Standard-Ready for the frozen vector set); levels 1, 2, 3, 4 and 11 are met.
- **The mutation gate runs as four `--shard k/4` jobs, aggregated behind the same
  required check name.** The scope then held 2011 mutants and every `uvo-net` /
  `uvo-transport` mutant re-runs the wire suite with its per-view deadlines; the
  2026-12-17 single-job run was canceled at its bound with no verdict at all (the
  cancelled run of the recorded scope; the current numbers are in
  `docs/mutation-latest.json`). Round-robin distribution interleaves the heavy
  suites instead of letting consecutive slices cluster them, and the aggregating
  job keeps the exact name branch protection requires,
  `mutation testing (blocking)`.

### Fixed

- **A failed mutation run could pass on a cache-restored report.**
  `scripts/check-mutants.mjs` read `target/mutants.out` after `cargo-mutants`
  exited, and the report directory lives under `target/`, which the CI cache
  restores — so an exit that wrote no new report was scored against the previous
  run's files. Measured 2026-12-18: a shard job with an invalid `--shard 4/4`
  argument exited in 27 seconds and the wrapper printed `PASS`. The wrapper now
  removes the report directory before the run, so a run that produced no report
  fails with exit 2 instead.
- **The shard matrix was 1-based, and `cargo-mutants` numbers shards from 0**
  (`--shard k/n` requires `k < n`), so the argument was rejected and that job ran
  nothing. The matrix is `[0, 1, 2, 3]`.
- **`crates/uvo-net/tests/wire.rs`: the silent-leader test's view deadline was a
  schedule, not the liveness bound it is meant to be.** At 2 s, a saturated CI
  runner expired three views before a certificate formed and the test failed with
  "a round ran out of views" while passing in ~3 s idle; the deadline is now 10 s,
  matching the CLI's `net --tcp` test, and it still cannot change what is agreed
  (NR-19).
- **The keystore's platform split is now excluded in both directions.**
  `crates/uvo-hide/src/keystore.rs` carries `#[cfg(windows)]` and `#[cfg(unix)]`
  twins of the same functions, each compiled on one platform only; on the other,
  every mutant inside the twin survived — 17 of them on Linux, the Windows half
  having never been listed. With the four new exclusions the scope became 2011
  mutants and the record was re-measured over the same 35 files.
- **The lineage guard's unreadable path is pinned.** The CI mutation gate found
  the `NotFound` guard in `Store::read_lineage` surviving: nothing exercised a
  `state.lineage` that exists but cannot be read as a file.
  `crates/uvo-storage/tests/lineage.rs` now does, and the mutant is caught.
- **A follower takes the block of the next view's leader instead of sitting the
  view out.** Every node times its views on its own clock, so after a silent
  leader the next leader's block could reach a follower a moment before that
  follower's deadline moved it on; it dropped the block, entered the view and
  waited a whole deadline for one that had already come. `handle_as_follower`
  now accepts a block of this round from the member that leads a later view
  inside the view cap (`leads_a_later_view`, which checks the claim rather than
  trusting it), and the view a message carries the node into gets its own whole
  deadline (`clock_of`). Measured, silent-leader runs taking two deadlines fell
  from 3 of 30 to 0 of 30 locally and from 2 of 10 to 0 of 10 on two cores.
- **The mutation-gate wrapper no longer prints PASS on a run that did not
  finish.** Measured 2026-12-30: two gate runs shared `target/mutants.out`,
  cargo-mutants aborted at 1008 of 2041 mutants (`Error: The file exists. (os
  error 80)`) and the wrapper of that day scored the truncated report as PASS.
  Its verdict is now a pure function (`verdictOf`): a non-verdict exit status, a
  signal, or a report shorter than the run's own mutant list is a setup failure
  (exit 2); the case is pinned by a nine-fixture `--self-test` that runs as a CI
  step; and `duration.txt` is written only for a complete run. The record was
  re-measured alone on the clone: 2041 mutants over the 35 files, 1723 caught,
  0 missed, 315 unviable, 3 timeouts, 112 minutes.

### Notes

- `crates/uvo-sim`, `crates/uvo-accounting`, `crates/uvo-net` and
  `crates/uvo-escrow` joined the mutation scope
  (`.cargo/mutants.toml`): that round's full-scope gate reported 1142 mutants generated, 998 caught, 0 missed and 144 unviable. The scope has since grown with each round; the record at this release is **2041 mutants generated, 1723 caught, 0 missed, 315 unviable, 3 timeouts, measured 2026-12-30** (`docs/mutation-latest.json`).
- No third-party audit has been performed, no monetary policy is chosen, no
  trademark clearance is held, no cross-domain finality proof exists and no network
  is deployed. The conditions that would close each of those are recorded in
  `GD-0012`..`GD-0016`.

## [0.1.0] - 2026-12-10

The Genesis release: a local, deterministic value-object engine — no network, no
consensus, no custody.

### Added

- The normative specification under `spec/` (UVO-0000..UVO-00NN), indexed by
  `spec/registry.json`, with each entry carrying the two independent axes
  `status` (document maturity) and `build` (implementation state) — GD-0003.
- Eleven Rust crates (`crates/`) forming the protocol core: types, canonical
  format, the crypto boundary, the HIDE identity layer, value, ownership,
  authority, transaction, execution, state and storage.
- The deterministic execution engine and its instruction set, including
  `BURN`/`CONSUME` (GD-0004), `REDEEM` (GD-0005), `EXCHANGE` (GD-0006), `LEASE`
  (GD-0007), `PLEDGE` (GD-0008), `LEND` (GD-0009), `ATTEST` (GD-0010) and
  `PROVE` (GD-0011).
- A frozen conformance corpus with two independent implementations
  (`conformance/implementations/{independent-js,independent-go}`) and the
  differential harness `node conformance/harness/run.mjs --require-complete`,
  which fails on any disagreement.
- The `uvo-cli` Genesis scenario and the local experimental `uvo-node` HTTP
  service.
- SDKs for Node, Python, Go and WebAssembly (`sdk/`), each checked against the
  same frozen vectors.
- A TLA+ transition model and an invariant catalogue (`formal/`), `cargo-fuzz`
  targets (`fuzz/`) and a standalone benchmark crate (`benchmarks/`).
- The Astro documentation site (`site/`), published at
  <https://uvo.apps.codwen.com>.

### Changed

- `SWAP` is an alias of `EXCHANGE`, not a separate instruction — one
  discriminant, one applier (GD-0006).

### Deprecated

- Nothing is deprecated yet; there is no earlier release to keep compatible.

### Notes

- `INV-01`..`INV-20` each carry a positive and a negative test that fails when
  the invariant is broken; the per-invariant status is in
  `docs/invariants-status.md`.
- The properties that are deliberately **not** proven — consensus, P2P transport
  and custody among them — are listed in `docs/limitations.md`.
- This implementation issues nothing: no token, no validator set, no network.
  The standard may describe a native-asset profile, but the reference
  implementation ships no asset (see `governance/DECISIONS.md` GD-0002 and D9).

[1.0.0]: https://github.com/uvo-protocol/uvo/releases/tag/v1.0.0
[0.1.0]: https://github.com/uvo-protocol/uvo/releases/tag/v0.1.0
