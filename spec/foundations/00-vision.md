# UVO-0000 — Vision and Scope

- **ID:** UVO-0000
- **Status:** specified
- **Crate(s):** none (foundational; implemented across `uvo-types`, `uvo-state`,
  `uvo-execution`)
- **Depends on:** nothing
- **Invariants:** frames INV-01 … INV-20

The key words **MUST**, **MUST NOT**, **SHOULD** and **MAY** in this document are
to be interpreted as described in RFC 2119.

## 1. Definitions

Every term this document introduces is defined here; a term it names but does not
own is linked to the document that defines it.

- **UVO (Universal Value Object)** — the standard indexed by `spec/registry.json`:
  a value *object* and its authorized, verifiable **state transitions**, plus a
  deterministic economic instruction set, economic domains, settlement, and
  scoped **mandates** for autonomous agents.
- **Value object** — the unit of ownership; defined by UVO-0001
  (`uvo_value::ValueObject`).
- **State `S`** — the authoritative record of one economic domain; defined by
  UVO-0001b (`uvo_state::State`).
- **Transition `T : S → S'`** — an authorized change of state; defined by
  UVO-0001b. `T` is authorized iff `Valid(S, T)` holds.
- **Invariant** — one of the twenty properties INV-01 … INV-20 (UVO-0001b §2.3).
  An invariant is a property to prove or test, never a feature to enable.
- **Layer** — one of the eight architectural layers in §2.4. A layer is a
  boundary of responsibility; it may be *specified* while not *built*.
- **Profile** — a deployment configuration with its own guarantees and trust
  assumptions (local registry, bank, federated, public; UVO-0007). A profile
  selects which layers are present and never changes the object format or the
  transition function.
- **Genesis** — the reference profile: a single-writer local engine that launches
  no token, no network and no custody.
- **Adopter** — an ecosystem that implements UVO (e.g. Codwen). An adopter never
  owns the standard.
- **Standard** — the union of the specifications, the invariant status
  (`docs/invariants-status.md`) and the frozen conformance vectors
  (`conformance/`). Implementations define it; authors do not.
- **Frozen vector** — a byte string or a declarative operation under
  `conformance/` with a fixed expected outcome; two implementations **MUST**
  agree on all of them.
- **Conforming implementation** — defined in §2.5.
- **Normative** — a statement a conforming implementation MUST satisfy.

## 2. Normative rules

### 2.1 What UVO is

UVO **MUST** provide, and this document indexes:

- an abstract **value model** (`E = (e, v, r, a, t, p, c)`; UVO-0001);
- an authoritative **state** `S` and the authorized change `T : S → S'` guarded
  by `Valid(S, T)` (UVO-0001b);
- a **layered architecture** (§2.4) in which each layer evolves independently;
- **twenty invariants** (INV-01 … INV-20) that are the normative core — every
  other statement in the specification refines or serves one of them.

### 2.2 What UVO is not

- **Not a currency.** UVO **MUST NOT** privilege any unit of account. "TEST",
  "EUR", "USD", a loyalty point and a kilowatt-hour are all *asset classes*
  (`uvo_value::AssetClass`); the standard assigns none of them a special status.
- **Not a blockchain, and not "a faster blockchain".** There **MUST NOT** be a
  mandatory chain, a mandated consensus or a required token.
- **Not an identity system.** Identity and cryptography **MUST** be consumed
  from a separate layer (in the Genesis reference, HIDE). UVO **MUST NOT** add a
  cryptographic primitive of its own.
- **Not a smart-contract VM.** The instruction set **MUST** be a *closed
  registry* of declarative operations (UVO-0005), not arbitrary executable code.
- **Not a custody or settlement product.** Genesis launches no token, no network
  and no custody (see `docs/limitations.md`).
- **Not owned by any vendor.** No company, including Dezux, owns or gates the
  standard.

### 2.3 Independence

UVO **MUST** be implementation-neutral along three axes:

1. **No mandatory currency.** The value model is monetary-neutral: it names an
   `AssetClassId`, never a fiat currency or a coin. Monetary policy, if any, is
   an adopter's decision, not a protocol default (UVO-0011).
2. **No mandatory blockchain.** The same object format and the same transition
   function **MUST** run on a local registry, inside a bank, in a federated
   network, or in a public decentralised network. Only the guarantees differ
   (UVO-0007, UVO-0008); the object and the state do not.
3. **No mandatory vendor.** The standard **MUST** be defined by conforming
   implementations, not by an author (see `GOVERNANCE.md`). HIDE is the identity
   layer of the *reference* profile (UVO-0004); a profile **MAY** substitute
   another identity layer that satisfies the same adapter contract.

**Codwen is the first _adopter_, not the owner.** Codwen implements UVO and runs
the Genesis experiment; an adopter never owns the standard (glossary: *Adoption*).
The target — "Standard Ready" — is that **UVO exists without Dezux**: at least
two independent implementations that agree on every frozen vector
(`docs/00-master-plan.md` §11).

### 2.4 The layered architecture (normative scope)

UVO **MUST** be layered so that a local ledger needs only a few layers, and so
that no layer's guarantee is silently assumed by another. The layers below are
normative scope: the "Genesis needs it?" column states, per layer, whether the
reference profile implements it.

| Layer | Responsibility | Genesis needs it? |
|---|---|---|
| UVO Object | the value object and its ontology | YES |
| UVO State | the authoritative state of objects | YES |
| UVO Transition | authorized state changes | YES |
| UVO Ledger | recording states | YES (local) |
| UVO Consensus | conflict resolution between peers | NO (local only) |
| UVO Network | node communication | NO |
| UVO Settlement | economic finality | partial (local) |
| UVO Markets | negotiation and exchange | NO |

Genesis **MUST** exercise Object, State, Transition, Ledger (local) and local
Settlement, and **MUST** stop before Consensus, Network and Markets. Those three
layers are *specified* (UVO-0007, UVO-0008, UVO-0012, UVO-0015) and **not
built**; the absence is a property of the profile, recorded in
`docs/limitations.md`, not an omission.

The owned-vs-shared decision (which object classes need ordering) is a
per-object-class choice retired to UVO-0006; it determines the whole performance
and threat profile and **MUST** therefore be stated, never implied.

### 2.5 Conforming implementation

A **conforming implementation** of UVO **MUST** accept exactly the transitions
the invariants accept and **MUST** reject exactly the ones they reject,
**byte-for-byte**, as frozen by the conformance vectors under `conformance/`. In
full:

- it **MUST** map every logical value to the one canonical byte string of UVO-0002
  and read it back to the same value;
- it **MUST** refuse every byte string that is not already canonical, including
  every case in `conformance/vectors/rejections.json`;
- for every operation in `conformance/scenarios/*.json` it **MUST** produce the
  expected outcome — the transaction is accepted, or it is refused with the same
  `RejectionCode` the vector names;
- when an invariant is parameterised (a limit, a scope, an expiry), it **MUST**
  enforce the stated parameter. A lighter parameter is a *different,
  non-conforming profile*, not a valid implementation of this one.

### 2.6 The UVO niche

No existing monetary-neutral, domain-independent specification composes, in one
normative document, all five of: (1) a cryptographic **identity** model (who is
authorised now); (2) an abstract **value model** (what a value object is,
id-derived); (3) a deterministic **instruction set** (authorized transitions
`F(S,T)=S'`); (4) **cross-domain finality** (how value and authority cross a
domain boundary); (5) **agent mandates** (scoped, bounded, revocable authority
for autonomous agents, enforced by the protocol, not by the model). Each part
exists in isolation elsewhere; UVO is the **composition** under one set of
invariants, with the boundary between "the standard" and "the infrastructure"
drawn explicitly (§2.4). That composition, not any single feature, is the niche.

## 3. Refusals

A conforming implementation **MUST** refuse each of the following; accepting any
one of them makes it non-conforming.

| Condition | What MUST happen |
|---|---|
| A transition the invariants reject (INV-01 … INV-20) | Refused, with a typed rejection (UVO-0001b §3). |
| A byte string that is not canonical CBOR (UVO-0002) | Refused by the decoder (`NonCanonical` / `Malformed`). |
| A transaction whose `domain` differs from the state's | Refused `DomainMismatch` (INV-10). |
| A transaction whose `id` is already in `S.applied` | Refused `Replay` (INV-12). |
| A profile claiming a guarantee of a layer it does not implement (Consensus, Network, Markets, non-local Settlement) | Refused as a conformance claim; the gap **MUST** be listed in `docs/limitations.md`. |
| An implementation that disables or weakens an invariant to pass its own tests | Non-conforming; a lighter parameter is a distinct profile, not this standard. |

The enumerated per-instruction rejection codes are in UVO-0001b §3.

## 4. Worked example

Two frozen vectors and one scope claim, all concrete.

1. **Acceptance (encoding).** Vector `uint-24` is the value `24`; its canonical
   bytes are `1818`. A conforming implementation MUST emit `1818` and read `1818`
   back to `24`.
2. **Refusal (encoding).** Vector `non-shortest-uint-24` is the byte string
   `1800` — the value `24` written with a one-byte argument. That is **not** the
   canonical form of anything (canonical is `1818`), so a conforming
   implementation MUST refuse it. An implementation that accepts `1800` is
   non-conforming: it breaks the byte-for-byte bijection on which every signature
   (INV-07) depends.
3. **Scope claim (refusal).** The Genesis profile implements no consensus. An
   implementation that answers "which transaction wins a conflict" by anything
   other than "the single writer's order" is claiming a UVO Consensus guarantee
   that does not exist; the claim MUST be refused and the gap recorded in
   `docs/limitations.md`.

## 5. Testability

The document is falsified by the conformance gate. The exact command is:

```powershell
node conformance/harness/run.mjs --require-complete
```

The assertions a future test MUST make (all three hold, or this document is
false):

1. `conformance/harness/implementations.json` lists **at least two**
   implementations; `--require-complete` fails if fewer are registered.
2. Every case in `conformance/vectors/encoding.json`, `.../rejections.json` and
   `conformance/scenarios/*.json` is matched by **every** listed implementation.
3. The scope claims of §2.2/§2.4 are not contradicted by an implemented layer:
   `rg -n "consensus|network" crates/ apps/` finds no consensus or network code
   while §2.4 marks those layers "NO".

There is no executable assertion for a document that fixes vocabulary; until the
harness runs, the claims here are statements of intent, not verified facts.

## 6. Scope of this document

This document fixes vocabulary, independence and layering. It specifies **no**
encoding, no identifier derivation and no transition rule. Those are normative in
UVO-0001 (value model), UVO-0001b (state and invariants), UVO-0002 (binary) and
UVO-0005 (instruction set); a contradiction with `docs/invariants-status.md`
resolves **in favour of the invariants**.

## References

- Value model: `spec/foundations/01-value-model.md` (UVO-0001).
- State, transition and the invariants: `spec/foundations/02-state-and-invariants.md`
  (UVO-0001b), `docs/invariants-status.md`.
- Layering and build order: `docs/00-master-plan.md` §2, §5.
- What is not demonstrated: `docs/limitations.md`.
- Vocabulary: `docs/glossary.md`.
- Types: `crates/uvo-types` (`AssetClassId`, `ObjectId`, `EntityId`, `Quantity`).
