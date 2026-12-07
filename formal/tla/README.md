# UVO formal model (`formal/tla/`)

`UvoTransition.tla` is a small, bounded **TLA+** model of the UVO economic
transition function `F(S, T) = S'` — the part of the protocol implemented in
`crates/uvo-execution/src/lib.rs`. Its job is to state, as machine-checkable
safety predicates, five of the twenty invariants listed in
[`docs/invariants-status.md`](../../docs/invariants-status.md).

> **This is a MODEL, not a proof.** TLC checks the invariants over every
> reachable state of the *abstraction* below. It does **not** prove that the Rust
> code refines this module, and it does **not** model cryptography, money
> precision, or the HIDE identity log. The precise scope is in
> [What the model does NOT establish](#what-the-model-does-not-establish) and in
> [`../invariants/invariants.md`](../invariants/invariants.md).

## Files

| File | Purpose |
|---|---|
| `UvoTransition.tla` | the module: state, `Init`, `Next`, `Spec`, invariant predicates |
| `UvoTransition.cfg` | the TLC config: constants and the list of invariants to check |
| `README.md` | this file |
| `../invariants/invariants.md` | the invariants, cross-referenced to INV ids and Rust tests |

## How to run TLC

You need `tla2tools.jar` (the TLA+ tools, which include TLC). Download it from
<https://github.com/tlaplus/tlaplus/releases> (or `curl.exe -L -o tla2tools.jar
<release-url>`), then from this directory:

```powershell
java -jar tla2tools.jar -config UvoTransition.cfg UvoTransition.tla
```

A clean run ends with `Model checking completed. No error has been found.` and a
state count. A violation prints a concrete counterexample trace (the sequence of
states) and stops.

Java 11 or newer is required. The check is finite because every set the model
draws from is a configuration constant.

## What the model does

The model mirrors the economic engine's shape:

- **State** (mirrors `uvo-state::State`):
  - `objects` — a finite pool of slots, each either free or a value object with
    `asset`, `amount`, `owner`, `spent`. A spent object stays in its slot: this
    is the double-spend tombstone.
  - `identities` — an identity's trusted device set (`{}` means "unknown", as a
    missing key in `State.identities` does).
  - `mandates` — reduced to the `(principal, delegate)` transfer grants used by
    `apply_transfer`.
  - `applied` — the set of finalized transaction ids (`State.applied`).
  - `history` — a **ghost log** the model keeps so that the *transition-type*
    invariants (no double-spend, no replay, issuer-only, trusted-device) can be
    written as *state* predicates. It is not part of `State`.

- **Operations** (the transition relation `Next`):
  - `Issue` — mirrors `apply_issue`: only the asset's issuer, a positive amount,
    a registered recipient, a trusted signer device, a fresh tx id.
  - `Transfer` — mirrors `apply_transfer`: non-empty unspent inputs of one asset
    class, outputs summing exactly to the inputs, an owner or delegate signer.
  - `Delegate` — mirrors the base case of `apply_delegate`: only the principal
    may grant a mandate.
  - `BindIdentity` — mirrors `apply_bind_identity`: a founding bind is
    self-authored by a declared device; an ordinary update needs a
    currently-trusted device; a recovery bind self-attests a declared device.
    INV-08 is deliberately exempt for this operation, as in the Rust.

- **Invariants** — `Inv01Conservation`, `Inv02NoDoubleSpend`, `Inv04IssuerOnly`,
  `Inv08TrustedDevice`, `Inv12NoReplay` (plus `TypeOK` and `AppliedConsistent`),
  listed under `INVARIANTS` in the config.

## Constants and bounds

From `UvoTransition.cfg`: 2 assets, 3 identities, 2 devices, `Amounts = {0,1,2,4}`,
3 object slots, 4 transaction ids, `MaxOut = 2`, one issuer per asset, and a
genesis trust set. These are small on purpose; the model is an illustration that
the *guards* imply the invariants, not a search of a large space. Bigger
constants make TLC's state space grow quickly — keep them minimal.

## What the model does NOT establish

- **No refinement proof.** Nothing here proves the Rust `apply` corresponds to
  `Next`. The module was written by hand from the Rust guards, and the two can
  drift. `docs/invariants-status.md` records that no invariant is marked
  *proven*, and that remains true.
- **Cryptography is abstracted away.** Signatures are not modelled: a step simply
  declares a signer `<<identity, device>>` and the guard checks trust. The real
  hybrid Ed25519 + ML-DSA-65 verification (HIDE) is out of scope, exactly as the
  conformance reference models a signer as "verified".
- **Money precision is abstracted.** `Amounts` is a tiny set of small naturals,
  standing in for the `u128`-backed `Quantity`. Overflow, `checked_add` bounds
  and decimal scaling are not modelled.
- **The HIDE identity log is abstracted.** `BindIdentity` models the *economic*
  decision only; the Merkle/checkpoint/recovery-key verification is HIDE's and is
  not represented. The `root` continuity rule of `apply_bind_identity` is not
  modelled.
- **Only four operations.** `RevokeMandate`, `Lock` and `Unlock` are not modelled,
  and `BURN`/`CONSUME` do not exist in the Rust either. INVs 03, 05, 06, 07, 09,
  10, 11, 13–20 are **not** represented here.
- **Reduced shapes.** Transfers require a single owner over all inputs and a
  single signer per transaction; real `apply` allows several signers and several
  input owners. Mandates are reduced to an unrestricted `(principal, delegate)`
  transfer grant — no limit, recipient set, asset or expiry is modelled. There is
  no clock, no domain separation, and no consensus.
- **Bounded state.** TLC explores only the finite space the config allows; a
  property that fails only outside those bounds is invisible.

## Reading the invariants

Each invariant is an ordinary TLA+ state predicate over `objects`, `identities`,
`mandates`, `applied` and `history`. `history` is the mechanism that turns the
transition-type properties into state predicates: it records, per accepted step,
the signer, the trust verdict (evaluated on the pre-state), the issued asset and
amount, and the consumed slots. The predicates then assert, over the whole log,
that no input slot is reused, that no tx id repeats, that each Issue is by the
issuer, that each non-bind step had a trusted signer, and that unspent supply
equals issued supply.

See [`../invariants/invariants.md`](../invariants/invariants.md) for the
invariant-by-invariant mapping to the Rust code and tests.
