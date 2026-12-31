# A - UVO standard audit: is it built correctly, what should change, what is missing

- Date: 2026-12-31. Repo audited: `E:\gh\uvo` only. `E:\gh\uvocash` was deliberately NOT
  audited (another agent covers it).
- Tree audited: HEAD `89fa014` (= `origin/main` = `forgejo/main`), 2026-12-30 22:22 +0200
  (VERIFIED, `git log`).
- Method: READ-ONLY. No build, test, cargo, pnpm, node script, docker or `gh` call was made
  (a mutation gate was running on this machine). Evidence came from `read_file`, `rg`,
  `git log/show/tag`. Every claim is tagged VERIFIED (read or produced by those commands)
  or EXPECTED (reasoned from what was read). Live CI status was NOT fetched; the claim
  "CI is red only on the two mutation-record checks and the site-numbers step" was checked
  by reading the workflow and guard names, not a run list (see 5.5).
- This file is the audit's only write; the repository was not modified.

## 0. Status update (same day, later)

Two facts this audit recorded as unresolved were resolved within hours of it
being written, and two of its ranked gaps were closed. The audit stays as
written below; this section says what moved:

- The mutation record was re-measured and landed (commit a30d256): 2041 mutants
  over the 35 files, 1723 caught, 0 missed, 315 unviable, 3 timeouts, 112
  minutes; the gate wrapper now refuses a truncated run and carries a
  nine-fixture self-test in CI. Gap 1 closed.
- The tag v1.0.0 exists on origin and on the forgejo mirror, cut on commit
  6015fe9; the CI and mutation workflows are green on the release chain (both
  the tag push and the main push). Gap 2 closed.
- The three prose drifts this audit found (spec/README against the registry,
  LEVELS section 2, the CHANGELOG note) were fixed in commits 010e08c, 6b78704
  and 6015fe9. Gaps 3-5 closed.
- Still open from this audit: the crates/uvo-net/src/lib.rs crate header
  (gap 6; that file is inside the mutation scope, so it moves in a round that
  re-measures anyway), the documented no-panic policy (gap 8), and the
  owner-gated rows (gaps 7, 9 and 10).
## 1. What the project IS

UVO ("Universal Value Object") is an open, implementation-neutral standard for representing,
owning, authorizing, transferring, exchanging and settling value across independent economic
domains, deliberately independent of Codwen/DEZUX - "Codwen is the first ecosystem to adopt it,
not its owner" (`README.md` sections 1-2; VERIFIED). The repository is the reference
implementation of that standard: the normative specification under `spec/`, a Rust protocol
core of 17 crates, a frozen conformance corpus with a differential harness and three
independent implementations, three SDK harnesses, a formal model, and the Genesis scenario.
Its non-negotiable principles, stated in `README.md` section 4 and `AGENTS.md`, are: no
mandatory currency, chain or vendor; deterministic and independently verifiable state
transitions; no unauthorized creation, destruction or duplication of value; every authority,
human or machine, is a signed, scoped, revocable mandate (AI has no implicit economic
authority); and at least two independent implementations must agree on the same
valid/invalid vectors before 1.0 (VERIFIED).

The identity and cryptography layer is not reinvented: UVO consumes **HIDE** (`E:\gh\HIDE`,
pinned `=0.10.0`, hybrid Ed25519 + ML-DSA-65) and adds no primitive of its own
(`AGENTS.md`; `crates/uvo-hide/src/lib.rs:1-24`; `docs/limitations.md` "Cryptography";
VERIFIED). "Working", per `AGENTS.md`, means: every invariant INV-01..INV-20 has a positive
and a negative test that fails when the invariant is broken; every registered implementation
agrees on the frozen vectors; the canonical encoding is byte-exact; and
`cargo test --workspace` plus `node conformance/harness/run.mjs --require-complete` are green.
`README.md` labels the tree "Status: Genesis v1.0.0 - specification + reference
implementation" and states plainly that it is not a token, a chain, a network or a money
service, and is not audited. The Genesis boundary is a recorded decision (D2, GD-0002): the
engine is local, single-writer and deterministic; the repository issues nothing and deploys
nothing, while the STANDARD may describe a native-asset profile that a separate programme
(`E:\gh\uvocash`, GD-0018) would build outside this tree (VERIFIED).

## 2. Spec completeness

### 2.1 The registry, and what is not `implemented`

`spec/registry.json` carries TWO axes per document (GD-0003): `status` (document maturity:
draft | specified | implemented) and `build` (implementation state: implemented | partial |
not built | n/a). The gate `node scripts/check-spec-status.mjs` validates the enum values, the
file's existence, the file's own `**Status:**` header, the absence of banned unfinished-work
markers, and that no row is `draft` (VERIFIED by reading the script; it checks `status`
against the per-file header, not the README table - see 2.2). All 19 rows are at least
`specified` (VERIFIED). Rows whose `build` is NOT `implemented`:

| Doc | File | status | build |
|---|---|---|---|
| UVO-0000 | `foundations/00-vision.md` | specified | n/a (no code subject) |
| UVO-0007 | `consensus/finality.md` | specified | partial |
| UVO-0008 | `consensus/network.md` | specified | partial |
| UVO-0012 | `interoperability/settlement.md` | specified | partial |
| UVO-0015 | `interoperability/cross-domain-finality.md` | specified | partial |
| UVO-0011 | `economy/monetary-models.md` | specified | not built |

Everything else is `build: implemented` (VERIFIED against `spec/registry.json`).

### 2.2 A doc-vs-doc drift the repo does not admit: `spec/README.md` vs the registry

`spec/README.md` reproduces the registry as a human table, and three of its `Build` cells are
stale against `spec/registry.json`: UVO-0007 (`spec/README.md:18` says `not built`, registry
says `partial`), UVO-0008 (`:20`, same), UVO-0015 (`:22`, same). The prose under the table
(`:36-38`) is stale too: "the network layer (UVO-0008), cross-domain finality (UVO-0015) and
the simulation (UVO-0018) are fully specified and deliberately unbuilt" - but UVO-0018 is
`implemented` in the registry (and in the same README table at a nearby row), and 0008/0015
are `partial` (VERIFIED by direct comparison of the two files; the same drift appears in
`governance/LEVELS.md:99-102`, see 5.2). No guard covers this: the only consumers of
`spec/registry.json` or `spec/README` in `scripts/` are `scripts/verify.mjs` and
`scripts/check-spec-status.mjs` (VERIFIED via `rg -l`), and neither reads the README table.

### 2.3 Unresolved open questions inside normative texts

There are essentially none in marker form: a scan of `spec/` for open-question language
("open question", "remains open", "not decided", "owner decision") returns only
`spec/execution/determinism.md:65` ("Signature validity is not decided here"), which is a
scope statement, not an open question (VERIFIED). Instead, the open surface is carried in
dedicated honesty sections, which is the stronger form:

- `spec/interoperability/settlement.md` section 10 ("What is NOT implemented", lines 400-433)
  lists five plain gaps: cross-domain settlement; no external rails / ISO 20022 mapping in
  code; no cross-domain move instruction; no inter-domain finality proof (the section-8
  replay binding is local); no time source (VERIFIED).
- `spec/consensus/network.md` carries an explicit multi-date Build-state record (foundation
  2026-12-15, socket 2026-12-16, one-hop discovery 2026-12-17) and marks every section 8-12
  requirement as `not built` for a conforming peer (VERIFIED).
- `spec/consensus/finality.md` states finality per profile with a "Built today" column; only
  the local-registry profile is built (VERIFIED).
- `spec/economy/monetary-models.md` is normative "for what UVO does not decide"; the policy
  non-choice is a recorded decision (GD-0016), not an omission (VERIFIED).
- NOTE: the audit brief names `spec/stable-value.md` as an example. No such file exists
  anywhere under `spec/` (VERIFIED, `rg --files spec`); the nearest texts are
  `docs/legal/mica-classification-brief.md` and `docs/legal/mica-unit-description.md`, which
  are counsel inputs and make NO classification, and research notes under `research/`
  (non-normative). Treat a pointer to `spec/stable-value.md` as a stale reference.

## 3. Verification honesty

### 3.1 Invariants

`docs/invariants-status.md` is conservative and complete: all 20 invariants have a named
positive AND a named negative test, every row reads `tested`, and the file explicitly states
that "no invariant is marked *proven*" and defines what `tested` does not mean (VERIFIED).
The TLA+ model covers 12 of the 20 (INV-01/02/03/04/08/09/10/12/13/14/18/20) over a bounded
abstraction only (VERIFIED).

### 3.2 Formal model and its gate

`formal/tla/` holds five bounded TLC models - `UvoTransition` (all 16 instructions),
`UvoOrdering` (one agreement round + quorum intersection), `UvoHotstuff` (direct 3-chain
commit rule), `UvoPartition` (NR-17..NR-19), `UvoFork` (a committed block is never reversed)
(VERIFIED, `formal/tla/README.md`, `scripts/check-formal.mjs` MODELS list).
`scripts/check-formal.mjs` runs TLC over every model in a temp dir and ALSO fails if a
config's INVARIANTS list is not exactly the required set - so deleting an invariant cannot
silently weaken a model (VERIFIED). What is NOT modeled, stated by the model's own README:
cryptography, money precision, the HIDE identity log, lock/lease/loan expiry (there is no
clock), mandate expiry or scope, and multi-owner transfers; and no model proves the Rust
refines it (VERIFIED). A 24th guard-removal probe (the replay guard) "does not terminate and
is recorded as not established" (`docs/limitations.md`, "Verification"; VERIFIED).

### 3.3 Audit scope

`docs/audit-scope.md` is an engagement PACKAGE, not an engagement, and says so: scope table
per component with the property asked of each, an explicit out-of-scope list (the upstream
crypto crates, HIDE internals beyond the pinned interface, the loopback network code, and
anything requiring a deployment), the threat claims to falsify, the inputs handed over, and
what the report must contain (VERIFIED). It also carries the acceptance criteria for the two
other security conditions (hardware key protection; an operated transparency log with a
witness), and its traceability table admits that condition (3) "has no mechanical check
exists yet" (VERIFIED). No audit is commissioned and none is claimed (VERIFIED).

### 3.4 Kani codec proofs

`docs/status/2026-12-16-kani-codec-proofs.md` records an honest two-phase outcome: the first
night of attempts exhausted every budget with NO verdict (measured intractability, with the
root cause found - CBMC was unwinding the recursive `CborValue` drop glue); then on
2026-12-16/17 the bounds were shrunk and all five harnesses returned
`VERIFICATION:- SUCCESSFUL` (14 s to 4 m 28 s each), with two measured lessons (unwind must
cover the memcmp byte loop; move map witnesses off the recursive value type). What stays
unproven: `CborValue`'s recursive shape, the unrestricted `u128` field, and the
length<=6 no-panic harness (VERIFIED). This is an open item with an honest recorded status,
not a gap in reporting.

### 3.5 Mutation testing - the one CURRENTLY STALE record

The record `docs/mutation-latest.json` (measured 2026-12-29, sha `f6b3348`, 35 files,
2020 generated / 1706 caught / 314 unviable / 0 missed / 0 timeout, plus surfaces
benchmarks 82, sdk/wasm 57, fuzz 10, all 0 missed) agrees with `docs/mutation-testing.md`
and with `docs/limitations.md` (VERIFIED by reading all three). Seed (stale vs HEAD because commit 89fa014 changed crates/uvo-net/src/wire.rs after the record):
commit `89fa014` (HEAD) changed `crates/uvo-net/src/wire.rs` (+195/-5 lines, measured control)
AFTER the record's commit `f6b3348` (record last written at `82760a1`, 2026-12-29), and
`wire.rs` is inside the mutation scope (`.cargo/mutants.toml` examine_globs per
`docs/mutation-testing.md`) (VERIFIED, `git show --stat 89fa014`, `git log`). The repo's own
guards turn exactly this into red: `scripts/check-mutation-doc.mjs` fails when a file the
record's scope covers changed between the recorded commit and HEAD, and
`scripts/check-mutant-scope.mjs` compares `cargo mutants --list` (count + digest) against the
record (VERIFIED by reading both scripts' headers). A re-measure plus a wrapper fix are
reported by the lead as IN FLIGHT by another session; this audit did not run them and does
not re-derive the numbers. Separately, the CHANGELOG quotes numbers one measurement behind -
see 5.4.

## 4. Correctness risks a strict reviewer would flag

### 4.1 Panic-family usage, classified

A scan of `crates/**` and `apps/**` for `.unwrap()`, `.expect(`, `panic!`, `unreachable!`
and the unfinished-work macros, excluding `tests/` directories, then line-classified against
each file's `#[cfg(test)]` boundary (VERIFIED):

- NON-test `expect` calls exist and are deliberate, each with an explicit invariant message:
  `crates/uvo-execution/src/lib.rs` 10 sites (lines 416, 445, 829, 1327, 1376, 1434, 1435,
  1523, 1562, 1655; messages like "inputs is non-empty", "validated above; the state does
  not change during a transfer"; cfg(test) starts at 1663);
  `crates/uvo-format/src/lib.rs` 3 sites (219, 226, 233: `try_into().expect("n bytes")`
  after `read_n(n)` on a fixed-size array conversion; cfg(test) starts at 777);
  `crates/uvo-net/src/wire.rs` 5 sites (253, 264, 469, 509, 649: fixed-seed devices, one
  listener per node, one outcome per node; cfg(test) starts at 1486).
- Everything else the scan found sits INSIDE in-file test modules: `uvo-storage/src/lib.rs`
  (cfg(test) at 788/951/1173; all matches at 809+), `uvo-hide/src/lib.rs` (339+),
  `uvo-hotstuff/src/lib.rs` (509+), `apps/uvo-cli/src/genesis.rs` (514+),
  `apps/uvo-cli/src/conformance.rs` (1289+), `uvo-hide/src/keystore.rs` (439/455; the three
  earlier hits are rustdoc examples).
- No `panic!`/`unreachable!`/unfinished-work macro was found in non-test code (VERIFIED).
- Float scan: no `f64`/`f32` in any crate source; the only hits are hex fixture constants
  and a test that asserts the source text contains no float (VERIFIED).
- unsafe policy: `Cargo.toml:56-57` sets `[workspace.lints.rust] unsafe_code = "forbid"`,
  every crate manifest opts in (17 `[lints]` blocks, one inlined copy in `uvo-format`,
  VERIFIED); 13 crates additionally carry the attribute in-file; `uvo-hide` uses
  `#![deny(unsafe_code)]` (lib.rs:30) with exactly one documented exception module
  (`keystore::dpapi`, lib.rs:28-33) (VERIFIED).

Assessment: the strict-reviewer finding is POLICY, not defect - there is no document that
says "the engine and the decoder do not panic; internal violations are `expect`s with
messages". An auditor will want that sentence (or those converted to typed errors) stated in
`docs/limitations.md` or the review notes. Severity: low.

### 4.2 Doc-vs-code contradictions a reviewer will quote

1. `crates/uvo-net/src/lib.rs:35-37` says: "It is not a network. There is no TCP transport,
   no discovery, no synchronisation and no partition protection. The only Transport is an
   in-process LoopbackTransport; nothing here binds a socket." This is contradicted by code
   IN THE SAME CRATE: `wire.rs` runs chained HotStuff over real loopback TCP sockets
   (GD-0023), and `join.rs` implements one-hop signed discovery and a from-genesis log
   catch-up - both are `pub use`d by the same `lib.rs` (VERIFIED: `crates/uvo-net/src/lib.rs`
   header vs `crates/uvo-net/src/wire.rs` header; `docs/limitations.md`,
   `governance/LEVELS.md` sections 5-6 and `spec/consensus/network.md` all describe the
   sockets). The crate header is frozen at the GD-0012 era; it is the first text a reviewer
   reading the crate will cite.
2. `spec/README.md` vs `spec/registry.json` (2.2).
3. `governance/LEVELS.md:99-102` vs its own section 8 and vs the registry (5.2).
4. `CHANGELOG.md:286` quotes superseded mutation totals as "the current record" (5.4).

### 4.3 Strengths a reviewer will note

Exemplary per-crate non-claims: `uvo-hotstuff/src/lib.rs`, `uvo-transport/src/lib.rs` and
`uvo-net/src/wire.rs` open with "what it does" / "what it does NOT do" sections naming
exactly what is not covered (no liveness, opaque votes, no TLS, no deployment) (VERIFIED).
The engine's authority split (signature validity is the caller's, economic authority is the
engine's, pure and clock-free) is documented at both ends (`uvo-execution/src/lib.rs:1-20`,
`uvo-transaction/src/lib.rs` "Who supplies time"); the storage crate documents crash
atomicity, the single-writer claim and the lineage check with their residual limits
(`uvo-storage/src/lib.rs:1-39`) (VERIFIED).

## 5. Governance and release story

### 5.1 Levels

`governance/LEVELS.md` defines 11 levels with verifiable exit criteria and marks 1, 2, 3, 4
and 11 Met and 5-10 Not met. Each of the six out-of-line levels is a named limitation in
`docs/limitations.md` (VERIFIED by matching): 5 Distributed / 6 Interoperability -> "Consensus,
network, settlement" bullets (loopback only, one-hop discovery, from-genesis replay, no
membership change, no inclusion proof, no cross-domain move); 7 Security -> "Cryptography" and
"Verification" (no audit, no hardware key, no machine-checked proof, shallow fuzz/property
suites); 8 Economic -> monetary policy deliberately unchosen (GD-0016); 9 Legal -> name
provisional, "the licence is final" ALSO unmet (README section 6 states the specification
licence is "to be decided"; only the reference implementation is Apache-2.0); 10 Production
-> no operated service. The chosen finish line - "Genesis-complete + Standard-Ready for the
frozen vector set" - is explicit and matches the artefacts (VERIFIED).

### 5.2 LEVELS.md internal drift

`LEVELS.md:99-102` (section 2) states that "the network (UVO-0008), cross-domain finality
(UVO-0015), the simulation (UVO-0018), the monetary model (UVO-0011) and accounting
(UVO-0018b) are **not built**" - but the registry says 0008/0015 are `partial` and
0018/0018b are `implemented`, and LEVELS.md's OWN section 8 says "The economic simulation
now runs (UVO-0018 = implemented) and the accounting profile is built (UVO-0018b =
implemented)" (VERIFIED). The header sentence "seven CI jobs in ci.yml (conformance,
mutation, mutation-surfaces, mutation-record, site, codwen, formal)" (LEVELS.md:14) is also
stale: `mutation` now lives in its own workflow and ci.yml's seven jobs are conformance,
mutation-surfaces, mutation-record, site, codwen, guards and formal (VERIFIED,
`rg -n '^  [a-z-]+:' .github/workflows/ci.yml` -> lines 30, 116, 165, 202, 254, 289, 371).

### 5.3 Decisions

D1-D10 accepted (build home, Genesis scope, canonical encoding, authority model, object
classes, cross-domain safety, independence gate, naming, no value launch, ownership).
GD-0001..GD-0023 all accepted, each with a record file under `docs/decisions/` (23 records
0001-0023 VERIFIED by directory listing; the site mirrors them as 24 pages including the
index). OPEN owner rows, all listed with what would close each (VERIFIED):

- OWN-1 trademark - counsel brief ready (`docs/legal/counsel-brief-OWN-1.md`); the "Kia
  collision" premise is UNVERIFIED; classes 9/42 are crowded; name stays provisional.
- OWN-2 domains - the site address is live; what remains is the defensive-registration spend.
- OWN-4 governance composition - the initial technical council is not formed; gates level 9
  together with OWN-1.
- OWN-5 the cryptographic audit - scope and acceptance criteria ready; not commissioned; the
  hardware-key platform was answered (GD-0017) but built nowhere.
- OWN-6 the key-transparency log with a witnessing co-signer - no operator.
- OWN-7 the clock authority - the seam exists (GD-0020); five policy questions open.
- OWN-8 a second, independent author for one normative artifact - the three independent
  implementations are independent of the REFERENCE, not of the author.
- OWN-9 any monetary policy and the asset perimeter - deliberate non-choice (GD-0016); MiCA
  brief ready; no classification made.
(OWN-3 was answered -> GD-0002.)

### 5.4 The release act

`CHANGELOG.md` carries `[1.0.0] - 2026-12-29` with Added/Changed/Fixed/Notes sections; the
version surfaces read 1.0.0 (Cargo.toml workspace `9:version = "1.0.0"`, root
`package.json:3`, `site/package.json:3`; VERIFIED). Two defects sit inside the release
story:

- The CHANGELOG's Notes bullet (`CHANGELOG.md:286`) says "The scope has since grown to the
  35 files of the current record - 2011 mutants generated, 1699 caught, 0 missed, 312
  unviable, measured 2026-12-24 (`docs/mutation-latest.json`)". The current record says
  2020/1706/314 measured 2026-12-29 - so the release note cites the record and misstates it
  (VERIFIED). Lines 247 and 279 ("the scope holds/is 2011 mutants") are the same staleness in
  historic context. Nothing checks the CHANGELOG: `scripts/check-mutation-doc.mjs` checks the
  doc, `docs/limitations.md`, `docs/README.md` and the site limitations page - not the
  CHANGELOG (VERIFIED).
- The tag `v1.0.0` does NOT exist in this clone: `git tag --list` returns only `v0.1.0`
  (VERIFIED). `docs/status/2026-12-29-launch-readiness-and-a10.md` section 3 says "the tag
  v1.0.0 marks the final commit of the act", and `CHANGELOG.md` links
  `https://github.com/uvo-protocol/uvo/releases/tag/v1.0.0`. Whether the tag/release exists
  on origin could not be checked without a network call (NOT VERIFIED); its absence locally,
  after fetches that carry HEAD at `origin/main`, is EXPECTED to mean it was never created or
  pushed. Remotes: `origin` = github.com/uvo-protocol/uvo, plus a `forgejo` mirror (VERIFIED).

### 5.5 CI: what it enforces, and the current red set

Workflows (VERIFIED by reading): `ci.yml` with jobs `conformance` (workspace tests + the
differential harness `--require-complete` + Specification-Ready gate + generated-site-pages
currency), `mutation-surfaces`, `mutation-record` (:165, "mutation numbers: the document
matches the recorded run" = `check-mutation-doc` + the wrapper self-test), `site` (:202,
build + edge files + **The rendered page carries the recorded numbers** =
`scripts/check-site-numbers.mjs`), `codwen` (ledger + Codwen facets), `guards` (six document
guards with self-tests), `formal` (:371); `mutation.yml` = four `--shard k/4` jobs plus an
aggregating job holding the required context name `mutation testing (blocking)`, deliberately
without a `concurrency` block; `benchmarks.yml` (deterministic-only ratchet); `site-deploy.yml`
(Cloudflare Pages publish on `site/**`); `site-liveness.yml` (daily probe of the live host).
The lead's red set maps to: (a) ci.yml job `mutation-record` - its changed-in-scope-file check
fires on `wire.rs` (89fa014 after f6b3348); (b) the `Mutant scope against the record` step in
mutation.yml shard 0, which turns the required `mutation testing (blocking)` context red; and
(c) the `site` job's numbers step, whose contract (read from
`scripts/check-site-numbers.mjs`) is to find "2020 mutants generated", "1706 caught",
"314 unviable" and the date "2026-12-29" in the rendered limitations page. On the last one I
verified that the COMMITTED page source quotes 2020 and 2026-12-29
(`site/src/content/docs/limitations.mdx:243,245`), so the red, if present at HEAD, is in the
rendered build or a string split I could not reproduce without running the build (NOT
VERIFIED; mechanism matches what I read). Live CI status itself was not fetched.

## 6. Published surface

- `site/` is an Astro project; pages: index, specifications, conformance,
  conformance-results, invariants, invariants-status, limitations, programmes, threat-model,
  trust-model, plus 24 decision pages under `decisions/` (34 documentation pages; VERIFIED by
  listing). Two pages are GENERATED (invariants-status, conformance-results) and CI fails if
  they are not byte-identical to a fresh generation (VERIFIED, ci.yml conformance job).
- It is live at `https://uvo.apps.codwen.com` (GD-0015; Cloudflare Pages project `uvo`, proxied
  CNAME from the codwen.com zone; deploy workflow + daily liveness probe exist; VERIFIED from
  the docs, workflows and `docs/limitations.md` - not probed live here).
- `docs/README.md` is a curated index with honest VERIFIED/EXPECTED tagging and a
  reviewer/auditor path; quality is high (VERIFIED).
- `cross-repo-docs/LANDING-MANIFEST.md`: HIDE, axiom, standard and codai notes all landed and
  re-landed 2026-12-11, verified by content; codai additionally absorbed the read-only
  `packages/uvo-verifier/` slice. Deliberate exceptions: axiom's `AGENTS.md` stub is
  owner-gated (trust surface), HIDE/axiom have no land gate configured, and no value/ledger
  code was landed anywhere (VERIFIED).

## 7. Verdict per area

| Area | Verdict | One-line justification |
|---|---|---|
| Spec corpus (normative text) | SOUND | Complete, refusable, testable, with explicit not-implemented sections; only the human index drifts (2.2). |
| Deterministic core (execution/state/format/types/value/ownership/authority/transaction) | SOUND | Pure, integer-exact, clock-free, canonical-CBOR-strict; documented authority split; expectations are invariant-tagged. |
| Storage | SOUND | Atomic replace, commitment-verified open, single-writer claim, lineage check, each with stated residual limits. |
| Network/protocol crates (net/transport/hotstuff) | FRAGILE (by design) | Prototypes only, honest headers everywhere except `uvo-net/src/lib.rs:35-37`; nothing deployed (outside the Genesis line). |
| Verification apparatus (invariants/TLA/Kani/fuzz/mutation) | SOUND mechanics, FRAGILE currency | All guards, self-tests and ceilings exist and are honest; the mutation record is one commit behind HEAD and CI's record checks are red. |
| Governance docs | SOUND structure, FRAGILE consistency | Decision log, levels and owner rows are exemplary; LEVELS section 2 and the CHANGELOG carry stale statements. |
| Release act | FRAGILE | Versions/CHANGELOG present, but the v1.0.0 tag is absent locally and the release note quotes superseded numbers. |
| Published site | SOUND | Live, guarded by build/liveness/edge/numbers checks; numbers step pending the record fix. |
| Cross-repo landing | SOUND | Everything landed and verified by content; exceptions are named and owner-gated. |

## 8. Top 10 gaps, ranked by what blocks a credible public 1.0.0 announcement

1. **The mutation record is stale vs HEAD, and the record checks are red.** Re-run the full
   gate on HEAD (or after the in-flight wrapper fix), re-record with
   `check-mutation-doc.mjs --from-target`, transcribe the three prose copies. Size: one ~3 h
   run + minutes of edits. Kind: CODE + RUN (in flight).
2. **The v1.0.0 tag (and GitHub release) appears missing.** Confirm on origin; if absent,
   tag the release commit and publish with the CHANGELOG text. Size: minutes. Kind:
   OWNER-ONLY (publish act).
3. **`CHANGELOG.md:286` contradicts the record it cites** ("the current record ...
   2011/1699/312, measured 2026-12-24"). Fix the sentence (or date it as history), and add
   the CHANGELOG to the numbers guard so it cannot rot again. Size: minutes + a small guard
   edit (hours). Kind: TEXT + CODE.
4. **`spec/README.md` (rows 18/20/22 and the prose at 36-38) contradicts
   `spec/registry.json`.** Fix the table/prose and extend `check-spec-status.mjs` (or a new
   guard) to compare the README table against the registry's `build` column. Size: 1-2 h.
   Kind: TEXT + CODE.
5. **`governance/LEVELS.md` section 2 (line 99-102) contradicts the registry and its own
   section 8, and its header job list is stale (mutation moved out; guards added).** Fix both
   sentences. Size: minutes. Kind: TEXT.
6. **`crates/uvo-net/src/lib.rs:35-37` claims the crate has no TCP, no discovery and no
   synchronisation** while `wire.rs`/`join.rs` in the same crate implement exactly those and
   the docs say so. Update the crate header (keep the non-deployment caveats). Size: minutes.
   Kind: TEXT.
7. **OWN-1 is open while the announcement would amplify the name**: a public 1.0.0 under an
   uncleared provisional name, with the counsel brief already prepared. Also within level 9:
   the specification licence is "to be decided" in `README.md` section 6. Size: owner +
   counsel, weeks. Kind: OWNER-ONLY.
8. **No documented no-panic policy**: 18 non-test `expect` sites in the engine, the format
   decoder and the wire driver. State the policy in `docs/limitations.md` (or convert and
   document). Size: 1-3 h. Kind: TEXT (or small CODE).
9. **The security conditions are recorded but unfulfilled (OWN-5 audit, OWN-6 log/witness,
   hardware keys decided GD-0017 not built)** - nothing to fix in code, but the announcement
   must name them as explicit boundaries; the audit-scope package is ready to price. Size:
   months, external. Kind: OWNER-ONLY (procurement/operations).
10. **Residual verification gaps stay open and documented**: Kani wider shapes (recursive
    value type, unrestricted u128), the formal replay-guard probe not established, condition
    (3) no mechanical check, OWN-8 second author. Keep them in the announcement's "not
    claimed" list; close opportunistically. Size: mixed, days+. Kind: CODE + OWNER-ONLY
    (second author).

### What this audit did NOT verify

- Live CI status, any run list, or whether v1.0.0 exists on origin (no network/`gh` calls;
  the brief restricted evidence to reads and git).
- Every "green" recorded in the repository (tests, TLC, Kani, mutation): no heavy command
  was run, by instruction; those claims are reported as the record's own, tagged VERIFIED
  only as "the file says".
- The rendered site HTML behind the site-numbers check (requires a build).
- The Kani residual surfaces beyond what the cited status notes state (nothing re-measured).
- The `E:\gh\uvocash` programme, by scope.
