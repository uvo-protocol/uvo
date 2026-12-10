# GD-0007 — `LEASE` is an engine instruction

- **ID:** GD-0007 (normative; see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-10
- **Status:** accepted
- **Decided by:** the maintainers of the reference implementation. The name was
  reserved by the first registry version (UVO-0005 §1.1) as specified-not-built,
  with no semantics written. This record **writes** the semantics, makes the name
  a built instruction, and binds it to code, tests and frozen vectors.
- **Affects:** `../../spec/execution/instructions.md` (UVO-0005 §1, §1.1, §2,
  §4.9, §5.13, §6), `../../spec/execution/determinism.md` (the code table),
  `../../spec/economy/monetary-models.md` (UVO-0011 §2.4),
  `../../spec/registry.json` (UVO-0005 `build`), `../../docs/limitations.md` and
  its site mirror, `../../governance/LEVELS.md`,
  `../../docs/invariants-status.md` (INV-13)

## Decision

The economic instruction set gains one instruction, `LEASE`, with its own
`TxBody` variant, applier, wire discriminant (`11`) and conformance vectors.
`LEASE` was a reserved name with **no normative text**; this record supplies it.

| Instruction | Body | Kind | Who MUST authorise | Effect |
|---|---|---|---|---|
| **LEASE** | `Lease { object, lessee, expires_at }` | `11` | a signer that **is the object's owner** (the lessor); the lessee MUST be a known identity other than the owner; the term MUST be strictly in the future | the object is encumbered for the term; supply, ownership and asset class are unchanged |

## Why this shape

**A lease is a time-bounded, counterparty-named encumbrance.** The engine already
has one encumbrance primitive, `Lock` (UVO-0006, `apply_lock`). A lease is
recorded as a `Lock` whose **`holder` is the lessee** — so no new state, no new
type and no change to the state encoding is required, and every existing gate
that consults `object.lock` (transfer, burn, consume, redeem, exchange, and a
second lease) refuses the object while the lease is active (INV-13).

**`LEASE` is not an alias of `LOCK`, because the authorization rule differs.**
`LOCK` is the owner encumbering its *own* object, with the holder being the owner,
and the term is optional. `LEASE` (a) names a **third party** as holder, (b)
requires a **mandatory** future term, and (c) therefore changes *who may release
the object*: `apply_unlock` authorises only the lock's holder, so the **lessee**
may end the lease early and the **owner may not**. That asymmetry — the lessor
surrenders, for the term, the power to revoke — is the economic content of a
lease and is exactly what distinguishes it from a lock. UVO-0005 §1.1 counts a
registry entry as one distinct transition *with its own authorization rule*;
`LEASE` satisfies that test.

**Why the term is mandatory.** A perpetual right of use that the owner cannot
revoke is a transfer in all but name. Requiring a future term keeps LEASE inside
its meaning, and it is why an already-elapsed term is a refusal (`LeaseExpired`)
rather than a no-op.

**Why the lessee must differ from the owner.** A lease to oneself is a lock: it
would grant no counterparty anything. Refusing it (`LeaseToOwner`) keeps the two
instructions disjoint on their own terms rather than by convention.

## Preconditions, evaluated in this order

1. the object MUST exist — else `ObjectNotFound`.
2. the object's `domain` MUST equal the state's domain — else `DomainMismatch`
   (INV-20).
3. the object MUST be `Unspent` — else `DoubleSpend` (INV-02).
4. the object MUST carry no **active** encumbrance — else `ObjectLocked`
   (INV-13). A lock reference naming a lock absent from the state counts as
   active (fail-closed, matching `apply_transfer`); a lock whose `expires_at` has
   passed counts as inactive.
5. a signer MUST be the object's owner (the lessor) — else `NoAuthority`
   (INV-03, INV-13).
6. the lessee MUST be a known identity — else `UnknownIdentity`.
7. the lessee MUST NOT be the owner — else `LeaseToOwner`.
8. the term MUST be strictly greater than `tx.timestamp` — else `LeaseExpired`.

Two new rejection codes, **`LeaseExpired`** and **`LeaseToOwner`**, name the two
LEASE-shape failures. The rest reuse the codes the lock and transfer paths already
define.

## The lease ends two ways

- **The term passes.** The stored lock is no longer active (`is_active`), so the
  object moves again with no further transaction. This is why a lease needs no
  "end" instruction.
- **The lessee releases it.** `UNLOCK` (§4.5) authorises the lock's holder, which
  is the lessee. The owner **cannot** do this: it is refused with `NotLockOwner`.

## Wire format

The body encodes as a canonical CBOR map of length 4 — key `1` is the instruction
kind, key `2` the leased object, key `3` the lessee, key `4` the term's end:

```
LEASE kind 11:  { 1: 11, 2: ObjectId, 3: EntityId, 4: uint }
```

`ObjectId` and `EntityId` are 32-byte byte strings. Key `4` is a plain unsigned
integer, **not** a nullable value: an absent term is malformed, and an
`Option<u64>` would let a decoder accept `null` for a field whose whole point is
that it must be present. An independent implementation MUST reject a body whose
map length is not `1 + field_count`.

## What this decision does NOT change

- It ships **no coin, no network and no custody** (D9 stands; GD-0002 is about
  the standard only).
- It adds **no external read and no clock**: the term is compared against
  `tx.timestamp`, a field of the transaction, exactly as `Lock` already does
  (INV-05, UVO-0005b).
- It does **not** model *use*. The engine enforces the encumbrance and the term;
  what the lessee does with the object is outside `F(S,T)`.
- It does **not** build `LEND`, `PLEDGE`, `PROVE`, `ATTEST` or `SETTLE`. They
  remain specified-not-built, and the engine MUST still refuse them.

## Evidence (VERIFIED 2026-12-10)

- **Code.** `crates/uvo-transaction` (`Instruction::Lease`, `TxBody::Lease`,
  kind 11), `crates/uvo-execution` (`apply_lease`,
  `RejectionCode::LeaseExpired`, `RejectionCode::LeaseToOwner`) and `apps/uvo-cli`
  (`conformance`: the `lease` scenario op).
- **Tests.** `crates/uvo-execution/tests/invariants.rs` carries a positive and a
  negative test per rule, each named after the mutant it kills (including the
  release asymmetry: the owner is refused with `NotLockOwner`, the lessee
  succeeds); the transaction mutation-coverage test round-trips the new body, the
  new discriminant and the twelve-body set.
- **Mutation gate.** `node scripts/check-mutants.mjs` stays green: every new
  mutant in `crates/uvo-execution/src/lib.rs` and
  `crates/uvo-transaction/src/lib.rs` is killed by a test, with no exclusion.
- **Conformance.** Two frozen vectors are added — a `Lease` body in
  `conformance/vectors/encoding-bodies.json` and the scenario
  `conformance/scenarios/lease.json` (every acceptance and refusal). All
  **three** implementations (Rust reference, independent JS, independent Go)
  reproduce them: `node conformance/harness/run.mjs --require-complete` prints
  `CONFORMANCE OK` over nine vector files.

## Consequences

- `spec/registry.json` UVO-0005 keeps `status` and `build` both `implemented`.
- `docs/limitations.md` no longer lists `LEASE` as unbuilt and reads "twelve"
  instructions; its site mirror is updated together.
- `docs/invariants-status.md` INV-13 records `apply_lease` and its tests.
- `governance/LEVELS.md` level 8 (Economic Ready) names `LEASE` in its exit
  criteria; the remaining criteria keep the level **Not met**.
