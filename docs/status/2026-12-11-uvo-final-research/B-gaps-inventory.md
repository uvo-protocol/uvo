# UVO — exhaustive inventory of what is NOT finished

**Question.** Every unfinished, unproven, stub, placeholder or unverified item in
`E:\gh\uvo`, with `file:line` evidence and what "done" would require.

**Method (2026-12-11, read-only).** `AGENTS.md` read first (invariants + definition of done).
Sources enumerated: `docs/limitations.md`, `docs/invariants-status.md`, `spec/registry.json`
+ `spec/**`, `conformance/**`, `sdk/**`, `formal/**`, `fuzz/**`, `benchmarks/**`,
`apps/**`, `crates/**`, `governance/**`, `cross-repo-docs/**`. Searches run with `rg`
(`TODO|FIXME|unimplemented!|todo!|placeholder|not yet|stub|not implemented|to be completed`).
No build/test command was run (tree may be busy with other agents). Every row cites path:line
or an exact quoted string. "Size" S/M/L is a rough effort, not a schedule.

Legend for the size column: **S** ≤ ~half a day · **M** ~1–3 days · **L** weeks+ / a programme.

---

## A. SPEC

| id | area | what is missing | evidence | what finishing requires | size |
|---|---|---|---|---|---|
| G-S1 | spec | The network layer (UVO-0008) is fully specified and **not built** — no transport, discovery, sync, partition protection. | `spec/registry.json:91-94` (`"build": "not built"`); `spec/consensus/network.md:1-4` *"none of it is built"* | Implement node identities, authenticated P2P, discovery, synchronisation, partition protection; possibly `apps/uvo-node` promoted to a real peer | L |
| G-S2 | spec | Finality / conflict resolution (UVO-0007) is specified and **not built**. | `spec/registry.json:77-80` (`"build": "not built"`) | Specify **and implement** a conflict-resolution rule; needs a network (G-S1) | L |
| G-S3 | spec | Cross-domain finality proofs + cross-domain duplication prevention (UVO-0015) — the protocol's stated differentiator — are **not built**. | `spec/registry.json:107-108`; `spec/interoperability/cross-domain-finality.md:4` *"no per-domain finality proof … exist"* | Build a finality proof, a duplication guard keyed by source object id, and a cross-domain move instruction | L |
| G-S4 | spec | Settlement (UVO-0012) is **partial**: replay binding is built, but no escrow, no conditional transfer, no external-rail settlement, no cross-domain move. | `spec/registry.json:100-101` (`"build": "partial"`); `spec/interoperability/settlement.md:311-335` *"What is NOT implemented"* | Add escrow/conditional transfer + an external-rail (e.g. ISO 20022) mapping | L |
| G-S5 | spec | Monetary policy (UVO-0011) is deliberately unchosen ("no policy chosen"). | `spec/registry.json:121-122`; `spec/economy/monetary-models.md:1` | Owner decision — a monetary policy is out of engineering scope | L |
| G-S6 | spec | Economic simulation (UVO-0018) is fully specified and **not built** — no harness exists. | `spec/economy/simulation.md:3` *"Status: specified (code **not built**)"*; `spec/registry.json` UVO-0018 (`"not built"`) | Build the deterministic offline simulator per the spec (reuse `uvo-execution::apply`) | M |
| G-S7 | spec | Accounting profile `Assets = Liabilities = Equity` (UVO-0018b) is specified and **not built**. | `spec/registry.json` UVO-0018b (`"not built"`); `spec/economy/accounting.md:1` | Build the posting-rule/journal projection over the engine | M |
| G-S8 | spec | `SETTLE` remains specified-not-built (deliberately **not** an engine instruction — it is a finality-layer predicate). | `spec/execution/instructions.md:98-101,146` *"`SETTLE` … reserved for UVO-0012 / UVO-0015"* | Only after G-S2/G-S3; it is a predicate, not a `TxBody` | M |

*Not a gap (verified):* no spec document is below `specified` (`rg "\"status\": \"draft\""` in
`spec/registry.json` matches only the explanatory note at `:3`; every entry is `specified` or
`implemented`), so the Specification-Ready axis is complete.

---

## B. IMPL (crates / apps)

| id | area | what is missing | evidence | what finishing requires | size |
|---|---|---|---|---|---|
| G-I1 | impl | `apps/uvo-node` is **not a UVO network node** — a single-machine, unauthenticated HTTP wrapper that shells out to the CLI; no P2P/consensus. | `apps/uvo-node/README.md:9-13` *"This is not a UVO network node … single-writer … no authentication and no TLS"* | Implement the real node once G-S1/G-S2 land | L |
| G-I2 | impl | Mandate evaluation is **single-hop** — chains longer than two are not enumerated. | `docs/limitations.md:59` *"Mandate evaluation is single-hop"* | Enumerate and check full delegation chains (no-amplification across depth) | M |
| G-I3 | impl | Identity "creation" bind is **self-authorised** — no external attestation of a first claim. | `docs/limitations.md:64`; `docs/trust-model.md` *"self-authorised"* | Add attestation / enrolment authority if a profile needs it | M |
| G-I4 | impl | **No time source** — `timestamp` is a caller-supplied field; the engine has no clock. | `docs/limitations.md:61` *"No time source"* | This is a design property; a trustworthy clock is a caller/deployment concern | — (design) |
| G-I5 | impl | Recovery verification is **delegated to HIDE** — the engine records the recovery path but does not verify the offline recovery key. | `docs/limitations.md:32-35`; `spec/identity/identity-and-ownership.md:144` | Build the engine-side cryptographic recovery check if a profile requires it | M |
| G-I6 | impl | `apps/uvo-node` shells out synchronously, so a long conformance run blocks `/health` and `/v1/specs`. | `apps/uvo-node/README.md` (Limitations, last bullet) | Offload to async / a worker or bound the run | S |

*Not a gap (verified):* no code stub, `unimplemented!`, `todo!` or `panic!`-placeholder exists in
`crates/**` or `apps/**`. The only matches of the marker sweep are non-stubs: an error-variant
doc-comment `crates/uvo-types/src/lib.rs:278` ("The operation is not implemented for this
input."), a descriptive comment `crates/uvo-execution/src/lib.rs:224`, and a test comment
`crates/uvo-authority/tests/mutation_coverage.rs:80`. The 11 crates listed in `crates/*/Cargo.toml`
all exist.

---

## C. TESTS / verification

| id | area | what is missing | evidence | what finishing requires | size |
|---|---|---|---|---|---|
| G-T1 | tests | **No invariant is machine-checked (proven).** The TLA+ model is a model, not a refinement proof. | `docs/invariants-status.md:41-43` *"no invariant is marked proven"*; `formal/tla/README.md:7-11` *"This is a MODEL, not a proof."* | A refinement proof (Rust ⊑ TLA+) or a verified core | L |
| G-T2 | tests | The formal model checks only **5 of the 20** invariants; the other 15 are covered by Rust tests only. | `formal/invariants/invariants.md:5-9` *"the model checks five of the twenty invariants"* | Extend the model (locks, expiry, mandates, multi-signer, class-mixing) or prove those differently | L |
| G-T3 | tests | Property and fuzz suites are **shallow relative to a production system** — bounded runs, codec-focused. | `docs/limitations.md:74-76` | Deeper campaigns + a production fuzz bar | M |
| G-T4 | tests | Mutation testing proves the **tests**, not correctness — 0 survivors is not "no bugs". | `docs/limitations.md:78-87` | This is a stated caveat, not deferrable work | — (caveat) |

---

## D. CONFORMANCE

| id | area | what is missing | evidence | what finishing requires | size |
|---|---|---|---|---|---|
| G-C1 | conformance | Only **two** independent implementations (JS, Go) plus the Rust reference; a third independent is planned (WP-4). | `conformance/harness/implementations.json:6-26` (3 entries incl. `rust-reference`) | Write a third independent implementation in another language and register it | M |
| G-C2 | conformance | The vectors do **not** cover cryptography, network behaviour, consensus, or cross-domain finality. | `conformance/README.md` *"What the vectors do NOT cover"* | Add vectors as those layers are built (G-S1/G-S3) | L |
| G-C3 | conformance | The four SDKs are **not** registered as differential implementations — the gate runs only the 3 core implementations. | `conformance/harness/implementations.json` (no `sdk/*` entry) | Register the SDKs (or a subset) if the standard should be checked through them | S |

---

## E. SDK (node / python / go / wasm)

| id | area | what is missing | evidence | what finishing requires | size |
|---|---|---|---|---|---|
| G-K1 | sdk | node, python and go SDKs cover **only** the codec, the id derivations and the frozen encoding/rejection vectors — they run **no economic scenario and no engine**. | `sdk/node/src/index.ts:1-7` (client binding, "runs no network, holds no state"); `sdk/node/README.md`, `sdk/python/README.md`, `sdk/go/README.md` (vectors = encoding + rejections) | Add a scenario/engine runner (as `sdk/wasm` already exposes `apply_transactions`) | M |
| G-K2 | sdk | Only **4** SDK languages exist (node, python, go, wasm); HIDE ships 9. Downstream non-Rust consumers (Java, Ruby, PHP, .NET) have no UVO binding. | `sdk/` tree (4 dirs); `docs/01-research-synthesis.md:1` (HIDE "9 language SDKs") | Add SDKs for the missing languages if demanded | M |
| G-K3 | sdk | node/python/go SDK vector runners treat `encoding-bodies.json` (the nine kinds 7–15 bodies) as the added set and **skip** it when absent (python prints `SKIP`). | `sdk/python/README.md` *"It is optional … the runner still passes"*; `sdk/node/src/index.ts:150` | Make the bodies mandatory in the SDK runners if completeness is required | S |

---

## F. FORMAL

| id | area | what is missing | evidence | what finishing requires | size |
|---|---|---|---|---|---|
| G-F1 | formal | TLA+ models the transition + the conflict *shape* but **not a refinement** of the Rust, and only 5 invariants. | `formal/tla/README.md:7-11`; `formal/invariants/invariants.md:5-9` | A refinement proof / model coverage of all 20 | L |
| G-F2 | formal | The plan lists **Kani** for the byte-level parser and canonical encoding (`§9`), but no Kani harness exists. | `docs/00-master-plan.md:193` *"Kani for the byte-level parser and canonical encoding"* | Add Kani verification targets | M |

---

## G. FUZZ

| id | area | what is missing | evidence | what finishing requires | size |
|---|---|---|---|---|---|
| G-Z1 | fuzz | Fuzzing is a **bounded smoke test**, not a production bar (fixed `-runs`, codec/engine focused). | `fuzz/README.md` *"A bounded run is a smoke test, not a proof"*; `docs/limitations.md:74-76` | Run unbounded/continuous campaigns and widen the corpus | M |

---

## H. DOCS / governance

| id | area | what is missing | evidence | what finishing requires | size |
|---|---|---|---|---|---|
| G-D1 | docs | `docs/limitations.md` declares a full list of unproven/absent properties — enumerated below in section (a). | `docs/limitations.md:7-104` (sections Cryptography/Identity/Consensus-network-settlement/Economic engine/Verification/Legal) | Each item needs its own programme (tracked in the rows above) | — |
| G-D2 | docs | `docs/performance.md` "Measured" table is **empty** (no lane measured). | `docs/performance.md` *"leave a lane out until it has a real measurement"*; pre-commit row blank | Run `codwen perf --update` and record real lane times | S |
| G-D3 | docs | The technical council / governance body is **not formed**. | `GOVERNANCE.md:58`; `governance/README.md:69`; `governance/DECISIONS.md` OWN-4 | Owner decision — who holds the standard | — (owner) |
| G-D4 | docs | The name "UVO" is **provisional** and collides with an automotive mark; no clearances. | `GOVERNANCE.md:53`; `docs/limitations.md:100`; `governance/DECISIONS.md` OWN-1 | Owner + lawyer: coexist or rename (Nice 9/36/42) | — (owner) |
| G-D5 | docs | No third-party cryptographic audit (neither UVO nor HIDE nor upstream crates). | `docs/limitations.md:9` | Commission an audit | L |
| G-D6 | docs | Trust model: **3 of 4 profiles** (bank, federated, public) are specified, not built. | `docs/trust-model.md:9-11` *"Exactly one profile is built today"* | Build each profile as its layer lands | L |
| G-D7 | docs | Threat model: every bridge-class mitigation is **specified, not implemented**. | `docs/threat-model.md:47` *"specified, not implemented"* | Comes with G-S3 | L |
| G-D8 | docs | The site DNS record for `uvo.apps.codwen.com` does **not exist**; nothing is published to the host. | `docs/UVO.ledger.jsonl` WP-9 note (line 22) *"REMAINING: the DNS record … does not exist yet"* | Create the DNS record (owner/access) and publish | S |
| G-D9 | docs | The work tracker `docs/UVO.md` is **stale**: WP-1 ("the remaining 8 instructions") is still `todo` although its own note and `spec/execution/instructions.md` mark every listed instruction built (only `SETTLE` remains). | `docs/UVO.md:17` (`WP-1 … todo`); `spec/execution/instructions.md:122-142` (all 16 "yes") | Close WP-1 (and reconcile WP-2) in the ledger, or narrow its title to `SETTLE` only | S |

---

## I. CROSS-REPO

| id | area | what is missing | evidence | what finishing requires | size |
|---|---|---|---|---|---|
| G-X1 | cross-repo | `E:\gh\axiom\AGENTS.md` is still an **unfilled TODO template** (`:8`, `:42`) — not replaced. | `cross-repo-docs/LANDING-MANIFEST.md:24,60-64` *"the stub stays and is reported; this is an owner-gated item"* | Owner-issued trust-surface ticket, then replace the template | S |
| G-X2 | cross-repo | HIDE and axiom have **no `landGate`** configured, so their UVO notes landed unchecked. | `cross-repo-docs/LANDING-MANIFEST.md` (Re-land DONE, last paragraph) | Wire a land gate as a config change | S |
| G-X3 | cross-repo | Codwen adoption is **documented, not built** — no `packages/uvo-*` exists in `codai`. | `docs/03-codwen-integration.md` *"Codwen adopting UVO is documented, not built"* | The later, separately-approved Wave-5 programme | L |

---

## (a) Declared-but-open (a doc names it and it is still not done)

Enumerated from `docs/limitations.md` (the declared list) plus the registry build axis:

- **Cryptography** — no third-party audit (`:9`); pre-1.0 HIDE wire format (`:13`); one signature
  suite only, agility not demonstrably migrated (`:15`); no hardware key protection (`:18`);
  no forward secrecy by ratchet (`:20`); group messaging not post-quantum (`:21`).
- **Identity** — signature ≠ person (`:26`); no transparency service/operator/witness (`:28`);
  recovery verification delegated to HIDE (`:32`).
- **Consensus/network/settlement** — no consensus (`:39`); no network (`:41`); no cross-domain
  finality proofs (`:43`); no compute market/order book/escrow/dispute (`:48`).
- **Economic engine** — `SETTLE` specified-not-built (`:52`); split/merge are aliases (`:57`);
  single-hop mandate evaluation (`:59`); no time source (`:61`); self-authorised first bind (`:64`).
- **Verification** — no machine-checked proof (`:71`); shallow property/fuzz (`:74`);
  mutation proves tests not correctness (`:78`); independents cover core+codec only (`:93`).
- **Legal** — provisional name (`:100`); no token/mainnet/custody (`:102`).
- Registry build axis: UVO-0007, UVO-0008, UVO-0015, UVO-0011, UVO-0018, UVO-0018b = `not built`;
  UVO-0012 = `partial` (`spec/registry.json`).
- Open owner decisions OWN-1, OWN-2, OWN-4 (`governance/DECISIONS.md`).

## (b) Silently missing (no document mentions it)

- **`uvo-explorer` / `uvo-wallet` apps** were planned (Wave 4, S4.6 in `docs/02-parallel-build-plan.md:118`)
  but never built and are **not** listed in `docs/limitations.md`.
- **Kani byte-level verification** is in the master plan (`docs/00-master-plan.md:193`) but has no
  harness and is not named as a gap in `docs/limitations.md`.
- **SDK economic-scenario coverage gap** (G-K1): `docs/limitations.md:93` says the *independent
  implementations* cover core+codec, but says nothing about the **SDKs** not running scenarios.
- **Non-behaviour of the CLI on an unknown/`SETTLE` instruction**: `spec/execution/instructions.md:146`
  mandates the engine MUST reject `SETTLE` until built — there is no conformance vector asserting
  that rejection (no doc flags its absence).
- **`docs/performance.md` empty measured table** (G-D2) — the file exists but no doc lists it as open.

## (c) The 10 that matter most for "UVO is complete"

1. **Machine-checked proof / all 20 invariants proven** (G-T1, G-T2) — today nothing is *proven*.
2. **Third-party cryptographic audit** (G-D5) — neither UVO nor HIDE is audited.
3. **Network layer UVO-0008** (G-S1) — no transport/discovery/sync/partition protection.
4. **Consensus / conflict resolution UVO-0007** (G-S2).
5. **Cross-domain finality proofs UVO-0015** (G-S3) — the protocol's stated differentiator.
6. **Settlement into external rails + escrow UVO-0012** (G-S4) — only local atomic swap exists.
7. **Hardware key protection** (G-D1 cryptography, HIDE boundary) — keys are software.
8. **Economic completeness: monetary policy + simulation + accounting** (G-S5, G-S6, G-S7).
9. **A third independent implementation + broader conformance** (G-C1, G-C2) — the standard's gate.
10. **Governance + legal: council, name clearance, MiCA** (G-D3, G-D4) — all owner decisions.

---

*Scope note: the instruction registry itself is complete — `spec/execution/instructions.md:122-142`
marks all sixteen instructions implemented, `docs/decisions/GD-0004…GD-0011` record each, and only
`SETTLE` (a finality-layer predicate) remains specified-not-built. The Genesis local engine is done;
everything above is the surface a "standard, not one program" claim still owes.*
