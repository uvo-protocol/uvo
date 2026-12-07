# UVO — Research Synthesis

What the five evidence-backed reports concluded, and the decisions that follow.
Raw reports: `../research/{hide,codai,axiom,standard}-inventory.md` and `web-research.md`.

---

## 1. HIDE (`../research/hide-inventory.md`)

**Version read:** workspace `0.10.0` (`Cargo.toml:10`); a README asset still says `0.9.1`
and the spec titles itself `0.9.0` — **pin 0.10.0, do not trust "0.9.x"**.

**Reuse verbatim:** the identity log (`hide-identity`), hybrid signatures (`hide-sign`,
Ed25519+ML-DSA-65), the crypto container (`hide-crypto`/`hide-object`), transparency
*verifiers* (`hide-transparency`), deterministic CBOR (`hide-format`), and the 36-function
C ABI + 9 SDKs (`hide-ffi`/`sdk/*`).

**Do NOT assume solved (build in UVO):**
1. No authorization/capability/mandate/spending model exists (riprep empty).
2. No transparency *service*, operator, witness or gossip — only verifiers.
3. No key↔person binding.
4. Group messaging is not post-quantum and is Rust-only (no FFI/WASM).
5. No hardware key protection, no ratchet, no anti-rollback; FS is by erasure only.
6. Unaudited, pre-1.0 RC wire format; several crates marked "evolving".
7. Version spans 23 files / 7 ecosystems.

**Falsified claim (report it, don't propagate it):** README says "eleven libFuzzer targets";
the tree has **16** (`fuzz/fuzz_targets/` adds `agent_request`, `device_credential`,
`public_key_armor`, `relying_party`, `ffi_bytes`). `docs/architecture.md:101` repeats the
stale number.

---

## 2. Codwen / codai (`../research/codai-inventory.md`)

**Most reusable surfaces (VERIFIED):**
- `packages/pay-ledger` — double-entry, append-only, **hash-chained** ledger
  (`entryHash = sha256(prevHash ‖ canonical row)`, `verifyChain`) + micro-money; generalises
  to an asset-agnostic UVO settlement ledger.
- `packages/policy-engine` + `apps/agent-pay` — versioned financial **mandates**,
  deny-by-default pure policy, **Ed25519 signed receipts**, MCP server → the literal
  "mandates for AI agents" (UVO-0009).
- `usage_events` (`schema/usage.ts`) + `packages/providers/src/pricing.ts` +
  `wallet_ledger` (`schema/growth.ts:78`) — a live per-request **metering→cost→balance**
  pipeline (tokens + GPU/VM/sandbox minutes) → a real metered value unit on day one.

**Biggest gaps (VERIFIED):**
1. No settlement rail that moves **real** value between independent parties (Agent Pay is
   testnet-only, non-custodial, ADR-0008; no custody licence).
2. No UVO, no asset-agnostic value object — three **unreconciled** ledgers
   (`cost_micro_usd`, `delta_micro_eur`, metered `billing_trust`) with no single position.
3. No compute market, no third-party participant model; the only external push route
   `/v1/standard/push` is super-admin-only.
4. Capability limiting is partly unwired (`CAPABILITY_LIMITS` has policy but no observed-usage
   counter store; the signed capability manifest has no gateway call site / KMS key).
5. No cryptographic-agility / algorithm registry.

**Integration seams** (proposed, matching repo conventions — full table in the report):
new `packages/uvo-core/`, `packages/uvo-ledger/`, `packages/uvo-identity/`,
`packages/uvo-standard/`; `packages/db/src/schema/uvo.ts` + `queries/uvo.ts`;
`apps/gateway/src/routes/uvo.ts` + `uvo-meter.ts`; optional `apps/uvo/`; SDK methods;
`docs/decisions/00XX-uvo-adoption.md`. Conventions: `@codai/*` private source-exported
packages, `catalog:` deps, tsdown, Drizzle `uuid` PKs + `bigint` micro-money + hash-chain,
Hono on the gateway `Principal`, algorithm/asset registries are **closed enums with a
version field**, clean-tree deploys, ~149 `gate:*` checks.

---

## 3. Axiom (`../research/axiom-inventory.md`)

**Core abstraction:** a **transactional write gate** — a *gate* (allow/deny/ask/warn,
deterministic, no LLM) plus a *pipeline* (Plan → content-addressed Manifest → deterministic
checks → hash-gated two-phase commit → journal/attestation).

**Verdict:** cite Axiom as **prior art, NOT a dependency**. The ideas (content-addressed
commitments, fail-closed deterministic authorization, pre-image-checked atomic apply,
hash-chained journal, DSSE/in-toto) map onto UVO's "verified state transition" — but the code
is not portable (TS/Node, no reusable Rust core), has no economic semantics, is
single-operator/local, and is **MIT** (vs UVO Apache-2.0).

**What axiom itself needs before UVO cites it** (from the report): ADRs `0002`
(external-consumer stability scope), `0003` (domain/predicate-URI ownership), `0004` (licence
policy); `docs/spec/wire/v3.md` + `docs/spec/compatibility.md`; extend
`docs/reference/versioning.md`; a `docs/concepts/interop-and-threat-model-boundary.md`; **fix
`AGENTS.md`** (currently an unfilled TODO stub at `AGENTS.md:8,:42`). The ADR process is brand
new (`docs/adr/` has only `0001`); the real decision record is `PLAN.md §1` (D-01…D-46).

---

## 4. Codwen Standard (`../research/standard-inventory.md`)

**Versions:** `@codwen/standard` **1.8.1**; catalog **1.9.0** (versioned independently — the
drift is intentional).

**Onboarding recipe (for the new `uvo-protocol` repo):** create files in order —
`codwen.standard.json` (via `codwen init --write`), `codwen.platform.json` (keep only the
sections UVO has), `AGENTS.md`, `README.md`, `docs/README.md`, `LICENSE` (Apache-2.0),
`.gitignore`/`.gitattributes`/`.editorconfig`, `.env.example`, `.github/dependabot.yml`,
`SECURITY.md`, `CHANGELOG.md`, runtime pin (`rust-toolchain.toml`), CI workflows,
`scripts/verify-provenance.mjs`, and the ledger (`.agentq/ledgers.json`). Commands (point at
`node E:\gh\standard\bin\codwen.mjs` until installed):

```
check --root . --verbose → validate → init --write → apply (dry-run) → apply --write
→ track init --ledger uvo → check --root .
```
Then hand-fill the docs and set `enforce` per facet **only when satisfied**.

**Decisive facts:** every top-level field of both documents is OPTIONAL (no `required`);
adding a capability = a new JSON **facet file**, never `src/` code; `core` is always implied;
`apply` **never overwrites**; `check` exits 0 unless a facet is `enforce:error/new`.
The ledger is append-only `*.ledger.jsonl`, `merge=union`, initialised by `track init`.

---

## 5. Web / external standards (`../research/web-research.md`)

- **Name:** "UVO" **is** Kia's automotive mark (US serials 85365305/77895054/77904523); a
  software/fintech standard *may* coexist (different Nice classes) but clearance in
  **9 / 36 / 42** (+35/45) via TMview/WIPO/EUIPO is a lawyer's call. "Universal Value Object"
  is **not** an established standard term (favourable for distinctiveness). Domains:
  **UNVERIFIED** — none confirmed available yet.
- **PQC (exact):** FIPS 203 *Module-Lattice-Based KEM*, FIPS 204 *Module-Lattice-Based Digital
  Signature*, FIPS 205 *Stateless Hash-Based Digital Signature* — all **13 Aug 2024**;
  ML-KEM-512/768/1024, ML-DSA-44/65/87, SLH-DSA-{SHA2,SHAKE}-{128,192,256}{s,f}. Rust crates exist
  but are **unaudited** — say so.
- **Serialisation:** RFC 8949 §4.2.1 deterministic CBOR (or Borsh); reject non-canonical; ship
  acceptance **and rejection** vectors.
- **Identity:** W3C DID Core (REC 19 Jul 2022), VC 2.0 + Data Integrity + VC-JOSE-COSE
  (REC 15 May 2025). Reuse HIDE; adopt DID/VC only where web interop is actually needed.
- **Interop:** Interledger/ILPv4 (closest prior art; does **not** enforce per-packet finality).
- **Object ledgers:** Sui (owned vs shared), Corda (state/notary); BFT families
  (PBFT, HotStuff, CometBFT, Narwhal/Bullshark).
- **Agent payments:** AP2 (16 Sep 2025), x402, ERC-4337 (Final), Visa/Mastercard/Stripe
  agentic efforts.
- **Money/EU law:** MiCA **Reg (EU) 2023/1114**, TFR **Reg (EU) 2023/1113**; BIS tokenisation.
- **Formal tooling (realistic 2026):** proptest + cargo-fuzz + differential + TLA+/TLC
  (or Apalache) as the baseline; Kani for the byte parser; Lean 4 for a few core invariants.
- **Prior art to acknowledge:** Bitcoin, Ethereum, Sui, Corda, Interledger, ERC-20/721/3525/4626,
  W3C DID/VC, ISO 20022, Hyperledger, Fnality.

**The UVO niche (verified gap):** the space has transport (Interledger), identity (DID/VC,
HIDE), object ledgers (Sui, Corda), agent payments (AP2/x402/ERC-4337) and token standards —
but **no single, monetary-neutral, domain-independent spec** that composes identity + an
object/value model + an economic instruction set + cross-domain finality proofs + agent
mandates under one neutral standard. **That is UVO's contribution — and every one of those
six components has strong prior art it must cite.**

---

## 6. Decisions taken (from this synthesis)

| # | Decision | Reason |
|---|---|---|
| D1 | Build at `E:\gh\uvo`; reuse HIDE; do not fork it | crypto is not UVO's job |
| D2 | Genesis = local deterministic engine only | prove the state model before consensus |
| D3 | Canonical encoding = deterministic CBOR, pinned + fuzzed | signatures need byte-exact agreement |
| D4 | Every authority (human or AI) is a signed, scoped, revocable **mandate** | UVO-A08 made mechanical |
| D5 | Owned-vs-shared object classes must be written before coding | sets the whole perf/threat profile |
| D6 | Cross-domain finality proofs + replay binding to `(domain,chain,entrypoint)` are P0 | bridges are where value dies |
| D7 | ≥ 2 independent implementations before 1.0 | a single-impl "standard" is not a standard |
| D8 | Name "UVO" stays **provisional** until legal clearance | Kia collision, class 9/36/42 |
| D9 | No token / no mainnet / no custody in Genesis | legal + safety |
| D10 | Codwen adopts UVO as *first ecosystem*, never owns it | independence is the point |

## 7. Open owner decisions (not an agent's call)

- **Token: ANSWERED on 2026-12-07.** The owner chose that the *standard* permits a native-asset
  profile and a permissionless network, while the *reference implementation* in this repository
  issues nothing. Recorded as **GD-0002** in `../governance/DECISIONS.md`, with the rationale and the
  prerequisites at `decisions/0002-native-asset-profile.md`; the three options and their legal cost
  are set out in `legal/monetary-scope-options.md`. **Still required before any coin exists: a MiCA
  classification and a legal opinion, neither of which is engineering work.**
- Trademark: coexist with Kia in classes 9/36/42, or rename?
- Domains: which to register, and defensive registrations?
- Governance: who composes the initial technical council / foundation, and when?

The machine-readable state of these is the table in `../governance/DECISIONS.md`.
