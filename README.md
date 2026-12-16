# UVO Protocol — Universal Value Object

> **Any value. Any entity. Any economy.**
> An open, implementation-neutral standard for representing, owning, authorizing,
> transferring, exchanging and settling value across independent economic domains.

Status: **Genesis v0.1.0 — specification + reference implementation.** The Rust core, the
deterministic execution engine, the frozen conformance corpus with two independent
implementations, the invariant suite and the formal model are all in this repository and
green. It is **not** a token, a chain, a network or a money service, and it is not audited:
read `docs/limitations.md` before relying on anything.

---

## 1. What this repository is

`E:\gh\uvo` is the home of the **UVO project**: the specification (`spec/`), the reference
implementation (`crates/`, `apps/`), the conformance corpus (`conformance/`), the formal
model (`formal/`), the SDKs (`sdk/`) and the research dossier (`research/`, `docs/`). It is
deliberately **independent** of Codwen/DEZUX: Codwen is the *first ecosystem to adopt it*,
not its owner.

The identity/security layer is **not reinvented** — UVO builds on the existing **HIDE**
protocol (`E:\gh\HIDE`, `github.com/hide-protocol/hide`).

## 2. The one-sentence goal

Build a formally specified, verifiable, monetary-neutral foundation on which any entity
(people, organisations, AI agents, machines) can represent, own, authorize, transfer and
settle value across independent economic domains — such that it stays useful and
independently implementable even if its original creators disappear.

## 3. Repository map

```
uvo/
├── README.md                          ← this file
├── AGENTS.md                          ← the first file an agent reads
├── Cargo.toml / rust-toolchain.toml   ← the Rust workspace (MSRV 1.88; unsafe forbidden)
├── crates/                            ← 17 crates: uvo-types … uvo-storage
├── apps/uvo-cli                       ← genesis, conformance run/verify, state commitment
├── apps/uvo-node                      ← local experimental HTTP service (no network)
├── spec/                              ← the normative specification, indexed by spec/registry.json
├── conformance/                       ← frozen vectors + the differential harness
│   ├── harness/run.mjs                ← runs every implementation against every vector
│   ├── implementations/independent-js ← an independent implementation; imports no uvo-* crate
│   ├── implementations/independent-go ← an independent implementation; imports no uvo-* crate
│   └── implementations/independent-python ← an independent implementation; imports no uvo-* crate
├── sdk/                               ← node, python, go, wasm
├── formal/tla                         ← the TLA+ transition model (+ its TLC config)
├── fuzz/                              ← cargo-fuzz targets and a seeded corpus
├── benchmarks/                        ← throughput / latency / state growth
├── docs/                              ← plan, limitations, invariants-status, threat & trust models
├── governance/                        ← contribution levels and recorded decisions
├── site/                              ← the Astro documentation site
├── research/                          ← evidence-backed research reports (READ THESE FIRST)
│   ├── hide-inventory.md              ← what HIDE implements + gaps (VERIFIED, file:line)
│   ├── codai-inventory.md             ← Codwen integration seams + gaps
│   ├── axiom-inventory.md             ← Axiom relevance (prior art, not a dependency)
│   ├── standard-inventory.md          ← Codwen Standard onboarding recipe
│   ├── web-research.md                ← external standards (NIST/MiCA/ILP/DID/AP2/…)
│   └── provenance/                    ← the concept conversation + the kickoff prompt, unedited
└── cross-repo-docs/                   ← documentation/decisions landed in sibling repos
    ├── LANDING-MANIFEST.md            ← where each document is, per repo
    ├── LANDING-BRIEF.md               ← what it takes to land each one, and whose call it is
    ├── HIDE/…  axiom/…  standard/…  codai/…
```

## 4. Non-negotiable principles (from the concept)

- No mandatory native currency. No mandatory blockchain. No mandatory dependency on
  DEZUX / Codwen / Kodwen / any vendor.
- All economic state transitions are **deterministic and independently verifiable**.
- No unauthorized creation, destruction or duplication of value.
- **AI never holds implicit economic authority** — every delegated authority is
  explicitly scoped, bounded, revocable and verifiable.
- Cryptographic agility and long-term continuity.
- Normative specifications are public; at least **two independent implementations**
  must agree on the same valid/invalid vectors before 1.0.

## 5. How to build and verify it right now

```sh
cargo test --workspace                                     # units + INV-01..INV-20 + property tests
cargo run -p uvo-cli -- genesis                            # the Genesis scenario; prints the conservation proof
node conformance/harness/run.mjs --require-complete         # every implementation, every frozen vector
cargo +nightly fuzz run canonical_decode -- -runs=100000    # the fuzz targets
```

Read `docs/00-master-plan.md` for the plan of record and `docs/02-parallel-build-plan.md` for
how the build was parallelised. Read `docs/limitations.md` **before** claiming any property of
this code: it lists every property that is not proven. `research/provenance/` keeps the original
concept conversation and the kickoff prompt that started the build, unedited.

## 6. Licensing & governance (proposed, not final)

- Reference implementation: **Apache-2.0**.
- Specifications: public, implementable independently (licence to be decided).
- Governance: merit-based, pluralistic; no token-voting over the standard.
- The name **"UVO" is provisional** — legal clearance in Nice classes 9/36/42 is
  required before public branding. A reading of the public registers on 2026-12-11
  could not confirm the earlier "Kia collision" claim; the evidence is
  `docs/legal/trademark-search-OWN-1.md`.

## 7. What must NOT be built during the Genesis phase

No speculative token, no presale, no public financial mainnet, no real-asset custody,
no promises of yield. Genesis is a **local, deterministic economic engine** proven by
tests and conformance vectors first.

This is a statement about **this repository**, and it is unaffected by the project's longer-term
monetary scope, which the owner settled on 2026-12-07: the *standard* must not forbid a deployment
from issuing a native asset, while the *reference implementation* issues nothing. The record is
`governance/DECISIONS.md` **GD-0002** (rationale and prerequisites in
`docs/decisions/0002-native-asset-profile.md`): before any coin exists there must be a MiCA
classification and a legal opinion, and none of that is engineering work.
