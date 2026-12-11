# GD-0013 — Escrow and conditional settlement are a protocol, not an instruction

- **ID:** GD-0013 (see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-11
- **Status:** accepted
- **Decided by:** owner (2026-12-11), recorded by the agent
- **Affects:** `../../crates/uvo-escrow/README.md`,
  `../../spec/interoperability/settlement.md` (UVO-0012, §2.4, SR-14..SR-20),
  `../../spec/registry.json` (UVO-0012), `../../governance/DECISIONS.md` (GD-0006,
  GD-0010) and `../../docs/limitations.md`

## Decision

Escrow with a conditional release is built as `crates/uvo-escrow`, a **protocol
layer over the existing instruction set** (UVO-0012 §2.4). It adds **no new
`TxBody` variant, no new wire discriminant and no new state field**; every
transaction it produces is accepted by `uvo_execution::apply` unchanged. It
composes the instructions the engine already has:

1. `BindIdentity` — registers the **escrow identity**, derived deterministically
   from the escrow id (`EntityId = tagged_hash("UVO/1.0 escrow identity", id)`);
2. `Delegate` — the payer grants that identity a bounded `Transfer` mandate (this
   asset, at most this amount, **to the payee only**);
3. **`Pledge`** — the payer encumbers the object with the escrow identity as
   holder; **this is the hold**;
4. `Unlock` + `Transfer` — the release (or a claim), through the mandate.

**Why the hold is a `Pledge` and not a `Lock`.** `TxBody::Lock` cannot hold for a
third party: `apply_lock` records the object's **own** owner as the lock holder,
so the payer would remain able to release its own escrow. The instruction whose
holder is a **named counterparty** and which **does not lapse with time** is
`Pledge` (`apply_pledge`); because `apply_unlock` authorises only the holder, the
hold must be the pledge.

The escrow's states are `Open -> Released | Refunded | Expired`. Before the
deadline the **arbiter** may release to the payee or refund the payer; at or after
it only the **payee** may claim; a closed escrow can never reopen; and neither
party may spend the held object while the escrow is open. **SR-14..SR-20** were
added to UVO-0012 to state this normatively. **Cross-domain escrow stays OUT**: it
needs the SR-11 per-domain finality proof a counterparty can verify, which does
not exist.

## Why this shape

**The alternative considered and rejected was a 17th engine instruction.** A
`ConditionalTransfer` instruction would make the engine evaluate a **condition** —
i.e. depend on a document format — which is exactly what GD-0010 refused when it
kept an attestation's `digest` **opaque**: the engine records that a statement was
made over some 32-byte value, never what it means. A condition in the engine would
also break the single-transition model: resolving an escrow is a **sequence** of
ordinary transitions (bind, delegate, pledge, then unlock + transfer), not one
`F(S, T)`. Expressing escrow as a protocol over the built instructions keeps the
engine's vocabulary closed and its transition function pure.

**The condition is enforced above the engine, and re-checked through it.** The
layer refuses to produce a plan that violates a rule (who may act, and when), and
re-verifies every leg through `apply` before returning it, so a plan one of whose
legs would be refused is **not produced** (SR-17, INV-06). The engine still
enforces the parts that must not be forgettable — the object is unspendable by
either party (SR-15, `ObjectLocked`, INV-13), and the actor is the escrow identity
or a delegate the payer authorised (SR-16).

## What this decision does NOT change

- It adds **no state field and no wire change**: the engine, the codec and the
  frozen vectors are untouched.
- It does **not** claim a finality proof, and it names custody of the escrow
  identity's key as a **trust assumption** of the profile (SR-20): the engine
  enforces that the escrow identity signed, never who may wield it.
- It does **not** build cross-domain escrow, escrow against an external rail, or a
  dispute flow.

## Evidence

- `crates/uvo-escrow/src/lib.rs` — `Escrow`, `Params`, `Plan`, `EscrowStatus`,
  `Transition`, `EscrowError` (`DeadlineNotFuture`, `EscrowExpired`,
  `NotYetExpired`).
- `crates/uvo-escrow/tests/escrow.rs` — seven behaviour tests, each failing if its
  rule breaks (`the_arbiter_releases_to_the_payee_before_the_deadline`,
  `after_the_deadline_only_the_payee_can_claim`,
  `a_closed_escrow_can_never_reopen`,
  `the_held_object_cannot_be_spent_by_either_party`,
  `a_plan_whose_leg_would_be_refused_is_not_produced`,
  `the_protocol_is_deterministic`, ...).
- `cargo test -p uvo-escrow` drives every plan through `uvo_execution::apply`.
