# codai inventory — integration surface for the UVO protocol

**Question:** everything in the monorepo `E:\gh\codai` (Codwen: AI compute + inference platform) that a new independent
protocol "UVO" (a universal value/economy protocol Codwen would adopt as its first ecosystem) would need to integrate
with — compute credits, metering/usage, agent budgets, billing, spend caps, auth/identity, the public API, and the
"Codwen Standard".

**Method:** read-only (`rg` + `read_file`); nothing inside `E:\gh\codai` was created, edited or deleted. Report written
outside the shared clone. Every claim is tagged **VERIFIED** (I read/ran it) or **EXPECTED** (inferred). Line numbers
are from the files as read on 2026-12-07; where a symbol sits inside a long file the reference is the symbol, not a
guaranteed exact line.

**Headline:** codai is far past the README. It is a ~32-app / ~45-package platform (1.25 M source lines) that **already**
ships a metered-inference economy, a micro-EUR prepaid wallet, Stripe billing, and a full **testnet "Agent Pay" value
layer** (x402, signed mandates, a hash-chained double-entry ledger, signed receipts, an MCP server). **UVO does not
exist here** (`\bUVO\b` → 0 matches in the whole repo, VERIFIED). What exists is a set of primitives UVO can adopt and
generalise; what is missing is exactly the neutral, custody-free, cross-party, multi-asset **settlement** layer UVO is.

---

## 1. What codai IS + app/package inventory

**VERIFIED** — `README.md:1-60` describes Codwen as a *single-tenant* "personal AI command center": one model name
(`kodwen`) backed by Google Vertex (Anthropic Claude) and Azure AI Foundry, plus a console for the GCP/Azure resources.
The README is **stale** (it lists only `web/gateway/mgmt` apps and 9 packages). The real tree is an order of magnitude
larger: `docs/business/INVENTAR-MODULE.md:1-12` records **32 apps / 45 packages / 1,249,845 source lines** (no tests),
generated from an inventory pipeline ("live 27 · construit 4 · parțial 1").

**Root manifests (VERIFIED):** `package.json` (`name: codai`, private, `packageManager: pnpm@12.9.1`, `engines.node >=24`);
`pnpm-workspace.yaml` workspaces = `apps/*`, `packages/*`, `brand`, `bench/swe`, `integrations/*`, with a large pnpm
**catalog** and `minimumReleaseAge: 1440` supply-chain quarantine.

### Apps (VERIFIED via `apps/*/package.json` existence + names)
| App | Package name | Purpose (from manifest/read) |
|---|---|---|
| `gateway` | `@codai/gateway` | Hono on Cloud Run — the OpenAI-compatible inference API (`ai.codai.ro`). Largest route surface. |
| `web` | `@codai/web` | Next.js 16 console + marketing (`codai.ro`). |
| `hub` | `@codai/hub` | Next.js dashboard/console (`hub.codai.ro` / `hub.codwen.com`); `/ops/*` panels. |
| `mgmt` | `@codai/mgmt` | Hono management API (`api.codai.ro`). |
| `auth` | `@codai/auth-service` | First-party **OIDC IdP** (`oidc-provider`) + passkeys/TOTP (`auth.codai.ro`). |
| `pay` | `@codai/pay` | Stripe Checkout / billing UI (`pay.codai.ro`). |
| `agent-pay` | `@codai/agent-pay` | **x402 agent-payments hub + facilitator + dashboard + MCP server** (port 3010). |
| `resolve` | `@codai/resolve` | Autonomous bug-fix jobs ("no fix, no fee"). |
| `sandbox` / `sandboxd` | | gVisor sandboxes (`/v1/sandboxes`); Cloud Run + GKE. |
| `swe-exec-runner` | | SWE harness/verifier runner. |
| `benchmarks-worker` | | Cloud Run benchmark job. |
| `connectors`, `egress`, `crawler`, `search`, `relay`, `jobs`, `personas` | | Research/egress/search/relay/worker/persona services. |
| `desktop`, `mobile-agent`, `browser-ext`, `vscode-ext` | | Client surfaces (Tauri desktop, phone agent, MV3, VS Code). |
| `docs`, `studio-*` | | Docs site + Studio render/publish/sign services. |

### Packages (VERIFIED via `packages/*/package.json`; the economy/identity ones are the UVO-relevant set)
| Package | Purpose |
|---|---|
| `db` | Drizzle schema + queries; **the SSOT for every table below**. |
| `common` | constants, errors, logger, env, **`agent-capability.ts`**, `task-class`. |
| `providers` | AI adapters + **router registry + pricing** (`registry.ts`, `pricing.ts`, `public-catalog.ts`). |
| `billing` | Stripe billing, **wallet**, catalog, entitlements, agent-seats, fiscal-bridge. |
| `tasks` | Outcome-billing **task vocabulary** (Stripe meter `task_succeeded`). |
| `agent-wallet` | x402 EVM wallet + **isolated signer**; depends on `pay-ledger`, `policy-engine`, `crypto`, `viem`. |
| `pay-ledger` | **Double-entry, append-only, hash-chained ledger** engine (`ledger.ts`) + micro-USDC money (`money.ts`). |
| `pay-receipts` | Signed (Ed25519) payment receipts. |
| `policy-engine` | **Financial mandates** + pure policy evaluation (deny-by-default). |
| `x402-kit` | Wraps official `@x402/*` v2 (server/client/merchants/agent-client). |
| `signed-manifest` | DSSE + JCS + ECDSA P-256 signed platform manifests. |
| `sdk` | **`kodwen-sdk`** (TS, v0.125.0). |
| `sdk-python` | **`codwen-sdk`** (Python, v0.123.0). |
| `crypto` | AES-256-GCM envelope encryption (GCP KMS), hashing. |
| `agent-core` | **Capability spec root** (`spec/agent-capabilities.json`, `spec/tools-*.json`, `spec/os-gate.json`) + signed capability manifest. |
| `agent-headless`, `agent-kit`, `agent-host-protocol`, `live-agent`, `persona-agent` | Agent runtime/host surfaces. |
| `vm-providers`, `scheduler`, `triggers`, `webhooks`, `store-adapters`, `vault` | Compute/provisioning/events/secrets. |
| `i18n`, `ui`, `themes-catalog`, `verify`, `security-audit`, `release-sdk`, `cost-connectors`, `compression`, `quantum`, `predict-core`, `creative-core`, `compositor`, `memory`, `persona-core`, `rules-core`, `transcripts-core`, `web-extract`, `onnx-embed`, `devcontainer`, `devsync`, `cards*`, `swe-harness` | Supporting domains. |

---

## 2. Compute metering & usage

**Unit measured = tokens** (prompt / completion / cached-read / cache-write), priced to a **cost in micro-USD**, then
re-priced to the wallet in **micro-EUR**. GPU/VM and sandbox time are metered separately, in **minutes/hours** (see §3).

### The table — `usage_events`
`packages/db/src/schema/usage.ts` (`export const usageEvents = pgTable('usage_events', …)`, VERIFIED):
- One row per `/v1/chat/completions` (and similar) request. Columns include `userId`, `apiKeyId`, `requestedModel`,
  `providerId`, `upstreamModel`, `status`, `streamed`, **`promptTokens` / `completionTokens` / `totalTokens`**,
  `cachedReadTokens`, `cacheWriteTokens`, **`costMicroUsd`** (`bigint`, 1e-6 USD), `latencyMs`, `ttfbMs`,
  `firstContentMs`, `purpose`, `client`, `keySource`, `sessionId`, `derivedSessionKey`, `onBehalfOfUserId`,
  `parentEventId` + `depth` (sub-agent calls), **`isTaskStart`** (billing unit), `outcome`, `judgeSelected`,
  `orgId` (via key), etc. (all VERIFIED).
- **`isTaskStart` is a COUNT, not a flag** (0 = continuation, 1 = new user turn, >1 = long-session renewal) — task-cap
  enforcement SUMs it (`usage.ts`, inline doc, VERIFIED).
- Retention: 30 days metadata (7 days for `lastUserMessageTruncated`), rotated by an mgmt cron (VERIFIED, header comment).
- Indexes: `usage_events_user_time_idx`, `..._key_time_idx`, `..._provider_time_idx`, `..._session_idx`, etc.; a
  covering index `(user_id, started_at) INCLUDE (cost_micro_usd, is_task_start)` is hand-written in migration 0218
  (VERIFIED, comment).
- `purpose` (migration 0238) is a wave-1 rollout: `apps/gateway/src/purpose.ts` defines
  `PURPOSES = ['customer','internal','eval','smoke','gate','test']`, default `customer`, never NULL. (VERIFIED)

### Where it is WRITTEN and READ
- **Write path:** `apps/gateway/src/usage.ts` — `recordUsage(...)` (fire-and-forget after the upstream call),
  `UsageWrite` interface carries all the columns; it caches the computed `costMicroUsd` and calls `chargeWalletForTurn`
  from `./wallet` (VERIFIED). Cost is computed from `packages/providers/src/pricing.ts` (`costMicroUsd`, `PRICES`
  cents-per-million table, VERIFIED) and re-priced to EUR via `walletPriceMicroEur` / `codai1WalletRates` (VERIFIED,
  imported in `usage.ts:1-20`).
- **Read path:** rollups/quotas in `@codai/db` (`usage_events` sums by user/key/day), the console, `route usage-self`
  (`apps/gateway/src/routes/usage-self.ts`), and cost/budget admission (below).

### Budget / spend-cap admission primitives (all VERIFIED)
- `packages/db/src/schema/budget-reservations.ts` — `budgetReservations`: short-lived reservations that close the
  daily-budget TOCTOU race (`est_micro_usd`, `day`, TTL self-heal; admission order `(created_at, id)` for fail-closed
  serialization).
- `packages/db/src/schema/spend-resets.ts` — `spendResets`: append-only window resets (`day|month|both`) so an admin can
  grant a fresh allowance mid-period without mutating history.
- Gateway budget gates: `apps/gateway/src/compute-budget.ts`, `harness-budget.ts`, `stream-open-budget.ts`,
  `project-budget.ts`, `upstream-pause-budget.ts`, `codai-max-usage.ts`, `usage-invariant.ts`, `rate-limit-usage.ts`,
  `tool-billing.ts` (VERIFIED as files; contents not all read).

---

## 3. Credits / wallet / billing / spend caps

There are **three overlapping ledgers** (a reconciliation is the explicit subject of ADR `2026-09-21-outcome-billing.md`):

| Ledger | Table | Unit | Status |
|---|---|---|---|
| Legacy task credits | `credit_ledger` (`packages/db/src/schema/billing.ts:27`) | integer tasks | **being retired** — packs migrate to EUR. |
| EUR wallet | `wallet_ledger` (`packages/db/src/schema/growth.ts:78`) | micro-EUR bigint | **THE prepaid ledger** (ADR-09-21 §4). |
| Metered Stripe | `billing_trust` (`billing.ts`) | tasks / tokens | metered overage only. |

### Credits / wallet (VERIFIED)
- `wallet_ledger` (`growth.ts:32-120`): append-only; `delta_micro_eur` (+grant/−charge), a rich `source` enum
  (`welcome_grant`, `referral_*`, `purchase`, `usage_charge`, `auto_topup`, `task_success_charge`, `compute_charge`,
  `sandbox_charge`, `org_transfer`, `org_pool_grant`, `task_free_grant`, …), per-grant `expires_at` + `lot_id` (FIFO by
  expiry), `dedupe_key` unique. **`org_id` non-NULL = an ORG wallet** (AL-206) — personal and org balances never alias.
  So there IS a concept of a **credit a user (and an org) holds**, denominated micro-EUR.
- `credit_ledger` (`billing.ts:27`): sources `pack_purchase`, `task_consumption`, `admin_grant/revoke`, `refund`,
  `migrated_to_wallet`.
- `billing_trust` (`billing.ts`): cadence `daily|weekly|monthly`, `payg_mode` `per_task|per_token`, per-token accrual
  watermarks reported to the Stripe meter idempotently.
- `credit_packs` + `pricing_config` (`billing.ts`): admin-managed sellable packs and per-app PAYG rates
  (`per_task_eur_cents` default 120; per-M-token input/cached/output default 700/70/3500 cents).

### Billing code paths (VERIFIED)
- `packages/billing/src/wallet.ts` — `autoTopupIfNeeded` + `topupCreditsForPaymentIntent`: **opt-in off-session Stripe
  PaymentIntent** auto top-up (defaults in `catalog.ts`), idempotency key per top-up window, in-flight guard, SEPA
  `processing` handling; **fire-and-forget safe on the gateway hot path**.
- `packages/billing/package.json` exports: `.` `./stripe` `./catalog` `./agent-seats` `./checkout` `./webhooks`
  `./fiscal-bridge` `./wallet` `./portal` `./entitlements` `./store` (`store/memory`, `store/db`).
- `apps/pay` (Next.js, `@stripe/react-stripe-js`) is the Stripe Checkout UI; `apps/web/app/api/webhooks/stripe/route.ts`
  is the webhook entry (referenced by ADR 2026-12-03).
- Wallet **rates**: `WALLET_MARKUP` (upstream × FX × 1.45), `ENTERPRISE_USAGE_MARKUP`, `EU_ONLY_RATE_MULTIPLIER`,
  `OVERAGE_PER_TASK_EUR` (=1.20), welcome credit €3/90-day, wallet packs 5/10/20/50(+5 %)/100(+10 %) EUR
  (`packages/billing/src/catalog.ts`, prices VERIFIED from `INVENTAR-MODULE.md:40-60`).
- **Compute/VM metering:** `packages/vm-providers/src/pricing.ts` — `0.01 EUR / vCPU-hour`, `0.005 EUR / GB-hour`
  (VERIFIED via inventory). Sandbox: `packages/db/src/queries/sandbox-billing.ts` — `0.10 EUR/exec-hour`, 10 h free/mo,
  10-minute debit buckets (VERIFIED via inventory + `growth.ts` `compute_charge`/`sandbox_charge` sources).
- **Payments scope:** card / Apple Pay / Google Pay / Link / SEPA; **stablecoin** behind `@x402/*` (phase 1, testnet);
  "task credits" naming is deliberate (Stripe Billing Credits ToS — never "stored value"). (ADR 2026-09-21 §6/§8,
  VERIFIED)

### Agent Pay — the closest existing thing to UVO (all VERIFIED)
- ADRs `0008`–`0011` (`docs/decisions/`): V0 mandates → V1 hardening → V2 productionize → V3 durability/operator.
- `apps/agent-pay` + `@codai/policy-engine`, `@codai/agent-wallet`, `@codai/x402-kit`, `@codai/pay-ledger`,
  `@codai/pay-receipts`.
- **Mandate** = "power of attorney for software": versioned, immutable (`policy-engine/src/types.ts`); fields
  `principal`, `agentId`, `scope ∈ {api,compute,data,other}`, `maxPerTransactionMicro`, `maxPerDayMicro`,
  `askApprovalAboveMicro`, `denylist`, `expiresAt`, `token ∈ {USDC,EURC}`. Policy engine is a **pure function**,
  deny-by-default; daily spend is computed **from the ledger, not a counter**.
- **Ledger** = double-entry, append-only, hash-chained (`pay-ledger/src/ledger.ts`: `entryHash = sha256(prevHash ||
  canonical row)`, `verifyChain()`, `DuplicatePostingError`, `UnbalancedPostingError`); **money = bigint micro-USDC**
  (`money.ts`, USDC 6 decimals, floats rejected).
- **DB tables** (`schema/agent-pay.ts`): `ap_agents`, `ap_mandates`, `ap_intents`, `ap_policy_decisions` (allow AND
  deny logged), `ap_ledger_accounts`, `ap_ledger_entries` (hash-chained), `ap_receipts` (JSON + signature + tx hash),
  `ap_approvals` (HITL), `ap_keys` (SHA-256-hashed control-plane keys `apk_…`, scopes `read|spend`), `ap_webhooks`,
  `ap_control_audit`.
- **Regulatory line (explicit, ADR-0008):** Base Sepolia **testnet USDC only**; no mainnet, no custody, no fiat
  on/off-ramp, no real value — to stay outside MiCA CASP / PSD2. Any real-funds move needs a new ADR + legal review.
- **MCP server** `apps/agent-pay/src/mcp/server.ts`: thin authenticated agent client over the hub (`x-agent-pay-key`,
  30 s timeout) — no policy in the MCP layer.
- **Business framing:** `docs/business/research/R12-agent-infra-payments.md` — non-custodial mandate engine, x402 via
  CDP, closed wallet; recommends a ~1 % software fee on GMV; explicitly notes Codwen **cannot hold user funds without an
  EMI/IP licence** (VERIFIED).

### Spend caps today
Per-key `budgetEurPerDay` / `budgetEurPerMonth` + tier `tasksPerDay` / `tasksPerMonth` + `limitsExempt`
(`api-keys.ts` + `apps/gateway/src/auth.ts`); per-user account-scoped sliding-window rate limits (Upstash); agent
mandate caps (agent-pay). Super-admin is unlimited (`auth.ts` `applySuperAdmin`, VERIFIED).

---

## 4. Agent identity & authorization

Three distinct identity planes (all VERIFIED):

1. **Human users** — `users` table; console auth = Auth.js v5 (`@codai/auth` package; `next-auth` +
   `@auth/drizzle-adapter`); **first-party OIDC IdP** in `apps/auth` (`@codai/auth-service`, `oidc-provider` v9 + jose),
   issuing for `auth.codai.ro` / `auth.codwen.com`; passkeys/TOTP/recovery (`schema/auth-idp.ts`:
   `webauthnCredentialts`, `webauthnChallenges`, `totpSecrets`, `mfaRecoveryCodes`, `mfaApprovers`), device flow, native
   session keys.
2. **API keys** — `api_keys` (`schema/api-keys.ts`): SHA-256 hash stored, display `codai_XXXX…` prefix, `kind ∈
   {device,user,app,service}`, per-key `allowed_models`, `budgetEurPerDay/Month`, `routerPreference`,
   `guardrailMode`, `scopes` (`vault.read`…), `environmentId` (env-scoped key restricted by `envScopedKeyAllows` in
   `apps/gateway/src/auth.ts`), `orgId` (bill-to), rotation grace, expiry/pause. The gateway resolves a Bearer key to a
   `Principal` with a 60 s cache (`apps/gateway/src/auth.ts:1-30`).
3. **AI agents** —
   - `ap_agents` + `ap_keys` for Agent Pay (principal-scoped, `read|spend` scopes).
   - **Agent capability tiers** (`packages/common/src/agent-capability.ts`, ADR `2026-11-29-agent-capability-tiers.md`):
     a closed **24-capability** enum (`selftest, repo.read/write, secrets.read, shell.exec, host.sysops, network.scan,
     cloud.admin, deploy.release, credential.rotate, act.as, spend.commit, publish.external, device.control,
     subagent.spawn`, …) and a **role ladder** `anonymous < registered < beta-user < owner < unleashed-owner`,
     **deny-by-default**, enforced at the gateway pre-dispatch (`apps/gateway/src/tool-exec.ts`,
     `capability-gate.ts`). The trust root is `packages/agent-core/spec/agent-capabilities.json`.
   - **Signed capability manifest** (ADR `2026-11-30-signed-capability-manifest.md`,
     `packages/agent-core/src/capability-manifest.ts`): Ed25519 (local or KMS), fail-closed verify — but the KMS key is
     **not provisioned** and the gateway call site is **not wired yet** (VERIFIED from the ADR's own status table).
   - `CAPABILITY_LIMITS` + `evaluateCapLimit()` = a per-capability ceiling whose observed-usage store is **not wired**
     (VERIFIED, ADR §I11).

The **Principal** is the single request-time identity object every gateway route sees; it carries `userId`, `role`,
`allowedModels`, `budget*`, `rate*`, `maxRoutingTier`, `environmentId`, `orgId`, etc.

---

## 5. Public API + SDK surface an external protocol would call

### Hostnames / services (VERIFIED from README + ADRs)
`codai.ro` (console), `api.codai.ro` (mgmt Hono), **`ai.codai.ro`** (inference gateway Hono), `auth.codai.ro` /
`auth.codwen.com` (IdP), `hub.codai.ro` / `hub.codwen.com` (dashboard), `pay.codai.ro` (Stripe billing). Rebrand to
`codwen.com` is mid-flight (`docs/decisions/0012/0013/0014`, ADR 2026-12-03).

### Inference endpoints (VERIFIED, `apps/docs/openapi/en/gateway.yaml`)
`/v1/chat/completions`, `/v1/messages` (Anthropic), `/v1/responses`, `/v1/embeddings`, `/v1/images/generations`,
`/v1/audio/music`, `/v1/videos(+/{id})`, `/v1/assets(+…/quota|search|ingest)`, a very large **`/v1/studio/*`** surface
(renders, creatives, brand-kits, productions, music-room, lyrics, edit-styles, media-ops…), plus `GET /v1/models` and
`GET /v1/public/models`. **Non-OpenAPI but mounted** (VERIFIED `apps/gateway/src/server.ts:419-533`): `/v1/agentq`,
`/v1/standard`, `/v1/agents`, `/v1/tasks` + `/v1/tasks/:id/confirm`, `/v1/receipt`, `/v1/task-receipt`, `/v1/billing`,
`/v1/referrals`, `/v1/projects`, `/v1/trackers`, `/v1/vault`, `/v1/sandboxes`, `/v1/environments`, `/v1/tools`,
`/v1/cards`, `/v1/research`, `/v1/schedules`, `/v1/devices`, `/v1/keys` (self), `/v1/usage` (self), and 30+ internal
`/internal/*` and `/agentq/*` routes (super-admin/service keys).

### Model catalog & routing (VERIFIED)
- `GET /v1/models` (`apps/gateway/src/routes/models.ts`) filters the catalog by the caller's per-key allowlist; a
  `WirePricing` block returns **both** upstream USD and **wallet EUR retail** per Mtok (`wallet_eur_per_mtok`).
- `GET /v1/public/models` (`apps/gateway/src/routes/public-models.ts`) is **unauthenticated**, curated, filtered by the
  LIVE registry (feeds codai.ro / docs / StudiAI). Fails open.
- Registry: `packages/providers/src/registry.ts` loads adapters from `ai_providers` + `model_aliases` rows, exposes
  aliases/chains, Claude-family rerouting, health probes; tiers `small|medium|large|frontier` (+ `vision`).

### SDKs (VERIFIED)
- **TS `kodwen-sdk`** (`packages/sdk/package.json`, v0.125.0, MIT, provenance; built with **tsdown**;
  `gen` runs `openapi-typescript` over `apps/docs/openapi/en/gateway.yaml` + `resolve.yaml`).
- **Python `codwen-sdk`** (`packages/sdk-python/pyproject.toml`, v0.123.0, hatchling, **zero-dependency stdlib urllib**;
  `from codai import Codai`; resource groups chat/agents/billing/vault/sessions/…; sync scripts
  `scripts/ops/sync-sdk-ts.mjs` / `sync-sdk-py.mjs`).
- Also `@codwen/agent-kit` (used by gateway) and a Copilot CLI SDK plan (`plan/feature-copilot-cli-sdk-2026-07.md`).

### Receipts & tasks (the "verified value" surface UVO would extend)
- `packages/tasks/src/index.ts` — **task vocabulary** for outcome billing: `TASK_OUTCOMES` (`pass|fail|error|
  unconfirmed|confirmed|cancelled|open`), `EVIDENCE_KINDS`, Stripe meter `task_succeeded`, and
  `isBillableOutcome(outcome, evidence)` (a task bills **only** with machine `exec_verdict`/`reexec` or explicit
  `user_confirmed`). Gateway routes `tasksRoute` + `taskReceiptRoute`.
- `apps/agent-pay` issues **Ed25519 signed receipts** (`ap_receipts`, `pay-receipts`) with `txHash` + `responseDigest`
  and a `verify-receipt.ts` demo.

---

## 6. Codwen Standard wiring in this repo

The Standard is an **external governance framework** (`@codwen/standard`, facet/profile/ratchet/ledger/fleet) that lives
**outside this repo** — `plan/codwen-compute-CANONICAL.md:44` says "Governance / verification `@codwen/standard` …
`E:\gh\standard`" (VERIFIED). codai only *consumes* it:

- **Declaration file:** `codwen.standard.json` at repo root (VERIFIED): `$schema
  https://standard.codwen.com/schema/codwen.standard.json`, `standard: ^1.2.0`, `profiles: [core, web, service]`,
  `surfaces: [web, service]`, plus `attestations` (a human-attested CI-gate budget and an ops-rollout review).
- **Gateway ingest:** `apps/gateway/src/routes/standard.ts` — `POST /v1/standard/push` (super-admin only) accepts a
  per-repo fleet verdict (`generatedAt` + `repos[]` with counts, `worstSeverity`, `failing[]`); replaces the set.
  Fed by `codwen fleet --push` on the operator machine.
- **DB:** `packages/db/src/schema/standard.ts` — `standardFleetVerdicts` (current, one row/repo) + `standardFleetHistory`
  (30-day trend). Queries: `packages/db/src/queries/standard.ts`, `standard-regressions.ts` (`ingestStandardPush`,
  regression detection). Migrations 0231/0232/0233.
- **Panel:** `apps/hub/app/(dash)/ops/standard/*` (dashboard) + a feeder component.
- **Related governance pieces:** `packages/signed-manifest` (DSSE/JCS/ECDSA), `apps/gateway/src/routes/agentq.ts`,
  the `gate:*` CI suite (149 gates named in `package.json`).

**Interpretation:** the Standard is the "policy + attestation + ratchet" layer UVO would *sit inside*; it is not the
value layer. UVO would need its own facet/profile registration in `@codwen/standard` (outside this repo) plus a consume
path here (mirroring `standard.ts`).

---

## 7. Explicit gaps — what codai does NOT have

Each gap is a **cited absence** (VERIFIED), not an opinion:

1. **No UVO / no universal value object / no value ontology.** `rg -i "\bUVO\b|universal value object|value protocol"`
   over the whole repo → **0 matches**. There is no asset-agnostic object type; money is hard-coded as micro-USD /
   micro-EUR / micro-USDC primitives per ledger, never an open `{asset, amount, contract}` value object.
2. **No neutral settlement layer / no custody / no mainnet.** ADR-0008's regulatory line is explicit: Agent Pay is
   **testnet-only, non-custodial, no fiat ramp**, precisely to stay outside MiCA/PSD2. So there is **no rail that can
   settle real value between independent parties today** — the exact thing a value protocol is. `R12` states Codwen
   cannot hold user funds without an EMI/IP licence (VERIFIED).
3. **No cross-party / cross-org settlement.** `wallet_ledger` can move EUR between a user and their **own org**
   (`org_transfer`), and `ap_ledger_entries` moves USDC inside one Agent-Pay hub — but there is no path to move value
   **between two independent principals that both trust the protocol** (no clearing, no netting, no dispute/escrow).
4. **No compute *market*** (buy/sell of GPU-seconds between parties). Compute is metered and billed *to Codwen* at fixed
   rates (`vm-providers/pricing.ts`, sandbox `0.10 EUR/h`); there is no order book, no provider onboarding, no bid/ask,
   no third-party supply. The independence programme (`plan/codwen-compute-CANONICAL.md`) has **no** compute-market
   workstream.
5. **No agent *wallet* in the economic sense.** `agent-wallet` = an EVM signer for x402 on testnet; an agent holds no
   spendable balance of its own beyond what a mandate lets it draw, and there is no per-agent funded account.
6. **No single "spend" authority across the three ledgers.** `usage_events.cost_micro_usd`, `wallet_ledger.delta_micro_eur`
   and `billing_trust` metered counters are **unreconciled** (the whole point of ADR 2026-09-21 §Context). A value
   protocol needs ONE authoritative balance/position.
7. **Capability limiting is partially unwired.** `CAPABILITY_LIMITS`/`evaluateCapLimit` have the pure policy but **no
   observed-usage counter store**; the signed capability manifest has the signer/verifier but **no gateway call site**
   and **no KMS key** (ADR 2026-11-30, VERIFIED). So "an agent's authority" is enforced for capabilities but not yet
   fully for budgets via that layer.
8. **No public, stable, third-party-facing value API.** The public surface is the inference API (`/v1/*`) and the
   **super-admin-only** `/v1/standard/push`. There is no anonymous/registered endpoint to register a provider, open a
   position, transfer value, or attest an exchange.
9. **No identity federation for *outside* parties.** `/v1/standard/push` is gated on `users.role === 'super_admin'`;
   API keys belong to a codai user/app. There is no way for an independent organisation to be a **first-class protocol
   participant** (no external tenant/issuer model).
10. **No cryptographic agility / algorithm registry.** `signed-manifest` (ECDSA P-256), `pay-receipts` (Ed25519),
    `capability-manifest` (Ed25519; `ec-p256-sha256` fallback) each pin their own algorithm with **no versioned
    algorithm registry** — UVO-A09 ("cryptography must be able to evolve") is a design goal with no home here.

---

## Integration seams for UVO

The primitives below are reused **as-is** (they already match the repo's conventions: source-exported private
`@codai/*` packages, Drizzle `uuid` PKs + `bigint` micro-money, hash-chained append-only ledgers, Hono routes on the
gateway). New work is **additive**: new packages under `packages/`, a new schema file, Hono routes on the gateway, and
a consume path for the Standard.

### Reuse as-is (no change)
- `packages/pay-ledger/src/ledger.ts` + `money.ts` — the double-entry hash-chained engine. UVO's settlement ledger is
  a **generalisation** of this (asset-agnostic instead of micro-USDC).
- `packages/policy-engine/src/{types,evaluate}.ts` — mandate/deny-by-default policy: the natural home for UVO "mandates
  for AI agents" (UVO-0009).
- `packages/agent-core/src/capability-manifest.ts` + `packages/signed-manifest` — signed-envelope plumbing (DSSE/JCS).
- `packages/crypto` (`sha256Hex`, envelope encryption), `packages/db` (`timestamps`, `sealedSecret`, snake_case).
- `apps/gateway/src/auth.ts` (Principal), `apps/gateway/src/routes/standard.ts` (super-admin ingest pattern),
  `packages/tasks/src/index.ts` (verified-outcome vocabulary), `apps/agent-pay/src/mcp/server.ts` (agent client shape).

### Files/packages to ADD (proposed paths, matching repo conventions)

| # | Proposed path | What it is | Convention to follow |
|---|---|---|---|
| 1 | `packages/uvo-core/` | The **UVO value object** (`{asset, amount, owner, policy, ...}`), asset registry, canonical **deterministic CBOR** serialisation (RFC 8949 §4.2.1 + UVO's §4.2.2 choices), the value ontology. | `@codai/uvo-core`, `private:true`, `type:module`, source-exported (`main`/`exports` → `./src/index.ts`), deps `zod` + `@codai/crypto`, `tsdown` only if a build is needed. |
| 2 | `packages/uvo-ledger/` | **Asset-agnostic** double-entry ledger (generalise `pay-ledger`), multi-asset lots, settlement/clearing/netting, dispute/escrow states. | Copy `pay-ledger` shape (`ledger.ts` + `money.ts` split); property tests with `fast-check` (already a catalog dep). |
| 3 | `packages/uvo-identity/` | **Participant identity**: DID/agent id ↔ codai `Principal`, external org onboarding, algorithm **registry** (UVO-A09), key-material adapter over `@codai/crypto`/`signed-manifest`. | `@codai/uvo-*`; pure + dependency-free like `agent-capability.ts`. |
| 4 | `packages/uvo-standard/` | The UVO spec bindings (UVO-0000…0011 family) + facet/profile definitions **emitted into** `@codwen/standard` (external repo) like `codwen.standard.json`. | Mirror `@codwen/standard` registration done by `E:\gh\standard`; consume here. |
| 5 | `packages/db/src/schema/uvo.ts` | Drizzle tables: `uvo_assets`, `uvo_accounts`, `uvo_ledger_entries` (hash-chained, like `ap_ledger_entries`), `uvo_positions`, `uvo_mandates`, `uvo_orders`, `uvo_settlements`, `uvo_algorithm_registry`. | `pgTable` + `uuid('id').defaultRandom().primaryKey()`, `bigint(...,{mode:'bigint'})` for amounts, `timestamps`, `sealedSecret()`; re-export from `schema/index.ts`; one domain file per convention (as `agent-pay.ts`). |
| 6 | `packages/db/src/queries/uvo.ts` | Query/ledger helpers (`postUvo`, `balanceUvo`, `settleUvo`, `ingestUvoPush`) mirroring `queries/standard.ts` + `growth.ts`. | snake_case, idempotent `dedupe_key` unique index. |
| 7 | `apps/gateway/src/routes/uvo.ts` | Hono route `/v1/uvo/*`: `POST /v1/uvo/value` (verify an object), `/v1/uvo/transfer`, `/v1/uvo/settle`, `/v1/uvo/mandate`, `/v1/uvo/receipt`, `/v1/uvo/agents`. Mounted as `app.route('/v1', uvoRoute)` in `server.ts` (add next to `standardRoute`). | Follow `standard.ts` (zod `parseBody`, `requirePrincipal`, `Errors.forbidden`); auth via existing `Principal` like every `/v1/*` route. |
| 8 | `apps/gateway/src/uvo-meter.ts` | Adapter that **projects** `usage_events` (tokens → micro-USD → UVO amount) and compute minutes into UVO positions/charges, so the three existing ledgers reconcile into ONE UVO position. | Reuse `packages/providers/src/pricing.ts` + `walletPriceMicroEur`; write through the ledger, not a counter (policy-engine precedent). |
| 9 | `apps/uvo/` | Optional dedicated hub (Hono + Next dashboard) for the protocol — facilitator + market + explorer, modelled on `apps/agent-pay`. | `@codai/uvo`, Hono + `@hono/node-server`, `tsdown` build, `deploy/cloud-run/uvo.service.yaml`. |
| 10 | `packages/sdk-*` additions | Public UVO client methods (`/v1/uvo/*`) generated into `packages/sdk` (TS) and `packages/sdk-python`. | `openapi-typescript` via `pnpm --filter @codai/sdk gen` against a new `apps/docs/openapi/en/uvo.yaml`; Python resource group under `packages/sdk-python/src/codai/resources/uvo.py`. |
| 11 | `docs/decisions/00XX-uvo-adoption.md` | The ADR (a "greenfield inside existing conventions" doc, exactly as `docs/agent-pay/00-inventory.md` did). | `docs/decisions/<id>-<slug>.md`, raise a tracker row; a clean-tree deploy per `deploy-clean.ps1`. |
| 12 | `.github` facts | Register UVO facets/profile in `@codwen/standard` (external `E:\gh\standard`) and add `codwen.uvodeclaration` to `codwen.standard.json`. | Mirror `codwen.standard.json`; `gate:standard`-style check. |

### Conventions the integrator MUST follow (VERIFIED from repo)
- **Package naming:** `@codai/<name>`, `private: true`, `type: module`, source-exported (no build for internal libs) —
  see `docs/agent-pay/00-inventory.md:9-20`. Public SDKs bump SemVer + `publishConfig.provenance`.
- **Deps:** always `catalog:` refs in `pnpm-workspace.yaml`; never a bare version. Respect `minimumReleaseAge: 1440`.
- **Build:** `tsdown` (not tsup) for anything that builds; Hono services run on Node 24.
- **DB:** Drizzle + PostgreSQL; `uuid().defaultRandom().primaryKey()` (NOT identity — codai convention, unlike the
  golden stack); `bigint(...,{mode:'bigint'})` micro-money; `timestamps`/`sealedSecret` from `_helpers.ts`; append-only
  + hash-chain for financial history; one schema file per domain, re-exported from `schema/index.ts`; migrations via
  `pnpm db:generate` (commit `.sql` + `_journal.json` + snapshot together).
- **Money at edges:** decimal strings / bigint; **floats rejected** (`pay-ledger/src/money.ts`).
- **Auth:** every mutation via the gateway `Principal` (`apps/gateway/src/auth.ts`); zod-validate the body
  (`parseBody`); operator-only routes gate on `users.role === 'super_admin'` (`standard.ts:isSuperAdmin`).
- **Registry:** algorithm/asset registries are **closed enums with a version field**, never free-form strings
  (`agent-capabilities.json` precedent).
- **Deploy:** every release builds from a **clean detached worktree** via `deploy-clean.ps1` (a PreToolUse hook blocks
  dirty-tree deploys); order = commit → push → deploy; migrations BEFORE the image.
- **Gates:** new code must run through the `gate:*` CI suite (`package.json`, ~149 gates) — at minimum
  `gate:tokens`, `gate:tracker*`, `gate:tenant` (org scoping), `gate:security`, `gate:knip`.

---

### Return summary
- **Artifact:** `E:\gh\uvo\research\codai-inventory.md` (this file).
- **3 most reusable surfaces:** (1) **`@codai/pay-ledger`** — double-entry, append-only, **hash-chained** ledger with
  micro-money + idempotency (generalisable to an asset-agnostic UVO settlement ledger); (2) **`@codai/policy-engine` +
  `agent-pay` mandates** — versioned financial mandates + deny-by-default pure policy + signed Ed25519 receipts (the
  literal "mandates for AI agents" UVO-0009 describes); (3) **`usage_events` + `@codai/providers` pricing + `wallet_ledger`**
  — a live, per-request **metering→cost→balance** pipeline (tokens & GPU/VM/sandbox minutes) that gives UVO a real
  metered unit of value on day one.
- **3 biggest gaps:** (1) **no settlement rail that can move real value between independent parties** — Agent Pay is
  testnet-only and non-custodial by ADR-0008, and no custody/licence exists; (2) **no UVO / no asset-agnostic value
  object or ontology** (0 matches in the repo) — three unreconciled ledgers (USD, EUR, USDC) with no single position;
  (3) **no compute market and no third-party participant model** — compute is billed *to* Codwen at fixed rates, and the
  only external push route (`/v1/standard/push`) is super-admin-only, so an outside organisation cannot yet be a
  first-class protocol participant.
