# UVO Protocol — Universal Value Object

> **Any value. Any entity. Any economy.**
> An open, implementation-neutral standard for representing, owning, authorizing,
> transferring, exchanging and settling value across independent economic domains.

Status: **Concept v0.1 → Genesis (research + engineering phase)**. Nothing here is
validated, audited, or production-ready. This repository is **not** a token, a chain,
or a money service.

---

## 1. What this repository is

`E:\gh\uvo` is the home of the **UVO project**: the specification, the research
dossier, the plan, and (soon) the Rust reference implementation. It is deliberately
**independent** of Codwen/DEZUX: Codwen is planned to be the *first ecosystem to adopt
it*, not its owner.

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
├── PROMPT-NEW-CHAT.md                 ← the kickoff prompt for the build chat
├── docs/
│   ├── 00-master-plan.md              ← consolidated plan (goal, phases, invariants, DoD)
│   ├── 01-research-synthesis.md       ← what the 5 research reports concluded
│   └── 02-parallel-build-plan.md      ← wave/subagent plan, one writer per file
├── research/                          ← raw, evidence-backed research (READ THESE FIRST)
│   ├── hide-inventory.md              ← what HIDE implements + gaps (VERIFIED, file:line)
│   ├── codai-inventory.md             ← Codwen integration seams + gaps
│   ├── axiom-inventory.md             ← Axiom relevance (prior art, not a dependency)
│   ├── standard-inventory.md          ← Codwen Standard onboarding recipe
│   └── web-research.md                ← external standards (NIST/MiCA/ILP/DID/AP2/…)
└── cross-repo-docs/                   ← documentation/decisions to LAND in sibling repos
    ├── LANDING-MANIFEST.md            ← exact target path per file + landing rules
    ├── HIDE/…                          ← docs/integrations/uvo.md
    ├── axiom/…                         ← docs/adr/0002, 0003
    ├── standard/…                      ← docs/integrations/uvo.md
    └── codai/…                         ← docs/decisions/0008-uvo-adoption.md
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

## 5. How to use this repository right now

1. Read `docs/00-master-plan.md` (what to build, in what order).
2. Read `docs/01-research-synthesis.md` (what is reusable, what is missing, what is risky).
3. Read `docs/02-parallel-build-plan.md` (how to parallelise the build).
4. Paste `PROMPT-NEW-CHAT.md` into a **fresh chat** to start the build.

## 6. Licensing & governance (proposed, not final)

- Reference implementation: **Apache-2.0**.
- Specifications: public, implementable independently (licence to be decided).
- Governance: merit-based, pluralistic; no token-voting over the standard.
- The name **"UVO" is provisional** — it collides with Kia's automotive mark; legal
  clearance in Nice classes 9/36/42 is required before public branding.

## 7. What must NOT be built during the Genesis phase

No speculative token, no presale, no public financial mainnet, no real-asset custody,
no promises of yield. Genesis is a **local, deterministic economic engine** proven by
tests and conformance vectors first.
