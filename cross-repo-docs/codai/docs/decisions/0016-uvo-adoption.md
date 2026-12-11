# 0016 — Adopting UVO (Universal Value Object) as Codwen's first economic protocol

- **Status:** proposed
- **Date:** 2026-12-07
- **Deciders:** Codwen owners
- **Context:** the UVO concept + `E:\gh\uvo\research\codai-inventory.md` (evidence, file:line)

> Numbering note: the UVO programme brief proposed `0008`, but `0008` is already
> `0008-agent-pay-v0-financial-mandates.md` in this directory and the sequence is
> unique per number, so this ADR takes the next free identifier, `0016`.

## Context

Codwen bills for compute and inference and already has, separately, the pieces an economic
protocol needs: a **double-entry, hash-chained** ledger (`packages/pay-ledger`), **versioned
financial mandates** with deny-by-default policy and Ed25519 receipts
(`packages/policy-engine` + `apps/agent-pay`), and a live **metering→cost→balance** pipeline
(`usage_events` + `packages/providers/src/pricing.ts` + `wallet_ledger`). But there is:

- **no single authoritative position** — three ledgers (`cost_micro_usd`, `delta_micro_eur`,
  metered `billing_trust`) are unreconciled (ADR 2026-09-21 §Context);
- **no settlement rail** between independent parties (Agent Pay is testnet-only, non-custodial,
  ADR-0008; no custody/EMI licence);
- **no compute market** and **no third-party participant model** (the only external push route,
  `/v1/standard/push`, is super-admin-only);
- **no asset-agnostic value object** and **no cryptographic-agility registry**.

An independent, monetary-neutral standard (**UVO**) now exists as a target for exactly these gaps.

## Decision

1. **Codwen adopts UVO as its first ecosystem — not as its owner.** UVO stays independent
   (Apache-2.0, its own org). Codwen implements and consumes it; it does not control the standard.
2. **This ADR is the architecture decision only.** It does **not** authorise building the code.
   The `packages/uvo-*` implementation is a **separate, later programme** requiring its own
   approval, its own tracker rows, and its own gates.
3. **Reuse, don't duplicate.** The UVO layer must be a **generalisation** of existing primitives,
   not a parallel universe:
   - `@codai/pay-ledger` → asset-agnostic, multi-asset settlement ledger (keep the hash-chain).
   - `@codai/policy-engine` mandates → UVO "mandates for AI agents" (UVO-0009).
   - `usage_events` + pricing → project metered usage into **one** UVO position (reconcile the
     three ledgers; write through the ledger, not a counter).
4. **Custody is out of scope.** No custody of user funds, no real-value settlement, no regulated
   activity without the corresponding licence. Genesis/testnet only until counsel decides.

## Consequences

- **Positive:** one value object + one position across compute, inference and agents; a citable
  path from "metered usage" to "settled value"; an agent-authority model that is already half-built.
- **Costs / risks:** three ledgers must be reconciled (migration + backfill); the algorithm
  registry presupposes an agility layer Codwen lacks; the external-participant model is new and
  needs an auth/tenancy design; the EU perimeter (MiCA/TFR) applies to any real-value use.
- **Boundary:** nothing here requires or implies a token.

## Note on the standard's current surface (2026-12-11)

UVO's instruction set has grown to **sixteen** kinds — `Pledge` (GD-0008),
`Lend` (GD-0009), `Attest` (GD-0010) and `Prove` (GD-0011) are the most recent —
and its reference plus two independent implementations agree on every frozen
conformance vector. Codwen consumes that standard; it must not reimplement UVO's
authority model on its own (Decision 3, "Reuse, don't duplicate").

## Proposed implementation map (NOT authorised by this ADR; for the later programme)

| Path | What | Convention |
|---|---|---|
| `packages/uvo-core/` | value object, asset registry, canonical (JCS) serialisation, ontology | `@codai/*` private, source-exported, `catalog:` deps |
| `packages/uvo-ledger/` | asset-agnostic double-entry ledger (generalise `pay-ledger`) | hash-chained, `fast-check` properties |
| `packages/uvo-identity/` | participant identity ↔ `Principal`, algorithm **registry** | closed enums + version field |
| `packages/db/src/schema/uvo.ts` + `queries/uvo.ts` | `uvo_*` tables, hash-chained entries, idempotent `dedupe_key` | Drizzle `uuid` PKs, `bigint` micro-money |
| `apps/gateway/src/routes/uvo.ts` + `uvo-meter.ts` | `/v1/uvo/*`, usage→position projection | Hono + `Principal`, zod `parseBody` |
| `apps/uvo/` (optional) | dedicated hub: facilitator + market + explorer | Hono + Next, tsdown, Cloud Run |
| `docs/decisions/0016-uvo-adoption.md` | **this file** | — |

## Rules this programme must respect

- Every mutation via the gateway `Principal`; operator-only routes keep `role === 'super_admin'`.
- Algorithm/asset registries are **closed enums with a version field** (never free-form strings).
- Floats rejected at the boundary (`pay-ledger/src/money.ts` precedent).
- Clean-tree deploys only; order = commit → push → deploy; migrations before the image.
- New code passes the `gate:*` suite (`gate:tokens`, `gate:tracker*`, `gate:tenant`,
  `gate:security`, `gate:knip`).
- **Shared clone:** land this ADR via a leased slot + `agentq publish` (never a raw commit in the
  shared tree); stage only this path.

## Related

- `E:\gh\uvo\docs\00-master-plan.md`, `E:\gh\uvo\research\codai-inventory.md`
- `docs/agent-pay/00-inventory.md` (the "greenfield inside conventions" precedent)
- `E:\gh\uvo\cross-repo-docs\LANDING-MANIFEST.md`
- `E:\gh\uvo\docs\03-codwen-integration.md` (the feasibility plan for the later programme)
