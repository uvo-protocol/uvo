# GD-0008 — `PLEDGE` is an engine instruction

- **ID:** GD-0008 (normative; see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-10
- **Status:** accepted
- **Decided by:** the maintainers of the reference implementation. The name was
  reserved by the first registry version (UVO-0005 §1.1) as specified-not-built,
  with no semantics written. This record **writes** the semantics and makes the
  name a built instruction.
- **Affects:** `../../spec/execution/instructions.md` (UVO-0005 §1, §1.1, §2,
  §4.10, §5.14, §6), `../../spec/execution/determinism.md` (the code table),
  `../../spec/economy/monetary-models.md` (UVO-0011 §2.4),
  `../../spec/registry.json` (UVO-0005 `build`), `../../docs/limitations.md` and
  its site mirror, `../../governance/LEVELS.md`,
  `../../docs/invariants-status.md` (INV-13)

## Decision

The economic instruction set gains one instruction, `PLEDGE`, with its own
`TxBody` variant, applier, wire discriminant (`12`) and conformance vectors.

| Instruction | Body | Kind | Who MUST authorise | Effect |
|---|---|---|---|---|
| **PLEDGE** | `Pledge { object, pledgee }` | `12` | a signer that **is the object's owner** (the pledgor); the pledgee MUST be a known identity other than the owner | the object is encumbered as collateral with **no term**; ownership and supply are unchanged |

## Why this shape

**`PLEDGE` and `LEASE` are one mechanism with two lifetimes.** Both encumber one
object in favour of a counterparty and are recorded as a lock whose holder is
that counterparty. They differ in exactly one respect, and that respect decides
behaviour: a **lease** has a **mandatory term** and lapses when it passes, while a
**pledge** has **no term at all** and is discharged only by the pledgee's release.
A right of use for a period and collateral held until a debt is settled are
different economic acts, so UVO-0005 §1.1 counts them as different entries.

**The encumbrance family now reads as a table of two facts.** *(holder, term)*
determines both the encumbrance and who can lift it, because `apply_unlock`
authorises the holder:

| Instruction | Holder | Term | Who may release |
|---|---|---|---|
| `LOCK` | the owner | optional | the owner |
| `PLEDGE` | a counterparty | **none** | the counterparty |
| `LEASE` | a counterparty | **mandatory, future** | the counterparty |

**Why the term's absence is the semantics, not an omission.** Giving a pledge an
optional term would collapse it into "a lock held by someone else that may
expire", i.e. a lease variant with a weaker body. Modelling the absence as
`expires_at: None` -- and saying so in the wire format (§5.14: a pledge has no
key 4) -- is what keeps the three instructions disjoint.

**Why the pledgee must differ from the owner.** Pledging to oneself secures
nothing; it would be a plain `LOCK` under another name. It is refused
(`PledgeToOwner`).

## Preconditions, evaluated in this order

Shared with LEASE through `encumbrance_prelude`:

1. the object MUST exist — else `ObjectNotFound`.
2. the object's `domain` MUST equal the state's domain — else `DomainMismatch`
   (INV-20).
3. the object MUST be `Unspent` — else `DoubleSpend` (INV-02).
4. the object MUST carry no **active** encumbrance — else `ObjectLocked`
   (INV-13). A lock entry that is absent counts as active (fail-closed); one
   whose `expires_at` has passed counts as inactive.
5. a signer MUST be the object's owner — else `NoAuthority` (INV-03, INV-13).
6. the pledgee MUST be a known identity — else `UnknownIdentity`.
7. the pledgee MUST NOT be the owner — else `PledgeToOwner`.

One new rejection code, **`PledgeToOwner`**. The rest reuse the codes the lock and
transfer paths already define.

## The pledge ends one way

Only the **pledgee** can release it, with `UNLOCK` (§4.5): the pledgee is the
lock's holder, and `apply_unlock` refuses every other signer (the owner included)
with `NotLockOwner`. It never lapses with time — that is the whole difference from
a lease, and it is pinned by `a_pledge_does_not_lapse_with_time`.

## Wire format

The body encodes as a canonical CBOR map of length **3** — key `1` is the
instruction kind, key `2` the pledged object, key `3` the pledgee:

```
PLEDGE kind 12:  { 1: 12, 2: ObjectId, 3: EntityId }
```

There is **no term field**: a body of length 4 is malformed. `ObjectId` and
`EntityId` are 32-byte byte strings. An independent implementation MUST reject a
body whose map length is not `1 + field_count`.

## What this decision does NOT change

- It ships **no coin, no network and no custody** (D9 stands; GD-0002 is about
  the standard only).
- It adds **no external read and no clock**: a pledge has no term at all, so
  nothing about it consults `tx.timestamp` (INV-05).
- It models **no debt**: the engine records the encumbrance, not the obligation it
  secures, and no price or valuation is read or stored.
- It does **not** build `LEND`, `PROVE`, `ATTEST` or `SETTLE`. They remain
  specified-not-built, and the engine MUST still refuse them.

## Evidence (VERIFIED 2026-12-10)

- **Code.** `crates/uvo-transaction` (`Instruction::Pledge`, `TxBody::Pledge`,
  kind 12), `crates/uvo-execution` (`apply_pledge`, `encumbrance_prelude` — shared
  with `apply_lease` — and `RejectionCode::PledgeToOwner`) and `apps/uvo-cli`
  (`conformance`: the `pledge` scenario op).
- **Tests.** `crates/uvo-execution/tests/invariants.rs` carries a positive and a
  negative test per rule, each named after the mutant it kills, including the
  release asymmetry (owner refused with `NotLockOwner`, pledgee succeeds) and the
  no-lapse rule that separates a pledge from a lease; the transaction
  mutation-coverage test round-trips the new body, the new discriminant and the
  thirteen-body set.
- **Mutation gate.** `node scripts/check-mutants.mjs` stays green: every new
  mutant in `crates/uvo-execution/src/lib.rs` and
  `crates/uvo-transaction/src/lib.rs` is killed by a test, with no exclusion.
- **Conformance.** Two frozen vectors are added — a `Pledge` body in
  `conformance/vectors/encoding-bodies.json` and the scenario
  `conformance/scenarios/pledge.json` (every acceptance and refusal, including
  that a lease cannot be placed over a pledged object). All **three**
  implementations reproduce them:
  `node conformance/harness/run.mjs --require-complete` prints `CONFORMANCE OK`
  over ten vector files.

## Consequences

- `spec/registry.json` UVO-0005 keeps `status` and `build` both `implemented`.
- `docs/limitations.md` no longer lists `PLEDGE` as unbuilt and reads "thirteen"
  instructions; its site mirror is updated together.
- `docs/invariants-status.md` INV-13 records `apply_pledge` and its tests.
- `governance/LEVELS.md` level 8 (Economic Ready) names `PLEDGE` in its exit
  criteria; the remaining criteria keep the level **Not met**.
