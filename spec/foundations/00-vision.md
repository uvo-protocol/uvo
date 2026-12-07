# UVO-0000 — Vision and Scope

- **ID:** UVO-0000
- **Status:** draft
- **Crate(s):** none (foundational; implemented across `uvo-types`, `uvo-state`,
  `uvo-execution`)
- **Depends on:** nothing
- **Invariants:** frames INV-01 … INV-20

## 1. What UVO is

UVO — **Universal Value Object** — is a standard for a value *object* and its
authorized, verifiable **state transitions**, plus a deterministic economic
instruction set, economic domains, settlement, and scoped **mandates** for
autonomous agents. It defines:

- an abstract **value model** (`E = (e, v, r, a, t, p, c)`; see UVO-0001);
- an authoritative **state** `S` and the authorized change `T : S → S'` guarded
  by `Valid(S, T)` (see UVO-0001b);
- a **layered architecture** in which each layer can be deployed, specified and
  evolve independently;
- **twenty invariants** (INV-01 … INV-20) that are the normative core — every
  other statement in the specification refines or serves one of them.

A conforming implementation is one that accepts exactly the transitions these
invariants accept and rejects exactly the ones they reject, byte-for-byte, as
frozen by the conformance vectors under `conformance/`.

## 2. What UVO is not

- **Not a currency.** UVO privileges no unit of account. "TEST", "EUR", "USD",
  a loyalty point and a kilowatt-hour are all *asset classes*
  (`uvo_value::AssetClass`); the standard assigns none of them a special status.
- **Not a blockchain, and not "a faster blockchain".** There is no mandatory
  chain, no mandated consensus, no required token.
- **Not an identity system.** Identity and cryptography are consumed from a
  separate layer (in the Genesis reference, HIDE). UVO adds no cryptographic
  primitive of its own.
- **Not a smart-contract VM.** The instruction set is a *closed registry* of
  declarative operations (UVO-0005), not arbitrary executable code.
- **Not a custody or settlement product.** Genesis launches no token, no
  network and no custody (see `docs/limitations.md`).
- **Not owned by any vendor.** No company, including Dezux, owns or gates the
  standard; see §4.

## 3. Independence

UVO is *implementation-neutral* along three axes:

1. **No mandatory currency.** The value model is monetary-neutral: it names an
   `AssetClassId`, never a fiat currency or a coin. Monetary policy, if any, is
   an adopter's decision, not a protocol default (UVO-0011).
2. **No mandatory blockchain.** The same object format and the same transition
   function run on a **local registry**, inside a **bank**, in a **federated
   network**, or in a **public decentralised network**. Only the guarantees
   differ (UVO-0007, UVO-0008); the object and the state do not.
3. **No mandatory vendor.** The standard is defined by conforming
   implementations, not by an author (see `GOVERNANCE.md`). HIDE is the identity
   layer of the *reference* profile (UVO-0004); a profile may substitute another
   identity layer that satisfies the same adapter contract.

**Codwen is the first _adopter_, not the owner.** Codwen implements UVO and
runs the Genesis experiment; an adopter never owns the standard (glossary:
*Adoption*). The target — "Standard Ready" — is that **UVO exists without
Dezux**: at least two independent implementations that agree on every frozen
vector (`docs/00-master-plan.md` § 11).

## 4. The layered architecture

UVO is layered so that a local ledger needs only a few layers, and so that no
layer's guarantee is silently assumed by another.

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

Genesis is a **single-writer local engine**: it exercises Object, State,
Transition, Ledger (local) and local Settlement, and it deliberately stops
before Consensus, Network and Markets. Those three layers are *specified* (see
UVO-0007, UVO-0008, UVO-0012, UVO-0015) and **not built** — the absence is a
property of the profile, recorded in `docs/limitations.md`, not an omission.

The owned-vs-shared decision (which object classes need ordering) is a
per-object-class choice retired to UVO-0006; it determines the whole performance
and threat profile and is therefore stated, never implied.

## 5. The UVO niche

No existing monetary-neutral, domain-independent specification composes, in one
normative document, all five of:

1. a cryptographic **identity** model (who is authorised now);
2. an abstract **value model** (what a value object is, id-derived);
3. a deterministic **instruction set** (authorized transitions `F(S,T)=S'`);
4. **cross-domain finality** (how value and authority cross a domain boundary);
5. **agent mandates** (scoped, bounded, revocable authority for autonomous
   agents that is enforced by the protocol, not by the model).

Each part exists in isolation elsewhere — object models, payment-authz schemes,
session-key standards, value-transfer ledgers. UVO is the **composition** under
one set of invariants, with the boundary between "the standard" and "the
infrastructure" drawn explicitly (§4), and with an honest statement of what is
*not* proven (`docs/limitations.md`). That composition, not any single feature,
is the niche.

## 6. Scope of this document

This document fixes vocabulary, independence and layering. It specifies **no**
encoding, no identifier derivation and no transition rule. Those are normative
in UVO-0001 (value model), UVO-0001b (state and invariants), UVO-0002 (binary)
and UVO-0005 (instruction set); a contradiction with `docs/invariants-status.md`
resolves **in favour of the invariants**.

## References

- Value model: `spec/foundations/01-value-model.md` (UVO-0001).
- State, transition and the invariants: `spec/foundations/02-state-and-invariants.md`
  (UVO-0001b), `docs/invariants-status.md`.
- Layering and build order: `docs/00-master-plan.md` § 2, § 5.
- What is not demonstrated: `docs/limitations.md`.
- Vocabulary: `docs/glossary.md`.
- Types: `crates/uvo-types` (`AssetClassId`, `ObjectId`, `EntityId`, `Quantity`).
