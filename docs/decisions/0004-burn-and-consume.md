# GD-0004 — `BURN` and `CONSUME` are engine instructions

- **ID:** GD-0004 (normative; see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-08
- **Status:** accepted
- **Decided by:** the maintainers of the reference implementation. The semantics
  are not new: they follow from the quantity law's `B` term (UVO-0001b), the
  accounting profile's rule R5 (UVO-0018b) and the rights model's `Consume` right
  (UVO-0006 §6). This record makes them a built instruction pair and binds them to
  code, tests and frozen vectors.
- **Affects:** `../../spec/execution/instructions.md` (UVO-0005),
  `../../spec/registry.json` (UVO-0005 `build`),
  `../../spec/foundations/02-state-and-invariants.md` (UVO-0001b),
  `../../spec/economy/monetary-models.md` (UVO-0011),
  `../../spec/economy/accounting.md` (UVO-0018b),
  `../../spec/value/objects.md` (UVO-0006),
  `../../docs/limitations.md` and its site mirror `../../governance/LEVELS.md`

## Decision

The economic instruction set gains **two** instructions, `BURN` and `CONSUME`,
each with its own `TxBody` variant, applier, wire discriminant and conformance
vector. UVO-0005 previously reserved both names as **specified-not-built**; they
are now **implemented**. Both destroy value objects, so both lower the class's
supply — they are the `B > 0` case of the quantity law `Q_out = Q_in + I − B`
(INV-01). They are kept distinct because they differ in **who may act**, which is
the only thing that distinguishes them.

| Instruction | Body | Kind | Who MUST authorise | Effect |
|---|---|---|---|---|
| **BURN** | `Burn { objects }` | `7` | a signer that **is the asset class's issuer** | every covered object becomes `Spent`; the class's supply falls by their sum |
| **CONSUME** | `Consume { objects }` | `8` | a signer that **is the common owner** of the covered objects | every covered object becomes `Spent`; the class's supply falls by their sum |

Both run a shared precondition over the covered objects, then their own authority
check, then mark the objects spent. There are no outputs.

## Why this shape

**BURN is the issuer's act — the mirror of ISSUE.** UVO-0005 §4.2 gates `Issue`
on the asset class's declared issuer (INV-04); the accounting profile's rule R5
(UVO-0018b) says a burn posts `−amount` to the holder's asset account **and**
`+amount` to the *issuer's liability* account. Burning therefore shrinks the
issuer's liability, which is the issuer's monetary act and nobody else's. So BURN
requires a signer that is the class's issuer, exactly as ISSUE does.

**CONSUME is the owner's act — the `Consume` right over an owned object.**
UVO-0006 §6 defines `Right::Consume` (code `1`) as "consume (burn) the object" and
says a right is held by the object's owner and is "never implicit". CONSUME
requires a signer that is the object's common owner. A delegate path (a mandate
granting `Consume`) is deliberately **not** built here: the mandate model in this
phase grants `Transfer` only, and adding a second path would widen the authority
surface without a vector to justify it. It is a later specification, like `REDEEM`.

**Why not one instruction.** If both were "destroy", the registry would have two
names for one transition — which UVO-0005 §1.1 forbids for aliases. They are not
aliases: the set of signers who may authorise them is different, and that
difference is exactly what an authorisation rule is. Merging them would let an
owner burn supply (an issuer act) or an issuer consume a holder's right (an owner
act), each unauthorised.

## Preconditions (both), evaluated in this order

1. `objects` MUST be non-empty — else `ObjectNotFound` (mirroring `LOCK`, §4.5).
2. Every object MUST exist in the state — else `ObjectNotFound`.
3. Every object's `domain` MUST equal the state's domain — else `DomainMismatch`
   (INV-20: an object is consumed only in its own domain).
4. Every object MUST be `Unspent` — else `DoubleSpend` (INV-02).
5. No covered object MAY carry an **active** lock — else `ObjectLocked` (INV-13).
   A lock reference that names a lock absent from the state is treated as
   **active** (fail-closed), matching `apply_transfer`.

BURN additionally: every object MUST share **one** asset class (`AssetClassMismatch`
otherwise, INV-14); the class MUST be known (`UnknownAsset`); it MUST declare an
issuer, and a signer MUST be that issuer (`UnauthorizedBurn` otherwise).

CONSUME additionally: every object MUST share **one** owner (`NoAuthority`
otherwise); a signer MUST be that owner (`NoAuthority` otherwise). CONSUME does
**not** require a single asset class: an owner extinguishes value it holds,
whatever the class.

A new rejection code, **`UnauthorizedBurn`**, names the BURN-authority failure
(`RejectionCode::UnauthorizedBurn`). CONSUME reuses `NoAuthority`.

## Authorization is deny-by-default

Nothing here grants a right implicitly. A BURN with no signer that is the issuer
is refused; a CONSUME with no signer that is the owner is refused; both leave the
state untouched (atomicity, INV-06). The new code is the only new vocabulary; it
maps to INV-04 (a supply change the issuer did not authorise).

## Wire format

Both bodies encode as a canonical CBOR map of length 2 — key `1` is the
instruction kind, key `2` is the covered object vector:

```
BURN    kind 7:  { 1: 7, 2: [ObjectId, ...] }
CONSUME kind 8:  { 1: 8, 2: [ObjectId, ...] }
```

`ObjectId` is a 32-byte byte string. Because the kind is `TxBody::instruction() as
u64`, the derived `Instruction` and the wire discriminant stay one source. An
independent implementation MUST derive the instruction the same way and MUST
reject a body whose map length is not `1 + field_count`.

## What this decision does NOT change

- It ships **no coin, no network and no custody** (D9 stands; GD-0002 is about the
  standard only).
- It adds **no external read and no clock**: `F(S,T)=S'` is unchanged (INV-05).
- It does **not** build the accounting profile. The engine destroys the objects;
  the journal entries rule R5 describes are UVO-0018b's mapping, still unbuilt.
- It does **not** build `REDEEM`, `EXCHANGE`, `SETTLE`, `LEASE`, `LEND`, `PLEDGE`,
  `PROVE` or `ATTEST`. They remain specified-not-built, and the engine MUST still
  refuse them.

## Evidence (VERIFIED 2026-12-08)

- **Code.** `crates/uvo-transaction` (`Instruction::Burn`/`Consume`, `TxBody::Burn`/
  `Consume`, kinds 7 and 8) and `crates/uvo-execution` (`apply_burn`,
  `apply_consume`, `resolve_destroyable`, `RejectionCode::UnauthorizedBurn`).
- **Tests.** `crates/uvo-execution/tests/invariants.rs` carries a positive and a
  negative test per instruction, each named after the mutant it kills; the
  transaction mutation-coverage test round-trips both new bodies and both new
  discriminants.
- **Mutation gate.** `node scripts/check-mutants.mjs` and
  `node scripts/check-mutants-surfaces.mjs` stay green: every new mutant is killed
  by a test, with no exclusion.
- **Conformance.** Two frozen vectors are added — `conformance/vectors/encoding-bodies.json`
  (the canonical bytes of the two bodies) and `conformance/scenarios/burn-consume.json`
  (every acceptance and refusal, with the supply arithmetic). All **three**
  implementations (Rust reference, independent JS, independent Go) reproduce them:
  `node conformance/harness/run.mjs --require-complete` prints `CONFORMANCE OK`.

## Consequences

- `spec/registry.json` UVO-0005 `build` moves `partial → implemented`; its `status`
  (document maturity) was already `implemented` and is unchanged.
- `docs/limitations.md` no longer lists `BURN`/`CONSUME` as unbuilt.
- `governance/LEVELS.md` level 8 (Economic Ready) loses the `BURN`/`CONSUME` clause
  from its "why not met"; the remaining criteria (a chosen monetary policy, metered
  settlement) keep the level **Not met**.
