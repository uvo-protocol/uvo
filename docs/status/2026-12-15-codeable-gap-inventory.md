# Codeable gap inventory - E:\gh\uvo (2026-12-15)

Question: which gaps that `docs/limitations.md`, the WP/B status pages, the
governance records and the formal/conformance surfaces name, are CLOSEABLE BY
CODE IN THIS REPOSITORY? Ranked by value. Evidence: read-only (rg/read/git
log/diff); no cargo, no build, no mutation run was executed (one is in flight).

Classification: (A) codeable now in-repo; (B) environment-gated (toolchain,
hardware, host); (C) owner / counsel / auditor / operator gated.

**Closed since this snapshot (2026-12-16).** The snapshot above is kept as
written; this addendum says where each A row went. **A1** -> the
`unlock`/`revoke_mandate` scenarios exist and the harness re-run reports
`CONFORMANCE OK` over 15 vector files (commits `5914e67`, `7e996f3`). **A2** ->
`formal/tla/UvoTransition.tla` gained the remaining instructions' guards; the
24-probe sweep (`formal/invariants/sweep-2026-12-16.txt`) exercises the Burn,
Consume, Redeem, Exchange, Lease, Pledge, Lend, Attest and Prove arms. **A3** ->
`formal/tla/UvoFork.tla` states that a committed transaction is never reversed
(the gate checks five models now). **A4** -> the sweep's `inv14-transfer` probe
trips `Inv14AssetDistinct` alone. **A5** -> `uvo escrow` exists with byte-exact
frozen digests (`docs/status/2026-12-16-uvo-escrow-command.md`, GD-0022). **A6**
-> `check-mutation-doc.mjs` refuses scope-file drift (its own fixture proves it)
and the record was re-measured over the grown scope. **A9** -> `apply` walks the
whole delegation chain (`uvo-authority::verify_delegation_chain_unsigned`; the
limitations bullet says so). **A7** and **A8** were fixed in the text where they
lived. **A10** -> closed 2026-12-29: `save_state` records a line of saves in
`state.lineage` (the tip it replaced and the tip it wrote) and
`Store::open_checked` refuses a line that is not one chain, or a state that
does not continue its last recorded tip (`StorageError::LineageBreak`);
evidence `crates/uvo-storage/tests/lineage.rs` (7 tests, one the measured
control that two apart copies still open clean) and
`docs/status/2026-12-29-launch-readiness-and-a10.md`. The B and C rows stay as
they were, except the B row that said Kani is absent: Kani 0.68 now runs in
this machine's WSL distro, the codec harnesses were authored and executed
there, and the measured outcome - no bounded attempt reached a verdict - is
recorded with each harness, its bound and its transcript size in
`docs/status/2026-12-16-kani-codec-proofs.md`.

## A - codeable now, ranked by value

| # | Gap (one sentence) | Files | Kind | Done means |
|---|---|---|---|---|
| A1 | The choice scenario set covers 13 of the 16 instructions but NOT `Unlock` and `RevokeMandate` (the runner in `apps/uvo-cli/src/conformance.rs` has no `unlock`/`revoke_mandate` op at all), and the WP-2 escrow protocol (its release/refund uses `Unlock`) has no scenario file, so the built escrow half is exercised only by `cargo test -p uvo-escrow` and reproduced by no independent implementation. | `apps/uvo-cli/src/conformance.rs`; `conformance/implementations/independent-js/run.mjs`, `.../independent-python/run.py`, `.../independent-go/*`; new `conformance/scenarios/unlock.json`, `revoke-mandate.json`, `escrow.json`; `docs/limitations.md`; `conformance/README.md` | ripple (moves the frozen vector set under `conformance/`) | `node conformance/harness/run.mjs --require-complete` exits 0 with the new scenario files listed and the rust reference + independent-js/go/python agreeing on every one. |
| A2 | The TLA+ model covers only 6 of the 16 engine instructions (`Issue`, `Transfer`, `Delegate`, `BindIdentity`, `Lock`, `Unlock`), so `Burn`/`Consume`/`Redeem`/`Exchange`/`Lease`/`Pledge`/`Lend`/`Attest`/`Prove` and their INV halves (INV-01 destroy, INV-13 loan/lease/pledge, INV-03 attest/prove) are machine-checked nowhere - only by Rust tests. | `formal/tla/UvoTransition.tla`, `formal/tla/UvoTransition.cfg`; `scripts/check-formal.mjs` (`EXPECTED_INVARIANTS`); `formal/invariants/invariants.md`; `formal/tla/README.md`; `docs/status/2026-12-11-uvo-final-build/formal-coverage.md` | build | `node scripts/check-formal.mjs` exits 0 with the added actions, and removing each new action's guard makes TLC print the matching `InvNN... is violated`. |
| A3 | The formal model has NO reorganisation / ordering invariant: it is a single-writer `F(S,T)=S'` with no round, quorum, view change or rollback, so `uvo-net`'s quorum agreement and equivocation split-view are pinned only by Rust behaviour tests (`crates/uvo-net/tests/ordering.rs`), never by a machine-checkable property. | new `formal/tla/UvoOrdering.tla` + `.cfg`; `scripts/check-formal.mjs`; `formal/invariants/invariants.md`; `docs/status/2026-12-11-uvo-final-build/formal-coverage.md` | build | TLC reports no error on the ordering spec, and removing the equivocation guard makes TLC report the agreement / no-split-view invariant violated. |
| A4 | INV-14's model falsification is not isolated: removing its guard trips INV-01 first, so the model does not independently demonstrate INV-14's negative half. | `formal/tla/UvoTransition.tla` | fix | removing the `objects[i].asset = a` guard makes TLC print `Invariant Inv14AssetDistinct is violated`, not `Inv01Conservation`. |
| A5 | `crates/uvo-escrow` has no CLI command and no frozen demonstration digest, unlike `uvo net-prototype`, so the WP-2 protocol is not demonstrable from the CLI. | `apps/uvo-cli/src/main.rs`; `crates/uvo-escrow/src/lib.rs` (+ tests) | build | `cargo run -p uvo-cli -- escrow` prints a deterministic digest and a test pins it byte-exact. |
| A6 | The mutation record names a tree it cannot describe: `docs/mutation-latest.json` carries `sha` `4666f34`, but a mutation-scope file (`crates/uvo-hide/src/lib.rs`, an `examine_globs` entry) changed in `258c0ab` - a LATER commit and the one that re-recorded the numbers - and `check-mutation-doc.mjs` asserts ancestry only, never scope-file stability. | `scripts/check-mutation-doc.mjs`; `docs/mutation-latest.json` | fix | with the current record, `node scripts/check-mutation-doc.mjs` reports the scope-file drift (naming `crates/uvo-hide/src/lib.rs`) instead of passing silently; proven by a fixture in the script's self-test. |
| A7 | `docs/status/2026-12-11-uvo-final-build/formal-coverage.md` still says `docs/invariants-status.md` "says the model checks six" though that file now says twelve. | `docs/status/2026-12-11-uvo-final-build/formal-coverage.md` | fix | `rg "still says the model checks six" docs/status/...` returns nothing. |
| A8 | `docs/limitations.md` says the three SDK harnesses "reproduce every economic and encoding vector", but they are registered `kinds:["encoding","rejections"]` and run no scenario. | `docs/limitations.md` | fix | the sentence matches `conformance/harness/implementations.json` (SDKs = encoding + rejections only). |
| A9 | Engine mandate evaluation is single-hop: `uvo-authority::verify_delegation_chain` exists but `uvo-execution::apply` never walks the chain, so an amplified sub-mandate is only caught against its direct parent. | `crates/uvo-execution/src/lib.rs`; `crates/uvo-authority/src/lib.rs` (+ tests) | build | a transfer presenting a full valid delegation chain is accepted, and one whose chain amplifies at any hop is refused, pinned by a negative test. |
| A10 | `uvo-storage` cannot detect a copied or forked store (no cross-store conflicting-branch detection), so a divergent second copy opens clean. | `crates/uvo-storage/src/lib.rs` (+ tests); `docs/limitations.md` | build | `Store::open_checked` refuses a store whose recorded parent commitment is not the known tip; a test shows the refusal. |

## B - environment-gated (no code change closes these here)

- Kani harness for the byte parser (G-F2): **corrected by the addendum above** —
  Kani 0.68 runs in this machine's WSL distro, the codec harnesses were authored
  and executed there, and every bounded attempt exhausted its budget without a
  verdict (the measured outcome, with each harness, bound and transcript size, is
  `docs/status/2026-12-16-kani-codec-proofs.md`). What is still an environment
  act is a budget this machine does not have, or smaller bounds — not the install.
- `tla2tools.jar` + Java 11+ for TLC: present here via cache and installed in CI; not a code gap.
- Hardware-backed key (GD-0017, condition 2 of WP-8): the codeable seam (`DeviceSigner` in `crates/uvo-hide/src/lib.rs`) is delivered; a device-backed implementation needs a secure element / cloud HSM (external hardware).
- Production fuzz / property campaign at a production bar (G-T3/G-Z1): continuous infrastructure, not a one-round code change.
- macOS / iOS build hosts, GPU training jobs: belong to the separate programmes (`uvocash`, training), not to `E:\gh\uvo`.

## C - owner / counsel / auditor / operator gated

- OWN-1 (trademark clearance, counsel) and OWN-4 (governance council, owner) - the two gates on LEVELS 9; package: `docs/legal/counsel-brief-OWN-1.md`.
- OWN-5 - commission the third-party cryptographic audit (owner); scope + acceptance criteria: `docs/audit-scope.md`.
- OWN-6 - operate the key-transparency log with a co-signing witness (operator).
- OWN-7 - the clock authority policy (owner): which clock an adapter trusts, the acceptable skew, whether the bank/closed profile owes an audit over its clock, whether any profile imposes a bounded validity window, whether a public profile adopts a time oracle or a median-time rule; the seam and its own record are `docs/decisions/0020-time-source-and-clock-policy.md`.
- OWN-8 - a second, independent author of one normative artifact (owner); the request is stated in the audit (idea 11), and the contribution path is `CONTRIBUTING.md`.
- WP-10 - MiCA classification (counsel) + monetary policy (owner, row **OWN-9**); UVO-0011 `build` stays `not built` by decision (GD-0016).
- WP-7 / WP-2 - fund the network + consensus programme (owner); per-domain finality (WP-2) depends on it.
- WP-8 - the audit engagement itself (auditor).
- WP-9 - the DNS half is done; the clearance half is counsel (OWN-1).

## What would move LEVELS.md

No A item moves a level. Levels 1-4 and 11 are already Met; A1-A10 close honesty
and coverage gaps INSIDE them and strengthen the evidence of levels 5-7.
- Level 5 (Distributed) / 6 (Interoperability): need the network + consensus
  programme (WP-7), owner-funded; A3 is only the model half of the reorg-shaped
  property and proves nothing about a real network.
- Level 7 (Security): needs a PROVEN (machine-checked) core, a third-party audit
  and hardware keys. A2/A3 widen the modelled surface but remain a model, not a
  refinement proof of the Rust (GD-0014), so they do not move it.
- Level 8 (Economic): needs a monetary policy chosen with counsel (WP-10).
- Level 9 (Legal): needs trademark clearance (OWN-1) and a council (OWN-4).
- Level 10 (Production): needs an operated service.
So the level levers are B and C, not A.

## Focus answers

- (a) invariants-status: NO invariant is missing a half. All 20 rows list a
  positive AND a negative test, and all 40 `invNN_*` tests exist in
  `crates/uvo-execution/tests/invariants.rs`; every one of the 100 backticked
  test names in the file resolves to a `fn` (the only non-tests are the field
  names `expires_at`, `valid_from` and the type `Quantity`). The residual is
  A2 (newer instructions' halves unmodelled) and A4 (INV-14's model negative
  not isolated).
- (b) formal model: models 6 operations (`Issue`, `Transfer`, `Delegate`,
  `BindIdentity`, `Lock`, `Unlock`) and 12 of 20 invariants
  (INV-01/02/03/04/08/09/10/12/13/14/18/20) over ~1592 reachable states, depth 4.
  It does NOT model: reorganisation or any multi-writer/consensus/rollback
  behaviour (A3); cryptography, money precision, HIDE identity, lock or mandate
  EXPIRY, mandate scope beyond the limit, multiple signers, multi-owner
  transfers, and 8 invariants (INV-05/06/07/11/15/16/17/19) that are codec / type
  -system / clock / accounting properties. It is a MODEL, not a refinement proof.
- (c) conformance: 7 implementations registered - `rust-reference`,
  `independent-js`, `independent-go`, `independent-python` (all `kinds:["*"]`)
  plus `sdk-node`, `sdk-python`, `sdk-go` (`kinds:["encoding","rejections"]`) -
  over 13 vector files (3 in `conformance/vectors/` + 10 in
  `conformance/scenarios/`). Nothing is registered-but-incomplete: the SDK
  entries declare a partial kind list by design, and `--require-complete`
  requires >=2 implementations plus `encoding`, `rejections` and `scenario`
  kinds. The real coverage gap is A1 (Unlock / RevokeMandate / escrow absent).
- (d) mutation record: `generated` 1142 and `scopeFiles` 18 agree with the
  post-seam scope, and `scripts/check-mutant-scope.mjs` (wired into
  `scripts/verify.mjs`, `.husky/pre-push` and `.github/workflows/mutation.yml`)
  is the guard that decides count+digest in seconds via `cargo mutants --list`
  (NOT run here - cargo forbidden). What does NOT match: the record's `sha`
  names `4666f34`, while a scope file (`crates/uvo-hide/src/lib.rs`) changed in
  `258c0ab`, a later commit; so the sha and the numbers describe different trees
  (A6).
