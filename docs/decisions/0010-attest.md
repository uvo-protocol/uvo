# GD-0010 — `ATTEST` becomes an engine instruction

**Date:** 2026-12-10
**Status:** accepted
**Supersedes:** nothing. Extends the instruction registry of `UVO-0005`
(`spec/execution/instructions.md`) from fourteen to **fifteen** entries.
**Related:** GD-0004 (BURN/CONSUME), GD-0005 (REDEEM), GD-0006 (EXCHANGE),
GD-0007 (LEASE), GD-0008 (PLEDGE), GD-0009 (LEND).

## What changed

`ATTEST` was one of the names `UVO-0005` §1.1 listed as *specified-not-built*: it
appeared in the seed vocabulary and in the registry as a reservation, with no
normative text, no `TxBody` variant and no applier. This record writes the
transition and builds it:

- a `TxBody::Attest` variant with wire discriminant **14** and a canonical CBOR
  body of map length 4 (`kind`, `attester`, `subject`, `digest`);
- an applier, `uvo_execution::apply_attest`;
- a state field, `State.attestations`, a map keyed by a hash of the triple;
- a record type, `uvo_state::Attestation`, with `Attestation::derive_id`;
- one rejection code, `AttestationExists`;
- a frozen scenario (`conformance/scenarios/attest.json`), a frozen encoding case
  (`txbody-attest-one-entity`) and engine invariant tests.

## The transition

1. **Preconditions, in order.** The `attester` MUST be a known identity
   (`UnknownIdentity`); the `subject` MUST be a known identity
   (`UnknownIdentity`); a signer MUST be the attester (`NoAuthority`); and the
   triple MUST NOT already be recorded (`AttestationExists`).
2. **Effect.** `{attester, subject, digest}` is inserted under
   `Attestation::derive_id(attester, subject, digest)`, a tagged hash of the
   triple. Nothing else in the state changes: no balance, no supply, no lock, no
   loan, no object.

## Why it is its own instruction

It differs from every other entry in the registry in two ways at once:

- **Its subject is an identity, not an object.** Every other instruction names
  value objects (or a mandate); an attestation names a `subject` identity and
  carries an opaque `digest`. Nothing is named, spent, moved or encumbered.
- **It records a statement rather than a transfer.** There is no quantity law to
  enforce and no authority derived from ownership: authority is *signature
  ownership* of the statement itself, which is why the attester MUST be a signer
  and why the same triple may be recorded only once.

§1.1 counts a registry entry as one transition *with its own authorization rule
and its own body shape*. `ATTEST` has both, and no existing instruction can
express it: `LOCK`, `LEASE`, `PLEDGE` and `LEND` all name value objects, and none
of them records a statement about an identity.

## Consequences

- **The instruction count is now fifteen.** Every document that stated "fourteen"
  states fifteen, and `ATTEST` moves out of the *specified-not-built* list, which
  now reads `PROVE`, `SETTLE`.
- **The state encoding changed again** (one new field, `attestations`, at key 12
  of the state map), so the slice is not state-free — like GD-0009, unlike
  GD-0007 and GD-0008. No frozen **transaction** vector changes: `Attest` is a
  new entry in the existing files, and the state is not part of the frozen
  vectors.
- **The digest stays opaque on purpose.** Interpreting it inside the engine would
  make the protocol depend on a document format; keeping it opaque is what lets
  the same instruction serve a document hash, a HIDE transparency record or an
  application's own payload.
- **The registry is a set, not a log.** `AttestationExists` is what makes
  membership meaningful: if the same statement could be recorded twice, a
  verifier could not treat its presence as evidence that it was made.
- **`PROVE` remains out of scope for this slice** and is specified-not-built:
  presenting an attestation is the next transition, and it is separate because
  presenting changes nothing at all, whereas recording does.

## Evidence

- `crates/uvo-transaction/src/lib.rs` — `Instruction::Attest` (14), the
  `TxBody::Attest` codec.
- `crates/uvo-state/src/lib.rs` — the `Attestation` record, `derive_id` and the
  `attestations` field of `State`.
- `crates/uvo-execution/src/lib.rs` — `apply_attest` and `AttestationExists`.
- `crates/uvo-execution/tests/invariants.rs` — the ATTEST family (INV-03), each
  test named after the mutant it kills.
- `conformance/scenarios/attest.json` and the `txbody-attest-one-entity` case in
  `conformance/vectors/encoding-bodies.json`, agreed by all three implementations
  (Rust reference, independent JS, independent Go).
