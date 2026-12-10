# GD-0011 — `PROVE` becomes an engine instruction

**Date:** 2026-12-10
**Status:** accepted
**Supersedes:** nothing. Extends the instruction registry of `UVO-0005`
(`spec/execution/instructions.md`) from fifteen to **sixteen** entries, and
leaves `SETTLE` as the only reserved, unbuilt name.
**Related:** GD-0004 (BURN/CONSUME), GD-0005 (REDEEM), GD-0006 (EXCHANGE),
GD-0007 (LEASE), GD-0008 (PLEDGE), GD-0009 (LEND), GD-0010 (ATTEST).

## What changed

`PROVE` was the last name in `UVO-0005` §1.1's reserved-but-unbuilt list apart
from `SETTLE`. This record writes the transition and builds it:

- a `TxBody::Prove` variant with wire discriminant **15** and a canonical CBOR
  body of map length 2 (`kind`, `attestation`);
- an applier, `uvo_execution::apply_prove`;
- one rejection code, `AttestationNotFound`;
- a frozen scenario (`conformance/scenarios/prove.json`), a frozen encoding case
  (`txbody-prove-one-attestation`) and engine invariant tests.

**No new state field.** A proof records nothing, so this slice does not touch the
state encoding — the first of this family that does not.

## The transition

1. **Preconditions, in order.** The named attestation MUST be in the state's
   attestations registry (`AttestationNotFound`); and a signer MUST be **the
   attester named by that record** (`NoAuthority`).
2. **Effect.** None. `apply_prove` takes the state and the transaction and no
   next state, because there is nothing to write. The presentation is the
   transaction itself: it enters the applied set and the sequence number like any
   accepted transaction, and that is all.

## Why it is its own instruction

It differs from `ATTEST`, its closest neighbour, in the direction that matters:

| | writes a record | repeatable | authority over |
|---|---|---|---|
| `ATTEST` | yes (the registry) | no (`AttestationExists`) | a statement being *created* |
| `PROVE` | **no** | **yes** | a statement already *made* |

§1.1 counts a registry entry as one transition with its own authorization rule and
its own body shape. `PROVE` has both: its authority is read from a record rather
than from the body (so the body names no parties and no attester), and its body
is the shortest in the registry. No existing instruction can express it — a
second `ATTEST` of the same triple is refused, and every other instruction moves
or freezes value.

## Consequences

- **The instruction count is now sixteen.** Every document that stated "fifteen"
  states sixteen, and `PROVE` moves out of the *specified-not-built* list, which
  now reads `SETTLE` **only**. `SETTLE` stays deliberately unbuilt: it is a
  finality-layer predicate, not an engine transition (GD-0006).
- **Nothing is recorded, so nothing can be double-spent and nothing need be
  guarded against repetition.** This is the one instruction where "idempotent"
  is not a property to be argued for but the absence of any state to change.
- **Verification is the point.** The pair ATTEST/PROVE is what lets a verifier
  distinguish *"this identity said X"* (a registry entry, recorded once, with an
  attester that cannot be forged) from *"this identity is showing that it said
  X"* (a presentation, which costs nothing and can be repeated). Neither is
  meaningful without the other, which is why they were built as consecutive
  slices rather than one instruction with a flag.

## Evidence

- `crates/uvo-transaction/src/lib.rs` — `Instruction::Prove` (15), the
  `TxBody::Prove` codec.
- `crates/uvo-execution/src/lib.rs` — `apply_prove` and `AttestationNotFound`.
- `crates/uvo-execution/tests/invariants.rs` — the PROVE family (INV-03), each
  test named after the mutant it kills.
- `conformance/scenarios/prove.json` and the `txbody-prove-one-attestation` case
  in `conformance/vectors/encoding-bodies.json`, agreed by all three
  implementations (Rust reference, independent JS, independent Go).
