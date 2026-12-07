# AXIOM — inventory for UVO (universal value/economy protocol)

**Type:** time-boxed research. **Scope:** read-only inventory of `E:\gh\axiom` (the "Axiom"
project — the transactional write gate for coding agents). **Nothing inside `E:\gh\axiom` was
modified or deleted; nothing was committed.**

**Question:** produce a precise inventory of what axiom is and does, so a new independent
protocol "UVO" (universal value/economy protocol, Rust reference implementation, Apache-2.0,
Codwen Standard) can decide (a) whether axiom's guard/transactional-write machinery is relevant
to "checked economic state transitions", and (b) what documentation/decision records AXIOM itself
needs before it could be used in (or referenced by) UVO.

**Method:** `rg` + `read_file` over the real tree (no recursive `Get-ChildItem`). Reads of
`AGENTS.md`, `PLAN.md`, `README.md`, `MIGRATION.md`, `package.json`, `pnpm-workspace.yaml`,
`codwen.standard.json`, `codwen.platform.json`, `docs/**`, `crates/**`, `packages/**`,
`apps/**`, `action/**`, `.changeset/`, `.github/workflows/`. Every claim below is tagged
`VERIFIED` (I ran/read it this session) or `EXPECTED` (inferred / from repo prose).

---

## Executive summary

AXIOM is a **per-tool-call gate plus a per-change-set transactional apply** for coding agents:
an agent's write/shell call is judged *before* it runs (allow/deny/ask/warn), and a whole change
set (`Plan`) is compiled to a canonical content-addressed `Manifest`, run through deterministic
`checks`, and applied as **one hash-gated two-phase commit** that is byte-undoable and journaled.
It is a **local, single-machine, TypeScript/Node tool** (eleven harness hooks + an MCP server +
CLI + a VS Code extension) with a small **Rust std-only native side-client** for the resident
gate daemon. It is **rule-based and deterministic — there is no LLM anywhere in the decision
path.** It has a public MIT licence (note: the UVO brief says Apache-2.0; see §9).

For **UVO**, the *ideas* are directly relevant (content-addressed transition commitment,
fail-closed deterministic authorization, atomic pre-image-checked apply, append-only journal,
signed/anti-rollback proofs) but the *code* is not portable to a Rust value protocol, and the
system has no economic semantics, no replication, and no multi-party trust model.

---

## 1. What is axiom, precisely

> **AXIOM is the transactional write gate for coding agents.** It sits between an agent and your
> repository: every write and shell command the agent attempts is judged before it runs, and a
> change set the agent submits is applied as one transaction you can undo byte for byte.
> — `README.md:18-20` `[VERIFIED]`

The v2 design states the same thesis in the tracker:

> *AXIOM is the transactional write gate for multi-agent repos*: one `Plan` → canonical
> `Manifest` (in-toto Statement, sha256 per file) → set-level `checks` → hash-gated, two-phase,
> rollback-able `apply` → durable record. — `PLAN.md:26` (executive summary) `[VERIFIED]`

**Core abstraction — two halves** (`docs/concepts/glossary.md:11-12`) `[VERIFIED]`:

| Half | Meaning | Where |
|---|---|---|
| **gate** | The per-*tool-call* decision: `axiom hook gate --stdin` reads one harness payload and answers **allow / deny / ask / warn**. Judges write targets (containment, `deny`/`allow`/`ask` globs, secrets, size) and shell commands (command rules, git state, sessions). | `packages/mcp/src/gate.ts` |
| **pipeline** | The per-*change-set* path: `Plan → Manifest → checks → apply → journal`. | `packages/{plan,checks,apply}` |

The **"axiom protocol"** in practice is the wire contract: `apiVersion: "axiom.codai.ro/v3"`
(the older `"axiom.dev/v2"` still parses), a JCS (RFC 8785)-canonical `ManifestBody` whose
`manifestDigest = sha256(JCS(body))`, and a single closed `ERROR_CODES` enum
(`packages/schema/src/errors.ts`; `docs/reference/error-codes.md`). Types come from Zod v4
schemas in `@codai/axiom-schema` (`docs/design/v2-architecture.md` §2.2) `[VERIFIED]`.

A `Plan` is what the agent wants to change (artifacts: path, op, source); a `Manifest` is the
content-addressed canonical form (path + op + sha256, no content, no timestamps); a
`ManifestBundle` is `{ manifest, manifestDigest, blobs }` and is what moves between tools
(`docs/concepts/glossary.md` objects table) `[VERIFIED]`.

---

## 2. Package / workspace inventory

`pnpm-workspace.yaml` workspace = `packages/*` (excluding `packages/_v1`) + `apps/*`.
Extracted from each real `package.json` `[VERIFIED]`:

| Dir | Published name (npm / Marketplace) | Ver | private | Bin | One-line purpose |
|---|---|---|---|---|---|
| `packages/schema` | `@codai/axiom-schema` | 3.0.0 | no | — | Zod v4 schemas for every wire type, closed `ERROR_CODES`, JSON Schemas |
| `packages/canon` | `@codai/axiom-canon` | 3.0.0 | no | — | JCS (RFC 8785), sha256, in-toto statements, DSSE envelopes |
| `packages/plan` | `@codai/axiom-plan` | 3.0.0 | no | — | `Plan → ManifestBundle` compiler (inline/CAS/ref/patch/template) |
| `packages/checks` | `@codai/axiom-checks` | 3.0.0 | no | — | 18 predicates + built-in profiles + external guard runner |
| `packages/apply` | `@codai/axiom-apply` | 3.0.0 | no | — | Containment, two-phase commit, journal, rollback, lock, PR mode, `verifyTree` |
| `packages/mcp` | `@codai/axiom-mcp` | 3.0.0 | no | `axiom`, `axgate`, `axiom-mcp` → `dist/cli.js` | **The published bin**: CLI, MCP server, gate hook + daemon, SEA entry |
| `packages/axm` | `@codai/axiom-axm` | 3.0.0 | no | `axm-lsp` → `dist/lsp-main.js` | `.axm` plan language: parser, formatter, LSP |
| `packages/axm-lsp` | `@codai/axiom-axm-lsp` | 3.0.0 | no | `axiom-axm-lsp` → `dist/main.js` | Deprecated re-export of `@codai/axiom-axm/lsp` (through 3.x) |
| `packages/emitters-web` | `@codai/axiom-emitters-web` | 3.0.0 | no | — | Optional `template` emitter (Next 16 / Hono 4) |
| `packages/vscode-axm` | `axiom-axm` (Marketplace/Open VSX `dragoscv.axiom-axm`) | 3.0.0 | **yes** | — | VS Code / Open VSX extension (gate status bar + `.axm`) |
| `packages/testkit` | `@codai/axiom-testkit` | 2.0.0 | **yes** | — | golden fixtures, fast-check arbitraries, tmp-repo helpers |
| `packages/conformance` | `@codai/axiom-conformance` | 2.0.0 | **yes** | — | MCP conformance harness |
| `packages/axiom-hook-{linux-x64,linux-arm64,darwin-x64,darwin-arm64,win32-x64}` | `@codai/axiom-hook-<platform>` | 3.0.0 | no | (native exe) | 5 platform npm packages shipping the Rust gate client |
| `apps/site` | `@codai/axiom-site` (private) | — | yes | — | Astro 7 + Starlight docs site |
| `crates/axiom-hook` | (Cargo, `publish = false`) | 3.0.0 | — | `axiom-hook` | Native thin client for the gate daemon (Rust 2024, std only) |
| root | `axiom-monorepo` | **2.0.0** | yes | — | monorepo root (version stale vs the 3.0.0 packages — see §9) |

Feature flags / notable layout `[VERIFIED]`:
- `docs/README.md` says "All public packages share one version and release together"; the
  workspace root `package.json` still says `2.0.0` (`package.json:4`) while every package is
  `3.0.0` — the release version is driven by Changesets + `sync-release-versions.mjs`, the root
  field is cosmetic/stale. `[VERIFIED]`
- `packages/_v1` is the frozen, excluded-in-workspace v1 tree (`pnpm-workspace.yaml:3`).
- Release bundling: `@codai/axiom-mcp` ships a thin lazy-chunked `dist/cli.js`; bundle-size
  guard cap **950 KB** (`docs/design/v2-architecture.md` §1) `[VERIFIED]`.

---

## 3. The core model — how allow/deny/warn is decided

**Rule-based and deterministic, with optional expression/external predicates in the check
layer. No LLM, no model, no heuristics that call out.** `[VERIFIED]`

### 3a. Gate (per tool call)
- Config type `GateProfileSchema`, loader `loadGateProfileForRoot` / `loadGateProfile` in
  `packages/mcp/src/gate.ts` (`docs/reference/profiles.md`, "Where the gate finds its policy")
  `[VERIFIED]`.
- Decision primitives:
  - **path globs** — `deny` / `allow` / `ask` matched with picomatch `dot: true`
    (case-insensitive on win32/darwin since v3, per reality-check P0-5 → S-1303) `[VERIFIED]`.
  - **containment** — `realpath`, no `cwd` fallback, `RelPath` schema, symlink/junction refusal
    (`ERR_CONTAINMENT`, `ERR_SYMLINK_IN_PATH`) `[VERIFIED]`.
  - **secret / size scan** — `content.noSecrets` (regex names: `credentialAssignment`, `awsKey`,
    `githubToken`, `privateKey`, `jwt`, `slackToken`; PII opt-in) and `content.maxBytes` `[VERIFIED]`.
  - **command rules** — `CommandsConfigSchema` in `packages/mcp/src/command-rules.ts`: regex
    (`pattern`) or argv-shape (`argv`) rules with `decision: deny|ask`, plus the built-in `house`
    pack (19 rules: `house.gitAddAll`, `house.forcePush`, `house.resetHard`, `house.sqlDeleteAll`,
    …). A shared shell lexer (`shell-lex`) splits on `;`, `&`, `|`, newline, decodes `-EncodedCommand`.
  - **git-state facts** — `packages/mcp/src/gitfacts.ts` reads `.git` (index v2–v4, packed refs,
    worktrees) without spawning git (`git.destructiveTree`, clean-tree for deploy-class commands).
  - **sessions / coordination** — `session-guard.ts` (cross-session foreign-write, blind overwrite,
    stale script), `coord.ts` (marks/leases/queue).
- Decision output vocabulary (`docs/concepts/glossary.md` "gate verdict"): **allow / deny /
  ask / warn**. `warn` (mode) turns non-hard denies into warnings; `hard` codes deny in every
  mode and cannot be overridden. Denies are emitted as a JSON document (exit 0 for JSON-aware
  harnesses; `--deny-exit 2` for Windsurf) — reality-check P0-derived (S-801). `[VERIFIED]`
- The OWASP Agent Control Standard v0.1 mapping: AXIOM is the **Guardian on the write channel,
  emits only allow/deny, never modify/ask/defer** (`docs/guides/checks.md`, `docs/concepts/trust-model.md`)
  `[VERIFIED]`.

### 3b. Checks (per change set)
- `@codai/axiom-checks` runs a list of `CheckRef`s over a `ManifestBundle` → `CheckReport`.
  Every check is a **typed predicate** with a Zod-validated `params`. Registry:
  `packages/checks/src/predicates/index.ts` (`docs/guides/checks.md` "Predicate catalogue") `[VERIFIED]`.
- The 18 built-ins include: `path.allow`, `path.deny`, `path.reservedNames`, `content.noSecrets`,
  `content.maxBytes`, `content.encodingUtf8`, `manifest.maxArtifacts`, `manifest.maxTotalBytes`,
  `deps.max`, `deps.deny`, `repo.noOverwriteOf`, `repo.requireCompanion`, `manifest.preImage`,
  `manifest.requireSigned`, and the three "language" predicates **`expr.cel`**, **`expr.cedar`**,
  **`guard.external`** `[VERIFIED]`.
- **Verdict semantics** (fail-closed): `pass` / `fail` (an `error`-severity finding) / `error`
  (unknown predicate, invalid params, a provider threw, `guard.external` requested but not
  enabled). `error` is never downgraded; `apply` treats anything other than `pass` as
  `ERR_CHECKS_FAILED` (`docs/guides/checks.md` "Verdict and fail-closed semantics") `[VERIFIED]`.
- **Expression languages**: `expr.cel` via `@marcbachmann/cel-js` (closed 25-function allowlist,
  literal-only `matches()`, AST/size/time caps) and `expr.cedar` via optional
  `@cedar-policy/cedar-wasm` (per-artifact `isAuthorized`). Both are deterministic/offline;
  every eval error → `error` verdict (`PLAN.md` D-15, D-25) `[VERIFIED]`.
- **External guards**: `guard.external` spawns a repo script (`scripts/check-*.mjs`, `spawn`
  args array, no shell, wall-clock timeout, JSON stdout contract); needs `facts.allowGuards: true`
  **and** the process flag `--allow-guards`, else one `ERR_UNSUPPORTED_OP` error finding
  (`PLAN.md` S-202; `docs/guides/checks.md`). `[VERIFIED]`

**Determinism guarantees** (`docs/design/v2-architecture.md` §2.3–2.4) `[VERIFIED]`: JCS
canonicalisation, no timestamps in the hashed body, artifacts sorted by path bytes, `checks`
sorted by id, golden digests identical across OSes (`check-golden-digests` guard).

---

## 4. The `.axiom` config format and profiles

**Source of truth:** `docs/reference/profiles.md`; schema `AxiomConfigFileSchema`
(`packages/schema/src/config.ts`), loader `packages/mcp/src/profile-v3.ts`. `[VERIFIED]`

### 4a. File format (since 3.0, one file)
`.axiom/axiom.json`:

```json
{
  "$schema": "https://dragoscv.github.io/axiom/schemas/v3/AxiomConfig.schema.json",
  "version": 3,
  "extends": ["axiom:strict", "./team.json", "@codai/axiom-pack-house"],
  "allowNpmPacks": false,
  "gate":   { "deny": ["infra/prod/**"], "mode": "warn" },
  "checks": { "extends": "strict", "checks": [] }
}
```

| Key | Type | Meaning |
|---|---|---|
| `$schema` | string | editor hint |
| `version` | int | policy format major; understands `3`; a higher value is refused `ERR_PROFILE_VERSION` (never fail-open) |
| `extends` | string[] ≤32 | layers merged in order; each is a relative file (must stay inside root or `~/.axiom`), a built-in pack (`axiom:default|strict|permissive`), or an installed npm pack `@codai/axiom-pack-<name>` |
| `allowNpmPacks` | bool | allow non-`@codai` npm packs |
| `gate` | object | the gate policy (`GateProfileSchema` after merge) |
| `checks` | object | the check `Profile` without `apiVersion`/`kind` |

- The file is a **loose object**: unknown top-level keys warn and are ignored (so a newer 3.x
  file still works on an older 3.x) — a deliberate reversal of the v2 strict schema (reality-check
  P0-11 → D-42). The file never participates in a digest. `[VERIFIED]`
- **Merge rules:** objects deep-merge; `deny`/`ask`/`hard`/`allow` arrays are **unioned** (a pack
  can add but never drop a deny); `checks` merge by `id`; a cycle or depth >8 → `ERR_INVALID_PROFILE`. `[VERIFIED]`
- **Gate keys** (19 keys; `docs/reference/profiles.md#gate-keys`): `deny`, `ask`, `allow`,
  `noSecrets`, `pii`, `noSecretsExclude`, `maxBytes`, `steer`, `steerGlobs`, `record`, `commands`,
  `sessions`, `undo`, `coordination`, `git`, `shadow`, `mode`, `hard`, `override`, `outside`. `[VERIFIED]`

### 4b. Locations & lookup order
1. `--profile <file>` (always wins), 2. `<root>/.axiom/axiom.json` (`gate` section),
3. `<root>/.axiom/gate-profile.json` (legacy 2.x), 4. `~/.axiom/gate-profile.json`,
5. built-in default. **Slot inheritance**: a linked git worktree ("agent slot") with no
`axiom.json` inherits the main clone's profile if its own copy is missing/older
(`docs/reference/profiles.md`, mermaid). `[VERIFIED]`

Legacy files `.axiom/gate-profile.json` and `.axiom/profiles/<name>.json` are still read with a
deprecation warning; `axiom migrate --profile` (old verb `axiom setup migrate --profile`) folds
them into `axiom.json` (`MIGRATION.md` §From 2.x to 3.0; `PLAN.md` D-42, S-1309). `[VERIFIED]`

### 4c. Adoption
`axiom setup init` detects the harness and writes an **enforcing** policy: the built-in deny list
(`.git/**`, `.axiom/**`, lockfiles, `.env*`, `node_modules`, …), the `house` command pack, and four
hard codes (`house.forcePush`, `house.resetHard`, `house.cleanForce`, `house.worktreeRemoveForce`)
— preview with `--dry-run` (`README.md` Quickstart; `docs/reference/profiles.md` "What
`axiom setup init` writes"). `axiom setup doctor` verifies bin-on-PATH, hook wiring, latency,
policy validity (exit 2 = a check failed). `[VERIFIED]`

---

## 5. Rust side — `crates/`

Only **one** crate: `crates/axiom-hook` `[VERIFIED]`. Files: `Cargo.toml`, `Cargo.lock`,
`README.md`, `src/{main,deny,fallback,http,json,pct,sha,state}.rs`, `tests/cli.rs`, `bench/bench.mjs`.

- **Rust edition 2024**, `rust-version = 1.85`, **std only, no crates** (`[dependencies]` empty),
  `publish = false`, `version = "3.0.0"` kept equal to `@codai/axiom-mcp` (`crates/axiom-hook/Cargo.toml:1-20`)
  `[VERIFIED]`.
- Purpose: a **native thin client** for the resident gate daemon — harness hooks start one process
  per tool call; starting Node costs 60–100 ms, the native exe about half (`crates/axiom-hook/README.md`)
  `[VERIFIED]`.

**Is there a Rust core exported to TS? No.** There is **no napi**, **no wasm authored in Rust**,
and no `cdylib`/`node_binding`. `publish=false` and an empty dependency list rule out an addon
build. `[VERIFIED — explicit not found: no `napi`/`wasm-bindgen`/`crate-type` in the tree]`

**How the TS↔Rust boundary is built:** by **process + loopback HTTP**, not by FFI. The Rust
client POSTs the raw hook payload to the Node daemon
(`POST /v1/gate?a=<arg>…`) and accepts the answered verdict only if the response is framed,
exit-tagged, and carries `x-axiom-mac == HMAC-SHA256(key, nonce "\n" exit "\n" sha256(body))`;
otherwise it falls back to spawning the installed `axiom` (found without a shell), and if neither
runs it **fails closed** in the harness's deny format. The wire protocol is defined once in
**`packages/mcp/src/daemon-proto.ts`** ("change both together", `crates/axiom-hook/README.md`;
`PLAN.md` D-37, S-902, S-1304). `[VERIFIED]`

Note: the only WebAssembly in the product is **`@cedar-policy/cedar-wasm`** (optional dep consumed
by the TS checks layer, an upstream artifact) — not a Rust-authored module of axiom. `[VERIFIED]`

Distribution of the crate: `release.yml` builds it on 5 native runners and attaches
`axiom-hook-<target>[.exe]` to the GitHub release (SHA256SUMS + Sigstore). `[VERIFIED]`

---

## 6. CI / workflows and release flow

`.github/workflows/` `[VERIFIED]`: `ci.yml`, `codeql.yml`, `mutation.yml`, `pages.yml`,
`release.yml`, `scorecard.yml`, `vscode-extension.yml`. `.changeset/config.json` present.

- **`ci.yml`**: `changes` classifier (docs-only → `code=false` to save minutes, `ci.yml:1-11`),
  `docs-guards` (dependency-free guards: tracker-sync, stale-markers, action-pins), `quality`
  matrix (ubuntu node22 + node24, windows-2025 node24, macos-15 node24: lint → build → typecheck
  → `vitest run --coverage` → guards `--strict --skip=release-complete`), `rust` (fmt, clippy
  `-D warnings`, test), plus conformance and verify-action jobs (`ci.yml` §jobs) `[VERIFIED]`.
- **`release.yml`** (driven by Changesets, `package.json:scripts.release`):
  - `pnpm build && pnpm guards && changeset publish` → npm with **trusted publishing (OIDC)
    provenance**; `version-packages` also runs `scripts/sync-release-versions.mjs`.
  - **standalone SEA binaries** (`node --build-sea` on 5 runners) + **`SHA256SUMS`** + Sigstore
    `actions/attest-build-provenance` (D-27, S-505) `[VERIFIED]`.
  - **VS Code extension** publish: `vsce publish --azure-credential` (Entra managed identity via
    GitHub OIDC, `environment: marketplace-publish`) to the VS Code Marketplace; **Open VSX** via
    `ovsx` (S-412, S-601) `[VERIFIED]`.
  - **Homebrew tap** `dragoscv/homebrew-tap` (`scripts/render-homebrew-formula.mjs`, deploy key) `[VERIFIED]`.
  - **MCP Registry** `io.github.dragoscv/axiom` via `mcp-publisher login github-oidc` (D-29) `[VERIFIED]`.
  - moving `v2`/`v3` action tags (forward-only since S-1322), draft-until-assets.
- Other workflows: `mutation.yml` (blocking mutation smoke, `scripts/mutation-smoke.mjs`),
  `codeql.yml` (JS/TS + Actions SAST), `pages.yml` (Astro site → GitHub Pages), `scorecard.yml`
  (OpenSSF), `vscode-extension.yml` (manual re-publish). `[VERIFIED]`
- **Release flow, end to end** (`CONTRIBUTING.md` / `PLAN.md` Phase 5–13): add a `.changeset/*.md`
  → `pnpm version-packages` → commit → tag `vX.Y.Z` → push → `release.yml` publishes with
  provenance and uploads assets → live verification (npm count, GitHub release assets,
  registry, Marketplace, Open VSX, brew, `gh attestation verify`). `[VERIFIED]`

---

## 7. Codwen Standard wiring

Two root files wire the repo to the Codwen Standard `[VERIFIED — quoted verbatim]`.

**`codwen.standard.json`** (root):

```json
{
  "$schema": "https://standard.codwen.com/schema/codwen.standard.json",
  "standard": "^1.2.0",
  "profiles": ["core"],
  "surfaces": ["*"],
  "facets": {},
  "off": [],
  "attestations": {
    "ci.slowest-gate-budget": { "by": "Dragos Catalin Vladulescu", "at": "2026-11-29",
      "note": "pre-commit < 5 s … pre-push < 45 s … CI PR < 3 min … CI main < 10 min … see docs/performance.md" },
    "config.env-docs":      { "at": "2026-11-30", "note": "Every environment variable … recorded in docs/environment.md …" },
    "test.coverage":        { "at": "2026-11-30", "note": "pnpm test:coverage runs `vitest run --coverage` … over packages/*/src/**" },
    "legal.open-source-posture": { "at": "2026-11-30", "note": "Open source under MIT (LICENSE at the repository root) … published to npm as @codai/axiom-mcp …" },
    "product.model-reviewed":    { "at": "2026-11-30", "note": "codwen.platform.json reviewed against the repository as it is on 2026-11-30 …" },
    "legal.cookie-consent":      { "at": "2026-11-30", "note": "The documentation site sets no cookies … AXIOM sets no cookies and sends no telemetry …" },
    "release.surfaces":          { "at": "2026-11-30", "note": "The version is named in the root package.json, every package.json under packages/ …" }
  },
  "reporters": { "issues": { "enabled": false } }
}
```

- Facets: **none declared** (`"facets": {}`); profile `core`; all surfaces; 7 attestations
  recorded (by/at/note). Notably `legal.open-source-posture` states the licence is **MIT**
  (see §9 — mismatch with UVO's stated Apache-2.0 expectation for the standard, not axiom).

**`codwen.platform.json`** (root) — declares AXIOM a **local tool with no signed-in surface**:

```json
{
  "$comment": "AXIOM is a local tool - a CLI and MCP server, editor extensions and a native hook -
               with a public documentation site. It has no signed-in surface, no roles and no tenancy,
               so those sections are deliberately absent. …",
  "surface": { "public": ["/overview/","/getting-started/", … "/legal/terms/"],
               "private": [], "individual": [], "shared": [], "classification": ["public"] },
  "domains": [ { "host": "dragoscv.github.io", "purpose": "docs", "env": "prod", "canonical": true },
               { "host": "registry.npmjs.org", "purpose": "download", "env": "prod", "canonical": true } ],
  "stores": [ { "surface": "npm", "store": "npm", "id": "@codai/axiom-mcp", "status": "live" },
              { "surface": "vscode", "store": "marketplace", "id": "dragoscv.axiom-axm", "status": "live" } ],
  "routes": { "manifest": null, "convention": "Astro Starlight … by apps/site/scripts/sync-docs.mjs", … }
}
```

No `roles`/`tenancy` sections (absent by design). `[VERIFIED]`

---

## 8. Docs: what is in `docs/`, ADR convention

`docs/` `[VERIFIED]`: `README.md` (index, sidebar order), `concepts/` (pipeline, invariants,
trust-model, cas, glossary), `guides/` (apply, checks, signing, verify-tree, snapshot, emitters,
migrate, command-rules, sessions, undo, coordination, stats, human-confirm, managed, sarif, otel),
`reference/` (cli, mcp-tools, plan-format, error-codes, profiles, axm-syntax, versioning),
`spec/` (attestation/apply/v1, attestation/agent-decision/v0.1, build/plan@v2, builder/mcp@v2),
`integration/` (codai, brivio, metu, agentq, harnesses, github-action, vscode), `design/`
(`v2-architecture.md`, `decisions.md`), `research/` (dated 2026-09-18/19 + 2026-10-19 reality-check),
`runbooks/`, `legal/`, `archive/` (v1), plus `environment.md`, `performance.md`, and the tracker
trio (`AXIOM.md`, `AXIOM.csv`, `AXIOM.ledger.jsonl` — the append-only ledger view). `[VERIFIED]`

**Decision-log convention:** there is **a real ADR directory** `docs/adr/` with **exactly one
file so far**, `0001-record-architecture-decisions.md` (status accepted, dated **2026-11-30**),
which establishes the convention ("one decision per file; a later decision supersedes rather than
edits"). The substantive history lives in **`PLAN.md §1`** (decisions **D-01 … D-46**) mirrored in
`docs/design/decisions.md` (index only, D-01…D-31 tabled) and enforced by the `check-tracker-sync`
guard. So: **an ADR process exists but is brand new and nearly empty; the decision record for
everything that matters today is `PLAN.md`, not `docs/adr/`.** `[VERIFIED]`

`apps/site` (Astro 7 + Starlight) generates the published site from `docs/**` via
`apps/site/scripts/sync-docs.mjs` (H1 → title, `.md` → route links); it also serves
`llms.txt`/`llms-full.txt`, `install.sh`, `install.ps1` (`PLAN.md` D-28, S-504). `[VERIFIED]`

---

## 9. Gaps / limitations axiom documents about itself

`[VERIFIED]` — quoted / cited exactly:

- **`AGENTS.md` is an unfilled template.** The very first file "an agent reads before touching this
  repository" still contains `TODO: one short paragraph. What the project is, who uses it, and what
  "working" means.` at `AGENTS.md:8` and a closing
  `<!-- Replace every TODO above and delete the sections that do not apply. -->` at `AGENTS.md:42`.
  Commands/layout describe a generic `src/`+`test/` repo that axiom is not. **The repo's own
  agent-onboarding entry point is a stub.**
- **Profiles doc's own caveat** (`docs/reference/profiles.md`, IMPORTANT block): *"In this release
  the **gate** reads the `gate` section of `.axiom/axiom.json`. The `check` and `apply` commands
  and MCP tools still resolve check profiles from `.axiom/profiles/<name>.json` and the built-ins;
  the `checks` section is validated, merged and written by `axiom setup migrate --profile`, but is
  not yet what `check`/`apply` evaluate. Keep `.axiom/profiles/<name>.json` until that lands."*
  → the "one file" story is **not fully true for the check/apply path**.
- **Reality check 2026-10-19** (`docs/research/2026-10-19-reality-check.md`) — 14 verified P0s and
  many P1s, most fixed in v3.0.0 (Phase 13, S-1301…S-1323), but the doc documents the historical
  posture: *"the gate's security claims break under a determined agent: 13 bypasses reproduce, and
  the apply layer can be made to overwrite its own trust store."* P0s included daemon squatting,
  override-from-content, shell-scan gaps, case-sensitive globs, `.axiom/` reserved-prefix bypass,
  unverified CAS `ref` hits, strict-profile → fail-open, missing third-party notices, dark-mode
  contrast. **These are stated as fixed in v3, but the research note is the honest record.**
- **Licence string is MIT, not Apache-2.0.** `codwen.standard.json` attestation
  `legal.open-source-posture` and `README.md` badges say **MIT** (`LICENSE` = MIT, per README).
  UVO is planned as Apache-2.0; if axiom is only *referenced* that is irrelevant, but if any axiom
  text/code were ever reused the licence terms differ. `[VERIFIED]`
- **`apiVersion` / predicate URIs use domains not owned by the project.** `PLAN.md` D-41: keep the
  `axiom` bin + add `axgate` (Axiom, Inc. ships an unrelated `axiom` CLI); new `apiVersion`
  `axiom.codai.ro/v3` while `axiom.dev/v2` keeps parsing; predicate URIs move to the docs site.
  Reality-check P1: *"`axiom.dev` is not controlled by the project but appears in `apiVersion` and
  in the attestation predicate URI … Trademark search → lawyer."* (Also `auxidus.dev` appears as a
  legacy agent-decision predicate URI, `PLAN.md` D-37.) `[VERIFIED]`
- **Support window** D-46: *"3.x only — 2.7.x is unsupported from the 3.0.0 release."* `[VERIFIED]`
- **`packages/_v1` is frozen** and excluded from the workspace; its tests carry `it.skip(... TODO:
  populate snapshots)` stubs (`packages/_v1/axiom-tests/src/golden.test.ts:107,118,155,166`,
  confirmed by a `rg TODO` sweep). `[VERIFIED]`
- **Root `package.json` version `2.0.0`** while packages are `3.0.0` (`package.json:4`) — cosmetic
  drift; `release.surfaces` attestation enumerates where the version *must* be named (root
  package.json is named there, so this is a live minor inconsistency). `[VERIFIED]`
- A repo-wide `rg TODO|FIXME|XXX|HACK` over `packages/`+`crates/`+`apps/` returns only the `_v1`
  stubs, a test fixture string, and a `grep -r TODO src` test payload — **no open TODO markers in
  the live 3.x source.** `[VERIFIED]`

---

## 10. Relevance to UVO

**Verdict (reasoned): AXIOM is relevant to UVO as *prior art and conceptual reference*, not as a
dependency, and not as a component to reuse. UVO may name AXIOM in a "related work / inspirations"
section; it should not link to or import it as a protocol primitive.** `[EXPECTED — reasoned
verdict]`, built on the following `[VERIFIED]` facts.

### What maps cleanly onto "checked economic state transitions"

| AXIOM mechanism (VERIFIED) | UVO analogue |
|---|---|
| `Plan` → canonical `Manifest`, `manifestDigest = sha256(JCS(body))` (`docs/concepts/glossary.md`) | a **content-addressed commitment to an intended transition** — the digest is the thing a human/verifier approves |
| `checks` with `pass/fail/error`, fail-closed, closed `ERROR_CODES` (`docs/guides/checks.md`) | **deterministic authorization** of a transition: every rule must affirmatively pass; "cannot decide" = reject |
| typed predicate registry + `expr.cel` / `expr.cedar` (closed allowlists, no clock/network/random) (`PLAN.md` D-03, D-15, D-25) | a **policy engine for transition predicates** that is reproducible across machines |
| two-phase commit, pre-image hashes, TOCTOU re-check, rollback to byte-identical tree, single-writer lock (`docs/guides/apply.md`, glossary "two-phase commit") | **atomic, replay-safe application of a state transition** with a provable pre-state |
| apply journal (hash-chained), `.axiom/decisions.jsonl` (JCS `args_hash`, redacted) (`docs/concepts/glossary.md` "journal") | **append-only audit trail** of transitions/authorizations |
| DSSE (Ed25519) signatures, in-toto Statements, anti-rollback `counter`, root binding (`docs/concepts/trust-model.md` §4–5) | **signed proof + replay/reorder protection** for a committed transition |
| `verifyTree` + GitHub Action + `gh attestation verify` (`action/action.yml`, `docs/guides/verify-tree.md`) | **independent later verification** that a committed state matches its commitment |

These are genuinely the same *ideas* UVO's "verified state transition / deterministic
authorization" needs, and AXIOM has stress-tested them in production (adoption in codai, brivio,
metu; a 59-repo offline eval arm, `PLAN.md` D-26/S-414). They are a good citation for "this shape
of design is practical, not theoretical".

### Why UVO should **not** depend on or embed AXIOM

- **Wrong language/runtime and wrong substrate.** AXIOM is TypeScript/Node (min Node ≥22.14,
  `package.json`), operating on **files in one repo root**; the Rust part is a std-only *process
  client*, not a library, and is **not exported to TS** (§5). UVO is a Rust reference
  implementation of a value protocol — there is no reusable Rust core here. `[VERIFIED]`
- **No economic semantics.** Nothing in AXIOM models value, balances, transfers, or conservation;
  its "state" is file bytes. Reusing it would mean re-deriving all economics anyway. `[VERIFIED]`
- **Single-machine, single-operator trust model.** Roots are an explicit local allowlist with no
  network; the trust store is per-root local keys; there is no replication, consensus, or
  multi-party authorization (`docs/concepts/trust-model.md` §1–4). A universal *economy* protocol
  needs multi-party/possibly adversarial parties — out of AXIOM's model. `[VERIFIED]`
- **Licence differs from UVO's plan** (MIT vs Apache-2.0) — irrelevant for citation, relevant if
  any text were copied. `[VERIFIED]`

### Net recommendation for UVO
1. **Cite, do not depend.** Reference AXIOM in a "prior art / related designs" doc as an existing,
   shipped instance of content-addressed + fail-closed + two-phase-commit + attested transitions.
2. **Borrow the *concepts*, re-implement in Rust:** JCS-canonical commitments, a closed error/
   denial enum, "error blocks" semantics, pre-image binding + TOCTOU, hash-chained journal,
   anti-rollback counters, in-toto/DSSE-compatible attestations.
3. **Do not borrow the *semantics*:** AXIOM's authorization is about filesystem safety, not value
   conservation or economic invariants; UVO must define its own transition algebra.

---

## What axiom needs (docs/decisions) before UVO references it

The following is a concrete list of documentation / decision records **AXIOM itself** would need
(proposed paths under `E:\gh\axiom\docs\`) before it is healthy to be referenced by an external
protocol such as UVO. Ordered by importance. `[EXPECTED — proposed]`

1. **`docs/adr/0002-uvo-interoperability-scope.md`** *(or `…-external-protocol-reference.md`)* —
   a decision that states **exactly what an external protocol may rely on**: that `apiVersion`,
   `manifestDigest`, `ERROR_CODES`, and the attestation predicate URIs are *stable interfaces*, and
   that everything else (types, CLI nouns, profile keys) is internal and may change. Today the only
   "contract" statement is prose in `docs/reference/versioning.md`; a citable ADR is missing.
2. **`docs/adr/0003-domain-ownership-and-predicate-uris.md`** — settle the `axiom.dev` /
   `axiom.codai.ro` / `auxidus.dev` / trademark issue (reality-check P1, `PLAN.md` D-41). An
   external protocol cannot cite a predicate URI the project does not control.
3. **`docs/spec/`** — a **versioned "AXIOM wire specification"** page per external surface UTF
   (Manifest, CheckReport, ApplyResult, attestation predicate URIs) with an explicit
   stability/compatibility statement. Today the specs are per-attestation pages only; there is no
   single "what is a stable interface" document a third party can point at. (Path suggestion:
   `docs/spec/wire/v3.md`, `docs/spec/compatibility.md`.)
4. **`docs/reference/versioning.md`** — extend with an explicit **"external-consumer stability
   policy"** (what triggers a major bump; the `isLegacyApiVersion()` guarantee; deprecation
   windows). The file exists but is aimed at users, not external protocols.
5. **`docs/adr/0004-open-source-license-policy.md`** — record the **licence decision** (MIT today)
   and, if any cross-project reuse is intended, reconcile it with downstream expectations
   (UVO plans Apache-2.0; a mapping/reuse policy prevents the mismatch being discovered later).
6. **`docs/concepts/interop-and-threat-model-boundary.md`** *(or extend `docs/concepts/trust-model.md`)*
   — a page that states the **assumptions AXIOM does NOT provide**: single-operator, local,
   no-replication, no-economic-semantics, no-consensus. This is what stops an external protocol
   from over-reading what "transactional write gate" implies.
7. **Fix `AGENTS.md`** (`AGENTS.md:8`, `:42`) — replace the TODO template with the real one-paragraph
   "what this is / what working means" and the real layout/commands. A repo that wants to be
   referenced by another project should not have a stub as its front door for agents.
8. **A decision note on the ligature/ligature-free name collision** — `PLAN.md` D-41 already flags
   the `axiom` bin vs Axiom, Inc.; the ADR should be filed (currently it lives only as a tracker
   row) because a UVO reference will print the name and the `axgate` alias matters for citation.

### Should AXIOM be mentioned in UVO at all?

**Yes — mention it, in a clearly-scoped "prior art / related designs" section, and nowhere as a
dependency or normative reference.** Rationale `[EXPECTED]`: the *design ideas* are directly
relevant and load-bearing for UVO's "verified state transition / deterministic authorization" story,
and AXIOM is a rare shipped example of them, so a citation strengthens UVO; but UVO must **not**
build on it (wrong runtime, no Rust core, no economic semantics, single-operator trust, different
licence). Ship the mention only **after** items 1–6 above exist on the AXIOM side, so the citation
points at a stable, citable interface and an honest boundary statement rather than at prose.

---

*End of report. Nothing in `E:\gh\axiom` was modified; nothing was committed.*
