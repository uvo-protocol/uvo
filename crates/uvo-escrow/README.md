# `uvo-escrow` — escrow and the conditional release, on the engine

A **protocol layer** over the sixteen engine instructions (UVO-0012 §2.4). It
adds **no** `TxBody` variant, **no** wire discriminant and **no** state field; it
composes instructions the engine already has into a first-class escrow with a
conditional release.

## What it does

An [`Escrow`] holds exactly one value object for a **payer** until a
caller-supplied **logical deadline** resolves it:

| Actor | When | Result |
|---|---|---|
| arbiter | before the deadline | **release** the object to the payee |
| arbiter | before the deadline | **refund** the object to the payer (release the hold) |
| payee | at/after the deadline | **claim** the object to itself |
| anyone | at/after the deadline | **expire** an unclaimed escrow back to the payer |

While the escrow is open, **neither party can spend the object** — the engine
refuses it (`ObjectLocked`) because the object is encumbered.

## How it is built (and the one deliberate choice)

The crate composes four existing instructions:

1. `BindIdentity` — registers the **escrow identity**, derived deterministically
   from the escrow id (`EntityId = tagged_hash("UVO/1.0 escrow identity", id)`).
2. `Delegate` — the payer grants the escrow identity a bounded `Transfer`
   mandate: this asset, at most this amount, **to the payee only**.
3. `Pledge` — the payer encumbers the object with the escrow identity as holder.
4. `Unlock` + `Transfer` — the release: the escrow identity removes the
   encumbrance and transfers the object through the mandate.

**Why `Pledge` and not `Lock`.** `TxBody::Lock` cannot express the hold: the
engine's `apply_lock` always records the object's **owner** as the lock holder,
so the payer would remain able to unlock its own escrow. The instruction whose
holder is a **third party** and which **does not lapse with time** is
`TxBody::Pledge` (`apply_pledge`): it records a `Lock` whose holder is the named
counterparty with no term, and `apply_unlock` authorises only that holder. The
escrow therefore uses the lock/`Unlock` mechanism through the one instruction
that can name a non-owner holder.

## What the engine enforces vs what this crate enforces

- **The engine** enforces that the object is encumbered (nobody may spend it
  while held) and that the actor is the escrow identity (the lock holder) or a
  delegate the payer authorised (the mandate). It cannot tell an *arbiter* from a
  *payee*: it checks only that the escrow identity signed.
- **This crate** enforces the **conditional** part — who may command the escrow
  identity and when — by refusing to produce a plan that violates a rule, and by
  re-checking every leg through `uvo_execution::apply` before returning it. A
  plan one of whose legs would be refused is **not produced** (INV-06 atomicity).

**The escrow identity is a trust assumption, stated plainly.** The engine
enforces that the escrow identity signed; it does **not** enforce who may wield
that identity's key. Custody of the escrow key (so that only the arbiter, then
the payee, may command it) is a protocol concern outside `F(S,T)`, exactly as
cross-party finality is (UVO-0012 SR-11). Cross-domain escrow is therefore **out
of scope**: it still needs a per-domain finality proof the counterparty can
verify (SR-11), and this crate does not claim one exists.

## Determinism

No clock, no float, no randomness. The deadline and the opening tick are
caller-supplied logical values carried as transaction `timestamp`s. Identical
inputs produce identical transactions, ids included (see
`the_protocol_is_deterministic`).

## Example

```rust
let plan = Escrow::open(&state, params)?;          // Plan: the opening transactions
let state = apply(plan.submit(&state)?);           // caller submits (or uses plan.apply)
let escrow = plan.escrow();
let release = escrow.release(&state, arbiter, tick)?; // arbiter, before the deadline
```

## Tests

`cargo test -p uvo-escrow` — each behaviour test drives a real escrow through
`uvo_execution::apply`:

- `the_arbiter_releases_to_the_payee_before_the_deadline`
- `the_arbiter_refunds_the_payer_before_the_deadline`
- `after_the_deadline_only_the_payee_can_claim`
- `a_closed_escrow_can_never_reopen`
- `the_held_object_cannot_be_spent_by_either_party`
- `a_plan_whose_leg_would_be_refused_is_not_produced`
- `the_protocol_is_deterministic`
