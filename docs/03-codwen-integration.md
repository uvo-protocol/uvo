# UVO ↔ Codwen integration — feasibility plan

**Status:** plan for a later, separately-approved programme. Nothing in this
document authorises code. The architecture decision is codai ADR `0016`
(`docs/decisions/0016-uvo-adoption.md`); this is how the work would be shaped if
the owner approves it.

Read with `E:\gh\uvo\research\codai-inventory.md` (the evidence, file:line).

## Why

Codwen already has the pieces an economic protocol needs, separately:

| Piece today | Where | What UVO adds |
|---|---|---|
| double-entry, hash-chained ledger | `packages/pay-ledger` | an **asset-agnostic** generalisation (not micro-USDC only) |
| versioned financial mandates, deny-by-default policy, signed receipts | `packages/policy-engine`, `apps/agent-pay` | the same idea under a neutral standard (UVO-0009 mandates) |
| metering→cost→balance (tokens, GPU/VM/sandbox minutes) | `usage_events`, `packages/providers/src/pricing.ts`, `wallet_ledger` | projection into **one** UVO position (three ledgers today are unreconciled) |

The gap UVO closes is a **single authoritative position** and a citable path from
"metered usage" to "settled value", without adopting a token or a chain.

## Proposed shape (matches the repo's conventions)

| # | New path | What | Convention |
|---|---|---|---|
| 1 | `packages/uvo-core/` | the value object, asset registry, canonical serialisation, ontology | `@codai/uvo-core`, `private:true`, `type:module`, source-exported (`exports` → `./src/index.ts`), deps `zod` + `@codai/crypto` |
| 2 | `packages/uvo-ledger/` | asset-agnostic double-entry ledger (generalise `pay-ledger`); multi-asset lots, settlement/clearing/netting, dispute/escrow states | copy the `pay-ledger` split (`ledger.ts` + `money.ts`); `fast-check` properties |
| 3 | `packages/uvo-identity/` | participant identity ↔ `Principal`; external org onboarding; algorithm **registry** | pure + dependency-free like `agent-capability.ts`; closed enums + version field |
| 4 | `packages/db/src/schema/uvo.ts` + `queries/uvo.ts` | `uvo_assets`, `uvo_accounts`, `uvo_ledger_entries` (hash-chained), `uvo_positions`, `uvo_mandates`, `uvo_orders`, `uvo_settlements`, `uvo_algorithm_registry` | `pgTable`, `uuid('id').defaultRandom().primaryKey()`, `bigint(..., {mode:'bigint'})`, `timestamps`, `sealedSecret()`; re-export from `schema/index.ts`; migrations via `pnpm db:generate` (commit `.sql` + `_journal.json` + snapshot together) |
| 5 | `apps/gateway/src/routes/uvo.ts` + `uvo-meter.ts` | `/v1/uvo/*` (value/transfer/settle/mandate/receipt/agents); **project** `usage_events` into UVO positions | Hono + `Principal`, zod `parseBody`, `Errors.forbidden`; mount next to `standardRoute` in `server.ts` |
| 6 | `apps/uvo/` (optional) | dedicated hub: facilitator + market + explorer | Hono + `@hono/node-server`, `tsdown`, `deploy/cloud-run/uvo.service.yaml` |
| 7 | `apps/docs/openapi/en/uvo.yaml` + SDK regen | public UVO client surface | `openapi-typescript` via `pnpm --filter @codai/sdk gen`; Python resource group under `packages/sdk-python/src/codai/resources/uvo.py` |

## The reconciliation (the hard part)

Three ledgers must fold into **one** UVO position without losing history:

- `usage_events.cost_micro_usd` — per-request cost in micro-USD.
- `wallet_ledger.delta_micro_eur` — the prepaid EUR ledger (source of the balance).
- `billing_trust` — metered overage counters reported to Stripe.

The rule: **write through the UVO ledger, not a counter**. `uvo-meter.ts`
computes the UVO amount for a turn (reuse `packages/providers/src/pricing.ts`
and `walletPriceMicroEur`) and posts one balanced movement; the three existing
tables become **projections** of the UVO ledger, backfilled once and then derived.
The backfill is a one-way migration with a verification query per user that
`Σ wallet_ledger.delta_micro_eur == uvo_position.balance` for a fixed timestamp.

## Boundaries this programme must respect

- **No custody, no real-value settlement** without the licence (ADR-0008 line).
- Every mutation via the gateway `Principal`; operator routes keep `role === 'super_admin'`.
- Algorithm/asset registries are **closed enums with a version field**.
- Floats rejected at the boundary (`pay-ledger/src/money.ts` precedent).
- Clean-tree deploys only; order = commit → push → deploy; migrations **before** the image.
- New code passes the `gate:*` suite (`gate:tokens`, `gate:tracker*`, `gate:tenant`,
  `gate:security`, `gate:knip`).
- Shared clone: land only via a leased slot + `agentq publish` / `agentq land`.

## Effort and risk

- **Effort:** the ledger generalisation and the reconciliation are the bulk; the
  gateway routes and schema are mechanical by comparison.
- **Risk:** the backfill must be idempotent and reversible; the algorithm registry
  presupposes an agility layer Codwen does not have yet; a real-value use would
  pull in MiCA/TFR and is out of scope here.
- **Decision:** approval belongs to the owner. This plan is a feasibility study,
  not an approval.

## What is already true today

Codwen adopting UVO is **documented and partly built**: ADR `0016` exists on
`codai` `main` (`docs/decisions/0016-uvo-adoption.md`), and the first slice is
landed — `packages/uvo-verifier/` (`@codai/uvo-verifier`), a **read-only** UVO
transaction verifier (strict canonical CBOR + recompute
`sha256(canonical(transaction))`, INV-07; vendored frozen vectors; no ledger, no
identity, no settlement). The value/ledger/settlement half — `packages/uvo-core`,
`uvo-ledger`, `uvo-identity`, the `uvo_*` schema and the `/v1/uvo/*` routes — is
**not** built: ADR `0016` Decision 2 keeps it a separate, owner-approved
programme.
