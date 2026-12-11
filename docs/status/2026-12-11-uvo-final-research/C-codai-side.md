# C — What UVO needs from codai, and what codai docs/decisions must be created

**Question.** How does UVO (`E:\gh\uvo`) relate to the Codwen platform repo (`E:\gh\codai`), what does
UVO need codai to provide, and which documentation/decisions should be **created or edited in
`E:\gh\codai`** so UVO is adoptable/complete there?

**Method.** Read-only. `rg` + `read_file` only; nothing in `E:\gh\codai` was created, edited or
deleted. Every claim tagged **VERIFIED** (read/ran it) or **CLAIMED** (stated by a UVO doc) /
**EXPECTED** (inferred). Line numbers are as read 2026-12-11.

**Repos at read time (VERIFIED):**
- `E:\gh\uvo` @ `67688af` (main), clean.
- `E:\gh\codai` @ `8ad2706711` (main = origin/main), shared clone.

**Headline.** The UVO docs are **stale about codai**. They say "codai adopting UVO is documented,
not built … No `packages/uvo-*` code exists" (`docs/03-codwen-integration.md:73-74`) and "No
`packages/uvo-*` code in codai" (`cross-repo-docs/LANDING-MANIFEST.md:29`) — but codai **already
ships `packages/uvo-verifier/`**, a read-only UVO verifier, committed on `main` (`909254d008`) and
mentioned by **no** UVO document (`rg -i "uvo-verifier" E:\gh\uvo → 0 hits`, VERIFIED). The
architecture ADR is landed; the first consumer slice is landed; neither is recorded on the UVO side,
and the codai side is **not wired into any gate, changelog, tracker or the ADR index**.

---

## 1. What the UVO docs CLAIM codai must provide (each claim + path:line)

| # | CLAIM (UVO doc) | path:line | Status |
|---|---|---|---|
| C1 | Build `packages/uvo-core/` — the value object, asset registry, canonical serialisation, ontology (`@codai/uvo-core`, deps `zod` + `@codai/crypto`) | `docs/03-codwen-integration.md:27`, `research/codai-inventory.md:350` | CLAIMED |
| C2 | Build `packages/uvo-ledger/` — asset-agnostic double-entry ledger (generalise `pay-ledger`), multi-asset lots, settlement/clearing/netting | `docs/03-codwen-integration.md:28`, `research/codai-inventory.md:351` | CLAIMED |
| C3 | Build `packages/uvo-identity/` — participant identity ↔ `Principal`, external org onboarding, algorithm registry (UVO-A09) | `docs/03-codwen-integration.md:29`, `research/codai-inventory.md:352` | CLAIMED |
| C4 | Add `packages/db/src/schema/uvo.ts` + `queries/uvo.ts` — `uvo_*` tables, hash-chained entries | `docs/03-codwen-integration.md:30-31`, ADR `0016` impl. map | CLAIMED |
| C5 | Add `apps/gateway/src/routes/uvo.ts` + `uvo-meter.ts` — `/v1/uvo/*`, project `usage_events` into one UVO position | `docs/03-codwen-integration.md:32`, ADR `0016` impl. map | CLAIMED |
| C6 | Land the architecture ADR on codai main | `docs/03-codwen-integration.md:4`, `docs/03-codwen-integration.md:73-74` | CLAIMED |
| C7 | "Codwen adopting UVO is documented, not built: ADR `0016` exists … **No `packages/uvo-*` code exists**" | `docs/03-codwen-integration.md:73-74` | CLAIMED (now FALSE) |
| C8 | "No `packages/uvo-*` code in codai … deliberately NOT landed" | `cross-repo-docs/LANDING-MANIFEST.md:29` | CLAIMED (now FALSE) |
| C9 | New code passes the `gate:*` suite; registries are closed enums with a version field; floats rejected at the boundary; every mutation via `Principal` | ADR `0016` "Rules this programme must respect"; `docs/03-codwen-integration.md` "Boundaries" | CLAIMED |

The reuse-as-is list (what UVO expects to *consume*, not build) is in `research/codai-inventory.md`
§"Reuse as-is" and ADR `0016` Decision 3 (VERIFIED, read).

Note: `research/codai-inventory.md:350` calls the canonical encoding **"RFC 8785 JCS"**. The UVO
standard and the codai verifier both use **deterministic CBOR (RFC 8949 §4.2.1)** —
`packages/uvo-verifier/src/cbor.ts` and `src/verify.ts` (VERIFIED). The inventory line is wrong.

---

## 2. What codai ACTUALLY has today (path:line)

### 2a. The two claims that are already true

| Claim | Reality | Evidence |
|---|---|---|
| C6 (ADR landed) | **SATISFIED** — `docs/decisions/0016-uvo-adoption.md` present on `main`, and its body already carries the 2026-12-11 "sixteen-kinds" paragraph, so it is the re-landed revision. | file exists; `LANDING-MANIFEST.md` "codai main `485d8e493ec2`" | 
| The reuse surfaces UVO relies on | **SATISFIED** — all exist (see table 2b). | — |

### 2b. Reuse surfaces UVO expects to consume — all VERIFIED present

| Surface the UVO docs name | codai path:line |
|---|---|
| Double-entry, **hash-chained** ledger | `packages/pay-ledger/src/ledger.ts:10-11` (`entryHash = sha256(prevHash‖row)`, `verifyChain()`), `:68` (`canonicalEntry`) |
| Money = bigint micro-USDC, **floats rejected** | `packages/pay-ledger/src/money.ts:2-3`, `:11` (`parseUsd`) |
| Financial mandates + deny-by-default policy | `packages/policy-engine/src/types.ts`, `src/evaluate.ts` (package present) |
| Agent-Pay hub (x402 facilitator, receipts, HITL) | `apps/agent-pay/src/hub/server.ts`, `src/hub/state.ts`, `src/hub/funding.ts` (present) |
| EUR prepaid ledger | `packages/db/src/schema/growth.ts:78` (`walletLedger`), `:96` (`delta_micro_eur`) |
| Per-request metering + cost | `packages/db/src/schema/usage.ts:26` (`usageEvents`), `:54` (`cost_micro_usd`) |
| Super-admin-only external push pattern | `apps/gateway/src/routes/standard.ts:21` (`standardRoute`), `:59-65` (`isSuperAdmin`), `:68-70` (`POST /standard/push`) |
| Capability/authority model (closed enum, deny-by-default) | `packages/common/src/agent-capability.ts:20` (`CAPABILITIES`), `:40` (`spend.commit`); trust root `packages/agent-core/spec/agent-capabilities.json` (exists) |
| Drizzle schema per domain | `packages/db/src/schema/{agent-pay,usage,standard,billing,growth}.ts` (all present) |

### 2c. The delivered slice the UVO docs do NOT know about

| Fact | Evidence |
|---|---|
| `packages/uvo-verifier/` exists — a **read-only** UVO transaction verifier (strict canonical CBOR + recompute `sha256(canonical(transaction))`, INV-07; no ledger, no identity, no settlement). | `packages/uvo-verifier/package.json:2` (`@codai/uvo-verifier`); `README.md`; `src/verify.ts` |
| It runs against **vendored** frozen vectors and depends only on `node:crypto`. | `test-vectors/README.md:9-14` (SHAs + source revision) |
| It is committed on `main`, one atomic commit, no follow-up records. | `git log --oneline -1 -- packages/uvo-verifier` → `909254d008 feat(uvo-verifier): add read-only UVO transaction verifier` |
| It has real tests, incl. a single-byte-mutation refusal test. | `src/verify.test.ts:26,46,64,82` (`describe/it` names) |

### 2d. Gaps on the codai side (VERIFIED absences / partials)

| Gap | Evidence |
|---|---|
| **No** `packages/uvo-core`, `uvo-ledger`, `uvo-identity` (C1–C3 unmet). | only `uvo-verifier` matches `*uvo*` under `packages/` (dir listing) |
| **No** `packages/db/src/schema/uvo.ts` / `queries/uvo.ts` (C4 unmet). | schema dir listing has no `uvo.ts` |
| **No** `apps/gateway/src/routes/uvo.ts` / `uvo-meter.ts`, no `/v1/uvo/*` (C5 unmet). | none of the 12 `\buvo\b` files is under `apps/` |
| **No** `apps/uvo/`. | app dir listing |
| **No** UVO facet in the standard declaration. | `codwen.standard.json` → `"facets": {}` |
| **The verifier is not wired into any gate.** | `rg -i "uvo" scripts/ci package.json .github → 0 hits` |
| **No CHANGELOG / tracker / status entry for the slice.** | `rg -i "uvo" CHANGELOG.md docs/*.csv docs/*.md → 0 hits` (only the ADR matches, under `docs/decisions/`) |
| **The ADR index does not list 0015 or 0016.** | `docs/decisions/README.md` ends at ADR 0014; `rg "0015\|0016" docs/decisions/README.md → 0 hits` |
| **Vendored vectors are stale and incomplete.** | codai vendored 2 files (`encoding.json`, `rejections.json`) at UVO rev `a39b97a`; UVO now has **3** (`conformance/vectors/encoding-bodies.json` added) and head is `67688af` — `test-vectors/README.md:9-14` vs `rg --files conformance/vectors` |
| **No codai-side integration note** (HIDE and standard each got `docs/integrations/uvo.md`; codai has no `docs/integrations/` dir at all). | `Test-Path docs/integrations → False` |
| **No ADR mentions UVO except 0016.** ADRs 0008–0011 (agent-pay mandates/ledger) are the natural bridge but never name UVO. | `rg -i "\buvo\b" docs/decisions` → only `0016-uvo-adoption.md` |
| **No bridge from `uvo-authority` to codai's capability model.** `packages/common` has no UVO reference. | repo-wide `\buvo\b` file list excludes `packages/common` |

---

## 3. Files to CREATE or EDIT in `E:\gh\codai` (each with a one-line purpose)

Ordered by value. Items **G-1..G-4 are ground-truth fixes** (the repo is currently inconsistent with
its own reality); **G-5..G-8 are the documentation the adoptability question asks for**; **G-9..G-12
are the (later, owner-gated) implementation programme** and must NOT be started without approval —
ADR `0016` Decision 2 says the code is a separate programme.

| id | Path | Action | Purpose (one line) |
|---|---|---|---|
| G-1 | `packages/uvo-verifier/test-vectors/encoding-bodies.json` (+ update `test-vectors/README.md:9-14`) | EDIT (add file + hashes) | Re-sync the frozen corpus to UVO head so the tests stop pinning a stale spec (add the missing third vector file, update revision + SHA-256). |
| G-2 | `package.json` (new `gate:uvo-vectors`) + `scripts/ci/check-uvo-vectors.mjs` | ADD | A gate that recomputes the SHA-256 of `test-vectors/*.json` against a pinned manifest, so the vendored vectors can never silently drift. |
| G-3 | `docs/decisions/README.md` | EDIT | Add the missing ADR 0015 and 0016 rows to the index (the UVO ADR is currently invisible to the index). |
| G-4 | `CHANGELOG.md` | EDIT | Record the `uvo-verifier` slice that already shipped (the repo has no changelog entry for it). |
| G-5 | `docs/status/2026-12-11-uvo-verifier-slice.md` | ADD | A dated status record of the first non-UVO consumer: what it verifies, what it does NOT, vectors revision, how to run it. |
| G-6 | `docs/decisions/0017-uvo-first-slice-is-verification-only.md` | ADD | The decision that the delivered first slice is a read-only verifier (not the ledger), and the boundary (no custody, no signature verification — HIDE's job). |
| G-7 | `docs/integrations/uvo.md` (create the `docs/integrations/` dir) | ADD | The codai-side integration note, mirroring HIDE's and standard's `docs/integrations/uvo.md`: codai's boundary + the reuse surfaces + the elided gaps, with file:line. |
| G-8 | repo tracker (the canonical CSV + `*.ledger.jsonl` behind `gate:tracker`, `package.json:32-38`) | EDIT | Register a UVO tracker row so the slice is visible to `gate:tracker` / `gate:tracker-union`. |
| G-9 | `packages/uvo-core/` | ADD *(owner-gated)* | The UVO value object + asset registry + CBOR canonical serialisation (C1). |
| G-10 | `packages/db/src/schema/uvo.ts` + `packages/db/src/queries/uvo.ts` | ADD *(owner-gated)* | The `uvo_*` tables (hash-chained entries, idempotent `dedupe_key`) (C4). |
| G-11 | `packages/uvo-ledger/`, `packages/uvo-identity/` | ADD *(owner-gated)* | Asset-agnostic ledger + participant/algorithm registry (C2, C3). |
| G-12 | `apps/gateway/src/routes/uvo.ts` + `uvo-meter.ts` (+ mount in `apps/gateway/src/server.ts`) | ADD *(owner-gated)* | `/v1/uvo/*` and the usage→position projection that reconciles the three ledgers (C5). |
| G-13 | `codwen.standard.json` | EDIT *(owner-gated; needs a facet in `E:\gh\standard`)* | Declare the UVO facet/profile (or document that none is needed) — currently `"facets": {}`. |

**Corrections owed to the UVO repo (not codai, but required for the docs to be true):**
`docs/03-codwen-integration.md:73-74` and `cross-repo-docs/LANDING-MANIFEST.md:29` must stop saying
"No `packages/uvo-*` code exists"; `research/codai-inventory.md:350` must stop calling the canonical
form "RFC 8785 JCS" (it is deterministic CBOR); add a row for the verifier slice to the manifest.

---

## 4. Concrete acceptance check for each file

| id | Acceptance check (command / query / test) |
|---|---|
| G-1 | `pnpm --filter @codai/uvo-verifier test` passes; and the three `test-vectors/*.json` SHA-256 match the corresponding `E:\gh\uvo\conformance\vectors\*.json`. Mutation: flip one byte in `test-vectors/encoding.json` → the suite fails. |
| G-2 | `pnpm run gate:uvo-vectors` exits 0 with the pinned hashes; change a vector byte → exits non-zero. |
| G-3 | `rg -n "0016-uvo-adoption" docs/decisions/README.md` returns the row; `rg -n "0015" docs/decisions/README.md` returns its row. |
| G-4 | `rg -n -i "uvo-verifier" CHANGELOG.md` returns an entry. |
| G-5 | The file exists and `git rev-parse origin/main:docs/status/2026-12-11-uvo-verifier-slice.md` resolves after landing; `pnpm run gate:tracker` exits 0. |
| G-6 | `rg -n "0017" docs/decisions/README.md` returns the row; ADR body cites `packages/uvo-verifier`. |
| G-7 | The file exists; every claim in it carries a `path:line`; `git rev-parse origin/main:docs/integrations/uvo.md` resolves. |
| G-8 | `pnpm run gate:tracker` and `gate:tracker-union` exit 0 and the UVO row is in the generated view. |
| G-9..G-12 | `pnpm typecheck` and `pnpm --filter @codai/<pkg> test` green; `pnpm db:generate` emits a migration containing the `uvo_*` tables; `gate:tenant` (org scoping) and `gate:tokens` green; a live `curl /v1/uvo/value` answers through the new revision. |
| G-13 | `node E:\gh\standard\bin\codwen.mjs check --root E:\gh\codai` exits 0 with the facet active. |

**The single most decisive check for the whole question** — is codai "UVO-adoptable" today? Run
`rg -n -i "uvo" E:\gh\codai` and count: it returns **12 files, all inside `packages/uvo-verifier/`
plus the ADR**. Adoptability is therefore **partial**: the *verify* half of the standard is consumed;
the *value/ledger/settlement* half (C1–C5) is not built and not authorised.

---

## 5. Fix plan / next step

1. **Now (ground-truth, no new scope):** G-1..G-4 — re-sync the vectors, add `gate:uvo-vectors`, add
   the 0015/0016 rows to the ADR index, add the CHANGELOG entry.
2. **Now (documentation the question asks for):** G-5..G-8 — a status doc, a slice ADR, a
   `docs/integrations/uvo.md`, and a tracker row.
3. **Then:** correct the three stale claims in the UVO repo (03-codwen-integration.md, LANDING-MANIFEST,
   codai-inventory) so the two repos agree on what exists.
4. **Owner-gated (do not start):** G-9..G-13 — the `packages/uvo-*` / schema / gateway programme that
   ADR `0016` Decision 2 reserves for a separate approval.

Every codai edit lands through a **leased slot + `agentq publish` / `agentq land`** (the shared clone
refuses a raw commit): `LANDING-MANIFEST.md` and ADR `0016` "Rules" both say so, and the ADR was
itself landed that way (`485d8e493ec2`).
