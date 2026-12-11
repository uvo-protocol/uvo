# B-gaps → final status (2026-12-11)

Every row of `docs/status/2026-12-11-uvo-final-research/B-gaps-inventory.md` is
dispositioned against the **chosen finish line** (`governance/LEVELS.md`:
*Genesis-complete + Standard-Ready for the frozen vector set*): either it is
**implemented** in this round, or it is **OUT of the line** with the reason it
belongs to a later programme and it is named in `docs/limitations.md`.

Verdicts came from the wave-1 passes (`wave1/A1-formal.md`, `A2-consensus-network.md`,
`A3-cross-domain-settlement.md`, `A4-economy-build-plan.md`, `A5-sdk-third-impl-plan.md`);
the implementation evidence is the round's commits.

## IN the finish line — implemented this round

| row | item | evidence (command / path) |
|---|---|---|
| G-S6 | UVO-0018 economic simulation | `crates/uvo-sim` (`run`, `Config::hash`, `RunReport`); `uvo simulate --scenario genesis`; `cargo test -p uvo-sim` exit 0; registry `build: implemented` |
| G-S7 | UVO-0018b accounting profile | `crates/uvo-accounting` (`post`, `balance_sheet`, `assert_balanced`, R1–R9); `cargo test -p uvo-accounting` exit 0; registry `build: implemented` |
| G-C1 | a third independent implementation | `conformance/implementations/independent-python/run.py`; `node conformance/harness/run.mjs --require-complete` → `CONFORMANCE OK`, 13 vector files |
| G-C3 | register the SDKs as differential implementations | `conformance/harness/implementations.json` + `sdk/{node,python,go}/harness*`; harness reports 7 implementations |
| G-K3 | SDK bodies mandatory | `sdk/{node,python,go}` runners load `encoding-bodies.json` unconditionally; the negative proof (a missing file fails) is in the round's evidence |
| G-I2 | full mandate-chain evaluation | `crates/uvo-authority` `verify_delegation_chain` / `…_bounded` + 9 tests; `cargo test -p uvo-authority` exit 0 |
| G-I6 | `uvo-node` blocks on a long run | `apps/uvo-node/src/server.mjs` runs the child asynchronously with a bounded timeout; `/health` answered during a run |
| G-D2 | `docs/performance.md` measured table | one real lane measured with its command + a machine caveat (no invented numbers) |
| G-D9 | stale tracker row WP-1 | `docs/UVO.ledger.jsonl`: WP-1, WP-4, WP-5, WP-6 set `done` via `scripts/track.mjs` |
| G-T2 / G-F1 | formal model coverage / refinement | PARTIAL: the TLA+ model now checks **twelve** of twenty invariants (INV-01, INV-02, INV-03, INV-04, INV-08, INV-09, INV-10, INV-12, INV-13, INV-14, INV-18, INV-20) **and is enforced** by the `formal` CI job (`scripts/check-formal.mjs`); still a model, not a refinement proof (see G-T1) |
| G-X2 | land gate for uvo | `scripts/land_gate.ps1` + `landGate.uvo` in `bin/agentq-config.json` |

## OUT of the finish line — named limitations, not defects

| row | item | reason (recorded in `docs/limitations.md` / `governance/LEVELS.md`) |
|---|---|---|
| G-S1 | UVO-0008 network layer | Genesis is single-writer; the network is G7, after G1–G6. Registry `build: not built` is correct. |
| G-S2 | UVO-0007 consensus / conflict resolution | Needs more than one writer; Genesis has exactly one. |
| G-S3 | UVO-0015 cross-domain finality proofs | The protocol's differentiator, but it needs a network + consensus. |
| G-S4 | UVO-0012 escrow / conditional transfer / external rail | The built half (replay binding + atomic local `EXCHANGE`) is IN; escrow/conditional/external-rail are finality-dependent. `build: partial` is the honest state. |
| G-S5 | UVO-0011 monetary policy | A deliberate owner/legal non-choice; building a policy would contradict neutrality. |
| G-S8 | `SETTLE` | A finality-layer predicate, deliberately **not** an engine instruction (GD-0006). |
| G-I1 | `apps/uvo-node` as a real network node | Requires G-S1 + G-S2; today it is a local loopback wrapper, exactly what Genesis needs. |
| G-I3 / G-I5 | external attestation of a first bind; engine-side recovery verification | Profile-dependent; recovery verification is delegated to HIDE (documented). |
| G-I4 | no time source | A design property: `timestamp` is a field of the transaction; a trustworthy clock is a caller concern. |
| G-T1 | no machine-checked proof | Needs a refinement proof (Rust ⊑ TLA+) or a verified core — weeks, and outside this round. |
| G-F2 | Kani harness for the byte parser | Kani is **absent** on this machine (verified); install + setup is an owner decision. Recorded deferred. |
| G-T3 / G-Z1 | deeper property / fuzz campaigns | A production fuzz bar is continuous infrastructure, not a one-round deliverable. |
| G-C2 | vectors do not cover crypto / network / consensus | By design: the frozen set stops at the deterministic core + the canonical codec; signature validity is modelled. |
| G-K1 | SDKs run no economic scenario | Deliberate: the engine is implemented **once** in `independent-python`, not tripled into the SDKs. |
| G-K2 | more SDK languages (Java, Ruby, PHP, .NET) | Demand-driven; four languages + a third independent impl satisfy the launch gate. |
| G-D1 | the declared limitations themselves | The list in `docs/limitations.md` is the honesty surface; each item is tracked by a row above. |
| G-D3 / G-D4 | governance council; trademark clearance | Owner decisions (OWN-1, OWN-4). |
| G-D5 | third-party cryptographic audit | An external engagement; not engineering. |
| G-D6 / G-D7 | trust-model profiles; threat-model bridge mitigations | Layered on the network/consensus + cross-domain finality (G-S1/G-S2/G-S3). |
| G-D8 | DNS record for `uvo.apps.codwen.com` | **Created and live 2026-12-11**; the address is configured in the site build, the `codwen.com` zone carries one record for the host — `CNAME uvo.apps → uvo-8v0.pages.dev`, proxied, TTL Auto — and the host answers `200` over HTTPS. No production DNS credential exists on this machine (the available Brivio key is a sandbox key refused with `403 SCOPE_REQUIRED: Missing required scope: dns:read`). |
| G-D8 | DNS record for `uvo.apps.codwen.com` | **Created 2026-12-11 in the owner's own Cloudflare dashboard session**, because no credential on this machine can write the zone: the Brivio OAuth session (`~/.brivio/config.json`) carries no `dns:read`/`dns:write`, and the `wrangler` Cloudflare session carries only `zone:read` and expired 2026-11-11 (both measured 2026-12-11). The record's origin is a Cloudflare Pages project named `uvo` holding the site's static build (43 files, ~1.1 MB). Verified: `Resolve-DnsName` answers on both authoritative nameservers, on `1.1.1.1`, on `8.8.8.8` and locally; `https://uvo.apps.codwen.com/` answers `200` with the canonical `https://uvo.apps.codwen.com/`, `http://` answers `301`, and an unknown path answers `404`. |
| G-X1 | `E:\gh\axiom\AGENTS.md` is a TODO template | A trust-surface edit needs an owner ticket. |
| G-X3 | codai `packages/uvo-*` value/ledger/settlement | A separate, owner-gated programme (ADR 0016 Decision 2). The read-only verifier half already ships. |

## Cross-repo (C / D / E) status

- **standard** — the integration note is **landed** on `origin/main`
  (`d62e99a6d160`, blob byte-identical) and the "no new facet" decision is recorded.
- **HIDE** — items A–D, F, G **landed** on `origin/chore/standard-onboarding`
  (`ea232b10f313`); item E (frozen cross-repo signature vector) is written up as a
  scoped proposal (`docs/integrations/vector-proposal-uvo-signature.md`) because it
  is a deliberate protocol-artifact change.
- **codai** — G-1..G-8 **published** (`4bdda4475da9`); the land was queued behind a
  long-running sibling land at hand-off.
- **axiom** — items 1–2 **authored and pushed** (`4066d7901a8c`, PR #56, all checks
  green) but **BLOCKED from `origin/main`**: a GitHub ruleset ("main: required
  checks") lists required contexts that do not match the CI workflow's check-run
  names, and it has no bypass — an owner decision (fix the ruleset or the job
  names, or merge the PR).
