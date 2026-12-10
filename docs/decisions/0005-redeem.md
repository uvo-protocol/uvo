# GD-0005 — `REDEEM` is an engine instruction

- **ID:** GD-0005 (normative; see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-10
- **Status:** accepted
- **Decided by:** the maintainers of the reference implementation. The semantics
  are not new: they follow from the `Redeem` right of the value model (UVO-0006
  §6), the quantity law's `B` term (UVO-0001b) and the accounting profile's rule
  R5 (UVO-0018b). This record makes the reserved name a built instruction and
  binds it to code, tests and frozen vectors.
- **Affects:** `../../spec/execution/instructions.md` (UVO-0005),
  `../../spec/value/objects.md` (UVO-0006 §6, §8.1), `../../spec/registry.json`
  (UVO-0005 `build`), `../../docs/limitations.md` and its site mirror,
  `../../governance/LEVELS.md` (level 8)

## Decision

The economic instruction set gains one instruction, `REDEEM`, with its own
`TxBody` variant, applier, wire discriminant (`9`) and conformance vectors.
UVO-0005 previously reserved the name as **specified-not-built**; it is now
**implemented**. A redemption returns a claim to its issuer, so it lowers the
class's supply — it is the `B > 0` case of the quantity law `Q_out = Q_in + I − B`
(INV-01). It is kept distinct from `BURN` and `CONSUME` because it differs in
**who must authorise it**, which is the only thing that distinguishes these
destroy-class instructions.

| Instruction | Body | Kind | Who MUST authorise | Effect |
|---|---|---|---|---|
| **REDEEM** | `Redeem { objects }` | `9` | a signer that **is the common owner** of the covered objects **and** a signer that **is the asset class's issuer** | every covered object becomes `Spent`; the class's supply falls by their sum |

It runs the shared destroyable precondition, then its own authority checks, then
marks the objects spent. There are no outputs.

## Why this shape

**A redemption is a two-sided discharge of a claim.** The holder surrenders the
claim; the issuer accepts it back, retiring its liability. This is the meaning of
the `Redeem` right of UVO-0006 §6 — "redeem a claim the object represents". A
claim names a counterparty, so the class MUST declare an issuer; a class with no
issuer has nothing to redeem.

**REDEEM is joint, unlike BURN and CONSUME.** GD-0004 distinguished BURN (issuer
only) from CONSUME (owner only) by *who may act*. REDEEM is a third authority:
**neither alone suffices**. An owner acting alone cannot force an issuer to
honour a claim it did not accept; an issuer acting alone cannot take a holder's
claim away. So `REDEEM` requires a signer that is the common owner (the `Redeem`
right) **and** a signer that is the issuer (who honours it) — distinct from both
BURN and CONSUME.

**Why not an alias of CONSUME.** If REDEEM were "an owner destroy", the registry
would have two names for one transition — which UVO-0005 §1.1 forbids. It is not
an alias: the set of signers who may authorise it differs (owner + issuer, versus
owner alone for CONSUME, issuer alone for BURN), and that difference is exactly
what an authorisation rule is.

## Preconditions, evaluated in this order

1. `objects` MUST be non-empty — else `ObjectNotFound` (mirroring `LOCK`, §4.5).
2. Every object MUST exist — else `ObjectNotFound`.
3. Every object's `domain` MUST equal the state's domain — else `DomainMismatch`
   (INV-20).
4. Every object MUST be `Unspent` — else `DoubleSpend` (INV-02).
5. No covered object MAY carry an **active** lock — else `ObjectLocked` (INV-13).
   A lock reference that names a lock absent from the state counts as active
   (fail-closed), matching `apply_transfer`.

Then, for REDEEM itself:

6. Every object MUST share **one** asset class — else `AssetClassMismatch`
   (INV-14).
7. The class MUST be known — else `UnknownAsset`.
8. The class MUST declare an issuer — else `UnauthorizedRedemption`.
9. Every object MUST share **one** owner, and a signer MUST be that owner (the
   `Redeem` right) — else `UnauthorizedRedemption`.
10. A signer MUST be the class's issuer, who honours the claim — else
    `UnauthorizedRedemption`.

A new rejection code, **`UnauthorizedRedemption`**, names every REDEEM-authority
failure (no issuer, or no owner / no issuer signer, or mixed owners).

## Authorization is deny-by-default

Nothing here grants a right implicitly. A REDEEM with no signer that is the owner
is refused; a REDEEM with no signer that is the issuer is refused; a REDEEM on a
class with no issuer is refused. All leave the state untouched (atomicity,
INV-06). The new code maps to INV-04 (an issuer act) and the `Redeem` right of
UVO-0006 §6.

## Wire format

The body encodes as a canonical CBOR map of length 2 — key `1` is the instruction
kind, key `2` is the covered object vector:

```
REDEEM kind 9:  { 1: 9, 2: [ObjectId, ...] }
```

`ObjectId` is a 32-byte byte string. Because the kind is
`TxBody::instruction() as u64`, the derived `Instruction` and the wire
discriminant stay one source. An independent implementation MUST derive the
instruction the same way and MUST reject a body whose map length is not
`1 + field_count`.

## What this decision does NOT change

- It ships **no coin, no network and no custody** (D9 stands; GD-0002 is about
  the standard only).
- It adds **no external read and no clock**: `F(S,T)=S'` is unchanged (INV-05).
- It does **not** build the accounting profile. The engine spends the objects; the
  journal entries rule R5 describes are UVO-0018b's mapping, still unbuilt.
- It does **not** build `LEASE`, `LEND`, `PLEDGE`, `EXCHANGE`/`SWAP`, `PROVE`,
  `ATTEST` or `SETTLE`. They remain specified-not-built, and the engine MUST
  still refuse them.

## Evidence (VERIFIED 2026-12-10)

- **Code.** `crates/uvo-transaction` (`Instruction::Redeem`, `TxBody::Redeem`,
  kind 9), `crates/uvo-execution` (`apply_redeem`,
  `RejectionCode::UnauthorizedRedemption`) and `apps/uvo-cli` (`conformance`:
  the `redeem` scenario op builds a `Redeem` body).
- **Tests.** `crates/uvo-execution/tests/invariants.rs` carries a positive and a
  negative test per rule, each named after the mutant it kills; the transaction
  mutation-coverage test round-trips the new body and the new discriminant.
- **Mutation gate.** `node scripts/check-mutants.mjs` stays green: every new
  mutant in `crates/uvo-execution/src/lib.rs` and `crates/uvo-transaction/src/lib.rs`
  is killed by a test, with no exclusion.
- **Conformance.** Two frozen vectors are added — a `Redeem` body in
  `conformance/vectors/encoding-bodies.json` and the scenario
  `conformance/scenarios/redeem.json` (every acceptance and refusal, with the
  supply arithmetic). All **three** implementations (Rust reference, independent
  JS, independent Go) reproduce them:
  `node conformance/harness/run.mjs --require-complete` prints `CONFORMANCE OK`.

## Consequences

- `spec/registry.json` UVO-0005 keeps `status` and `build` both `implemented`
  (the instruction set was already `implemented`; REDEEM adds one more entry).
- `docs/limitations.md` no longer lists `REDEEM` as unbuilt and reads "ten"
  instructions; its site mirror is updated together.
- `governance/LEVELS.md` level 8 (Economic Ready) names `REDEEM` in its exit
  criteria and its "why not met"; the remaining criteria (a chosen monetary
  policy, metered settlement, the simulation) keep the level **Not met**.
