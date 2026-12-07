# UVO — Parallel Build Plan (waves, subagents, one writer per file)

Purpose: let a **main agent** build UVO fast and correctly by dispatching many subagents in
parallel, in waves, **partitioning by file so no two subagents ever edit the same file**.
The main agent keeps the shared/concurrent files and does all integration + verification.

Rules that make this safe (non-negotiable):
- **One writer per file.** A subagent owns an explicit path list; it must not touch anything else.
- **No subagent nests subagents** (this client cannot). All fan-out is done by the MAIN agent, in ONE block.
- **Subagents never commit.** They write files and return the list of files changed. The main agent
  commits/lands (clean-tree, leased slot, `agentq publish`/`land` where the repo requires it).
- **Subagents never run long builds themselves** unless the main agent says so; the main agent runs
  the gates (HIDE: `cargo test`; standards: `codwen check`).
- **Every claim is VERIFIED or EXPECTED.** A subagent that cannot verify says so.

---

## Wave 0 — Bootstrap the UVO repo (MAIN agent, mostly serial)

Main agent does (these are shared files, never delegated):
1. `git init` at `E:\gh\uvo`; add `.gitignore`, `.gitattributes` (`* text=auto eol=lf`,
   `*.ledger.jsonl merge=union`), `.editorconfig`, `LICENSE` (Apache-2.0), `.env.example`.
2. Onboard to Codwen Standard (see `../research/standard-inventory.md` §B):
   `check --root . --verbose` → `validate` → `init --write` → `apply --write` →
   `track init --ledger uvo` → `check --root .`.
3. Create the repo skeleton: `spec/`, `crates/`, `apps/`, `sdk/`, `conformance/`, `formal/`,
   `research/` (already has the 5 reports), `docs/`, `governance/`, `site/`, `Cargo.toml`
   (workspace), `rust-toolchain.toml` (pin 1.88+ to match HIDE).
4. Write `README.md`, `AGENTS.md`, `docs/00-master-plan.md`, `GOVERNANCE.md`, `SECURITY.md`,
   `THREAT_MODEL.md`, `CONTRIBUTING.md`.

Exit: `codwen check --root .` exits 0 (warn-only); `cargo metadata` succeeds.

---

## Wave 1 — Specification & research (ZERO dependencies between writers)

Dispatch in ONE block; each writer owns a disjoint directory under `spec/` and `research/`:

| Subagent | Owns (exact paths) | Delivers |
|---|---|---|
| S1.1 Foundations | `spec/foundations/*.md` | UVO-0000 vision, UVO-0001 value model, the math `S=(E,O,A,R,L,P,H)`, `T:S→S'`, `Valid(S,T)`, the 20 invariants (INV-01…20) each with a falsification test idea |
| S1.2 Canonical format | `spec/value/binary.md` | UVO-0002: deterministic CBOR (RFC 8949 §4.2.1) profile, exact field rules, forbidden encodings, max sizes, unknown-critical-field policy |
| S1.3 Identity/HIDE profile | `spec/identity/*.md` | UVO-0003 identity & ownership; UVO-0004 the HIDE integration profile (which HIDE crates/API, version pin 0.10.0, and the **boundary**: no authz in HIDE) |
| S1.4 Instructions & VM | `spec/execution/*.md` | the economic instruction set (reconcile the two op lists into ONE registry), determinism rules (`F(S,T)=S'`), no floats, no external reads |
| S1.5 Objects/ownership | `spec/value/objects.md` | object identity (`EntityId, AssetClassId, ObjectId, StateHash, DomainId`), the **owned vs shared** decision, rights/constraints/encumbrance model |
| S1.6 Mandates | `spec/identity/mandates.md` | UVO-0009 AI mandates: fields, scoping, expiry, revocation; a comparison table vs AP2 / ERC-4337 |
| S1.7 Consensus & domains | `spec/consensus/*.md` | UVO-0007 finality, UVO-0010 domains, UVO-0008 network (research note for now; not built in Genesis) |
| S1.8 Interop/settlement | `spec/interoperability/*.md` | UVO-0012 atomic exchange + UVO-0015: per-domain finality proofs, cross-domain duplication prevention, replay binding to `(domain,chain,entrypoint)`; profile Interledger |
| S1.9 Economy | `spec/economy/*.md` | UVO-0011 monetary models (no policy chosen), UVO-0018 simulation, accounting profile (`Assets=Liabilities+Equity`) |
| S1.10 Threat/trust model | `docs/threat-model.md`, `docs/trust-model.md` | the full threat register + mitigations + what is NOT protected; trust assumptions per profile |
| S1.11 Prior art | `docs/related-work.md` | every system in §10 of the web research, positioned; Axiom as **prior art, not a dependency** |
| S1.12 Spec registry | `spec/registry.json` | the UVO-0000…00NN registry (id, title, status) |

Main agent writes, in the same wave or just after: `spec/README.md`, `docs/limitations.md`,
`docs/glossary.md` (it owns the shared index files these reference).

Exit: every `spec/*.md` exists; `registry.json` parses; no two writers touched one file.

---

## Wave 2 — Rust protocol core (depends on Wave 1; partition BY CRATE)

Dispatch one subagent per **crate** (disjoint directories), after Wave 1 lands:

| Subagent | Crate (`crates/…`) |
|---|---|
| S2.1 | `uvo-types` — core IDs, exact quantities (`bigint`/u128, never float), errors |
| S2.2 | `uvo-format` — canonical CBOR codec, reject non-canonical, vectors |
| S2.3 | `uvo-crypto` — thin wrappers over the chosen audited crates (reuse HIDE where possible) |
| S2.4 | `uvo-hide` — the HIDE adapter (identity, hybrid sign, revoke/recover) **pinned to 0.10.0** |
| S2.5 | `uvo-value` — asset classes, the value object |
| S2.6 | `uvo-ownership` — rights, ownership policies, encumbrance |
| S2.7 | `uvo-authority` — mandates, capability evaluation (deny-by-default, pure) |
| S2.8 | `uvo-transaction` — transaction types + validation preconditions |
| S2.9 | `uvo-execution` — the deterministic VM (`F(S,T)=S'`) |
| S2.10 | `uvo-state` + `uvo-storage` — state, Merkle commitments, local persistence, snapshots |

Main agent owns `Cargo.toml` (workspace members) and any crate that must coordinate two others.

---

## Wave 3 — Genesis experiment + conformance (depends on Wave 2)

| Subagent | Owns |
|---|---|
| S3.1 | `apps/uvo-cli` — the Genesis CLI (`identity create/…/state verify`) |
| S3.2 | `conformance/vectors/**` — acceptance vectors (frozen) |
| S3.3 | `conformance/rejections/**` — rejection vectors (frozen) |
| S3.4 | `conformance/harness/**` + `implementations/independent/**` — a **second implementation** that imports no `uvo-*` crate and passes the harness |
| S3.5 | `fuzz/**` — cargo-fuzz targets (parser, object open, transition) |
| S3.6 | `formal/tla/**` — TLA+ model of transition + conflict resolution; `formal/invariants/**` |
| S3.7 | `benchmarks/**` — the UVO Global Benchmark harness (throughput/latency/state-growth/PQC cost) |

Main agent: runs `cargo test --workspace`, the differential harness, and the Genesis scenario
end-to-end; fixes integration.

---

## Wave 4 — SDKs & apps (depends on Wave 2 core; parallel by language)

| Subagent | Owns |
|---|---|
| S4.1 | `sdk/node` (TS) |
| S4.2 | `sdk/python` |
| S4.3 | `sdk/wasm` |
| S4.4 | `sdk/go` |
| S4.5 | `apps/uvo-node` (experimental node; only after Wave 3) |
| S4.6 | `apps/uvo-explorer` / `apps/uvo-wallet` (thin, local) |
| S4.7 | `site/**` (Astro Starlight docs) |

---

## Wave 5 — Cross-repo integration (one subagent PER REPO, disjoint repos ⇒ safe in parallel)

Each subagent works ONLY in its repo, lands the documents in `../cross-repo-docs/`, and
builds the missing code. **These run in parallel because they touch different repos.**

| Subagent | Repo | Does |
|---|---|---|
| S5.1 | `E:\gh\HIDE` | Land `docs/integrations/uvo.md`; fix the falsified README fuzz count (11→16); NO crypto changes |
| S5.2 | `E:\gh\axiom` | Land `docs/adr/0002`, `0003`; fix the `AGENTS.md` stub; add the interop/boundary concept doc; no UVO dependency |
| S5.3 | `E:\gh\standard` | Land `docs/integrations/uvo.md`; if a UVO facet is genuinely needed, add it as a **new JSON facet file** (never `src/` code); else document that none is needed |
| S5.4 | `E:\gh\codai` | Land `docs/decisions/0008-uvo-adoption.md` (architecture ADR only — the actual `packages/uvo-*` build is a LATER, separately-approved programme) |

**Shared-clone discipline** (mandatory, from the machine rules):
- `E:\gh\codai` is a shared clone — write via a **leased slot** (`agentq lease`) and publish with
  `agentq publish`, never a raw commit in the shared tree. Respect `open files` (`who-owns-file.ps1`).
- `E:\gh\standard` was **dirty (10 paths)** and `E:\gh\codai` **dirty (25 paths)** at research time —
  check `git status` again, do not disturb foreign work, stage explicit paths only.
- Deploys/releases: clean detached worktree only (`deploy-clean.ps1`).

---

## Verification gates (MAIN agent, after each wave)

1. `cargo test --workspace` green (Wave 2+).
2. `cargo +nightly fuzz run <target> -- -runs=100000` for each target (no panic).
3. Differential harness: independent impl reproduces **all** accept/reject vectors.
4. Mutation check: a test named for a property FAILS when the property is broken.
5. Genesis scenario prints the conservation proof `660 + 300 + 40 = 1000`.
6. `codwen check --root .` exit 0; `codwen validate` exit 0.
7. `docs/limitations.md` lists every unproven property; no "stub/de completat" language.

## File-partition summary (avoid collisions)

- `spec/**` → Wave 1 writers (disjoint subdirs).
- `crates/**` → Wave 2 writers (one crate each).
- `Cargo.toml`, `docs/README.md`, `spec/README.md`, `docs/limitations.md`, `docs/glossary.md`,
  `package.json`, `codwen.*.json` → **MAIN agent only**.
- `conformance/**`, `formal/**`, `fuzz/**`, `benchmarks/**` → Wave 3 writers (disjoint subdirs).
- `sdk/**`, `apps/**`, `site/**` → Wave 4 writers (one language/app each).
