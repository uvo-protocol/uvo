# GD-0006 — `EXCHANGE` (alias `SWAP`) is an engine instruction

- **ID:** GD-0006 (normative; see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-10
- **Status:** accepted
- **Decided by:** the maintainers of the reference implementation. The semantics
  are not new: they follow from the atomic-exchange requirement of the
  interoperability model (UVO-0012 §2.1, SR-5), the per-class quantity law
  (UVO-0001b) and the transfer authorisation rule (UVO-0006). This record makes
  the reserved name a built instruction and binds it to code, tests and frozen
  vectors. It also records the **non**-decision about `SETTLE`.
- **Affects:** `../../spec/execution/instructions.md` (UVO-0005),
  `../../spec/interoperability/settlement.md` (UVO-0012 §2.1, §10),
  `../../spec/economy/monetary-models.md` (UVO-0011 §2.4),
  `../../spec/registry.json` (UVO-0005 `build`), `../../docs/limitations.md` and
  its site mirror, `../../governance/LEVELS.md` (level 8)

## Decision

The economic instruction set gains one instruction, `EXCHANGE` (alias `SWAP`),
with its own `TxBody` variant, applier, wire discriminant (`10`) and conformance
vectors. UVO-0005 previously reserved the name as **specified-not-built**; it is
now **implemented**. An exchange couples **two legs** of value objects that
commit together or not at all. Nothing is created or destroyed, so each leg is
the `I = B = 0` case of the quantity law `Q_out = Q_in + I − B` (INV-01), applied
to its own class.

| Instruction | Body | Kind | Who MUST authorise | Effect |
|---|---|---|---|---|
| **EXCHANGE** | `Exchange { leg_a, leg_b }` | `10` | for **every input, on both legs**, a signer that is its owner **or** holds a `Transfer` mandate from that owner | every input on both legs becomes `Spent`; every output on both legs is created; supply of each class is unchanged |

Each `leg` is `{ inputs: [ObjectId], outputs: [Output] }`. Outputs carry one
**global** index across both legs (`leg_a.outputs ++ leg_b.outputs`), so a result
vector is numbered as if the two legs were concatenated.

## Why this shape

**An exchange is two transfers that must succeed together.** SR-5 asks that an
atomic swap between two independent principals be expressible as transitions that
either all commit or none commit. The engine already commits a transaction
atomically (INV-06): every applier writes into a working copy that is only
published if the whole transaction succeeds. So the honest way to build a swap is
**two legs inside one transaction**, not a new all-or-nothing primitive.

**SWAP is an alias, not a second instruction.** UVO-0005 §1.1 forbids two names
for one transition. `SWAP` and `EXCHANGE` name the same semantics — there is no
rule under which one is authorised differently from the other — so they are one
instruction with one discriminant. A registry that carried both would be
double-counting.

**Why not reuse TRANSFER.** A transfer is one asset class moving between owners
(one leg); an exchange is two classes crossing in one step, each leg conserving
its own class. A single transfer cannot express "give A, receive B, atomically"
without a conditional primitive, which is exactly what is not built. Coupling two
legs in one transaction is the minimal mechanism that delivers SR-5 locally.

**Why `SETTLE` is NOT made an instruction.** `SETTLE` appears in the same
"specified-not-built" list, but it is not an engine transition. Final settlement
is a **finality-layer predicate** — a statement that a value object is final on a
source ledger and cannot be duplicated on a destination — specified in UVO-0012
(SR-10..SR-13), UVO-0007 and UVO-0015. It cannot be a `TxBody`: a transaction
cannot, from its own inputs, observe an external ledger's finality without an
external read, which INV-05 forbids inside `F(S,T)`. Making `SETTLE` a
discriminant would either lie about what the engine proves or import a clock/oracle
the determinism model refuses. It stays specified-not-built on purpose.

## Preconditions, evaluated in this order

Shared by every leg:

1. Both legs MUST be non-empty — an empty leg is `EmptyTransfer` (`EXCHANGE` is
   two transfers).
2. Every input MUST exist — else `ObjectNotFound`.
3. Every input's `domain` MUST equal the state's domain — else `DomainMismatch`
   (INV-20).
4. Every input MUST be `Unspent` — else `DoubleSpend` (INV-02).
5. No input MAY carry an **active** lock — else `ObjectLocked` (INV-13). A lock
   reference naming a lock absent from the state counts as active (fail-closed),
   matching `apply_transfer`.

Per leg:

6. Every input of the leg MUST share **one** asset class — else
   `AssetClassMismatch` (INV-14) — and that class MUST be known — else
   `UnknownAsset`.
7. The leg MUST conserve its class: `Σ inputs = Σ outputs` — else
   `ConservationViolation` (INV-01).
8. Every output MUST name a **known** identity and a positive amount — else
  `UnknownIdentity` / `ZeroAmount`.
9. Every input MUST be authorised by its owner or by a `Transfer` mandate from
  that owner (the same rule as `apply_transfer`) — else `NoAuthority`
  (`UntrustedDevice` / `MandateDenied` on the device- and mandate-level paths).

No new rejection code is introduced: a bad leg reuses the codes the transfer path
already defines. All failures leave the state untouched (atomicity, INV-06).

## Authorization is deny-by-default

An exchange on an object the signer neither owns nor holds a `Transfer` mandate
for is refused. A mandate's spend is charged against its budget exactly as a
transfer charges it, and the two legs share one budget map, so an exchange cannot
overspend a mandate by splitting across legs. Everything is refused unless every
input on both legs is authorised.

## Wire format

The body encodes as a canonical CBOR map of length 5 — key `1` is the instruction
kind, keys `2`/`3` are the first leg's inputs/outputs, keys `4`/`5` the second
leg's:

```
EXCHANGE kind 10:  { 1: 10, 2: [ObjectId, ...], 3: [Output, ...],
                     4: [ObjectId, ...], 5: [Output, ...] }
```

`ObjectId` is a 32-byte byte string; an `Output` is the 2-entry map of UVO-0005
§5.2 (`{ owner, amount }`). An independent implementation MUST reject a body whose
map length is not `1 + field_count`.

## What this decision does NOT change

- It ships **no coin, no network and no custody** (D9 stands; GD-0002 is about
  the standard only).
- It adds **no external read and no clock**: `F(S,T)=S'` is unchanged (INV-05).
- It builds **only the local exchange**. Escrow, a *conditional* transfer and an
  exchange against an external rail are still not built (UVO-0012 §10).
- It does **not** build `LEASE`, `LEND`, `PLEDGE`, `PROVE`, `ATTEST` or `SETTLE`.
  They remain specified-not-built, and the engine MUST still refuse them.

## Evidence (VERIFIED 2026-12-10)

- **Code.** `crates/uvo-transaction` (`Instruction::Exchange`, `TxBody::Exchange`,
  `Leg`, kind 10), `crates/uvo-execution` (`apply_exchange` with `resolve_leg`
  and `authorise_leg`) and `apps/uvo-cli` (`conformance`: the `exchange` scenario
  op builds both legs).
- **Tests.** `crates/uvo-execution/tests/invariants.rs` carries a positive and a
  negative test per rule, each named after the mutant it kills; the transaction
  mutation-coverage test round-trips the new body, the `Leg` type and the new
  discriminant.
- **Mutation gate.** `node scripts/check-mutants.mjs` stays green: every new
  mutant in `crates/uvo-execution/src/lib.rs` and
  `crates/uvo-transaction/src/lib.rs` is killed by a test, with no exclusion.
- **Conformance.** Two frozen vectors are added — an `Exchange` body in
  `conformance/vectors/encoding-bodies.json` and the scenario
  `conformance/scenarios/exchange.json` (every acceptance and refusal, with the
  post-swap balances). All **three** implementations (Rust reference, independent
  JS, independent Go) reproduce them:
  `node conformance/harness/run.mjs --require-complete` prints `CONFORMANCE OK`.

## Consequences

- `spec/registry.json` UVO-0005 keeps `status` and `build` both `implemented`
  (the instruction set was already `implemented`; EXCHANGE adds one more entry).
- `docs/limitations.md` no longer lists `EXCHANGE`/`SWAP` as unbuilt and reads
  "eleven" instructions; its site mirror is updated together.
- `spec/interoperability/settlement.md` SR-5 moves from **Not built** to
  **Partially built** (the local swap is built; escrow and external rails are not).
- `governance/LEVELS.md` level 8 (Economic Ready) names `EXCHANGE` in its exit
  criteria; the remaining criteria (a chosen monetary policy, metered settlement,
  the simulation) keep the level **Not met**.
