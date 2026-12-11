# UVO formal model (`formal/tla/`)

`UvoTransition.tla` is a small, bounded **TLA+** model of the UVO economic
transition function `F(S, T) = S'` — the part of the protocol implemented in
`crates/uvo-execution/src/lib.rs`. Its job is to state, as machine-checkable
safety predicates, six of the twenty invariants listed in
[`docs/invariants-status.md`](../../docs/invariants-status.md).

> **This is a MODEL, not a proof.** TLC checks the invariants over every
> reachable state of the *abstraction* below. It does **not** prove that the Rust
> code refines this module, and it does **not** model cryptography, money
> precision, the HIDE identity log, locks, expiry, mandate limits, multiple
> signers or multi-owner transfers. The precise scope is in
> [What the model does NOT establish](#what-the-model-does-not-establish).

## Files

| File | Purpose |
|---|---|
| `UvoTransition.tla` | the module: state, `Init`, `Next`, `Spec`, invariant predicates |
| `UvoTransition.cfg` | the TLC config: the specification and the invariant list (no constants) |
| `README.md` | this file |
| `../invariants/invariants.md` | the invariants, cross-referenced to INV ids and Rust tests |

## How to run TLC

You need `tla2tools.jar` (the TLA+ tools, which include TLC):

```powershell
curl.exe -L -o .copilot-tmp\tla2tools.jar https://github.com/tlaplus/tlaplus/releases/latest/download/tla2tools.jar
```

TLC resolves the module **by name from the current directory**, so run it from
this directory:

```powershell
cd formal\tla
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoTransition.cfg UvoTransition.tla
```

A clean run ends with:

```
Model checking completed. No error has been found.
3457 states generated, 424 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 4.
```

A violation prints a concrete counterexample trace and stops.

Java 11 or newer is required. The check is finite because every set the model
draws from is a definition inside the module.

The same check runs as a blocking CI gate: the `formal` job in
`.github/workflows/ci.yml` runs `node scripts/check-formal.mjs`. That script
locates `tla2tools.jar` (an explicit `$UVO_TLA2TOOLS_JAR`, then
`.copilot-tmp/tla2tools.jar`, then a per-machine cache it downloads into
otherwise), copies the module and config into a temporary directory — so TLC's
`states/` metadata never dirties the tree — and fails (exit 1) unless TLC
reports `No error has been found.` and `0 states left on queue.`

## What the model does

- **State** — the real fields plus ghost records that turn the transitional
  rules into checkable state predicates:
  - `objects` — a finite pool of slots, each free or a value object with
    `asset`, `amount`, `owner`, `spent` (mirrors `uvo-state::State.objects`).
    A spent object stays in its slot: the double-spend tombstone.
  - `identities` — an identity's trusted device set (`uvo-state::IdentitySnapshot.devices`).
  - `mandates` — reduced to the `(principal, delegate)` transfer grants used by
    `apply_transfer`.
  - `applied` — the set of finalized transaction ids (`State.applied`).
  - `issued` — GHOST: total issued per asset, so INV-01 is a state invariant.
  - `consumed` — GHOST: how often each object slot was consumed (INV-02).
  - `appliedCount` — GHOST: how often each tx id was applied (INV-12).
  - `issuers` — GHOST: the `(asset, identity)` pairs that issued (INV-04).
  - `badTrust` — GHOST: actions whose signer was not trusted (INV-08).
  - `unauthorized` — GHOST: actions whose signer was not authorised (INV-03).

- **Operations** (`Next`):
  - `Issue` — mirrors `apply_issue`: only the asset's issuer, a positive amount,
    a trusted signer device, a fresh tx id, a free slot.
  - `Transfer` — mirrors `apply_transfer`: non-empty unspent inputs of one asset
    class owned by one identity, outputs summing exactly to the inputs, an owner
    or a mandated delegate with a trusted device.
  - `Delegate` — mirrors the base case of `apply_delegate`: only the principal
    may grant.
  - `BindIdentity` — mirrors `apply_bind_identity`: a founding bind is
    self-authored by a declared device; an ordinary update needs a
    currently-trusted device; a recovery bind self-attests a declared device.
    INV-08 is deliberately exempt for this operation, as in the Rust.

- **Invariants** — `TypeOK`, `Inv01Conservation`, `Inv02NoDoubleSpend`,
  `Inv03Authorised`, `Inv04IssuerOnly`, `Inv08TrustedDevice`, `Inv12NoReplay`,
  listed under `INVARIANTS` in the config. `Inv03Authorised` is the ghost-checked
  form of INV-03: `Authorised(owner, sid, sdev)` mirrors the Rust
  `identity_authorised` for a `Transfer` (the owner, or a mandated delegate,
  signing with a trusted device), and each of the four operations records into
  `unauthorized` whenever its authorisation condition would not hold.

## Bounds

The constants are definitions inside the module, deliberately tiny: 1 asset, 2
identities, 1 device, `Amounts = {1,2}`, 2 object slots, 3 transaction ids,
`MaxOut = 2`. They are one issuer per asset and a two-identity genesis trust set.
The complete reachable state graph is 424 distinct states at depth 4 — small on
purpose: the model shows that the *guards* imply the invariants, not that a large
space was searched.

## What the model does NOT establish

- **No refinement.** Nothing here proves the Rust code implements this module.
  The correspondence is by inspection, crate by crate.
- **No cryptography.** Signatures, the HIDE identity log and key management are
  abstracted away; "trusted device" is a set membership, not a verified key.
- **No monetary precision.** Amounts are a tiny finite set, not `u128`.
- **No locks, expiry, mandate limits, multi-signer or multi-owner transfers.**
  These are in the Rust tests, not in the model.
- **Not all twenty invariants.** INV-05–07, 09–11, 13–20 are not modelled; they
  are covered by `crates/uvo-execution/tests/invariants.rs`.

## A modelling lesson recorded here

The first version computed the unspent total with
`SumOf({ objects[i].amount : i \in S })`. TLC reported an INV-01 violation at the
second issue: `{1, 1}` is a **set**, so the two equal amounts collapsed to one
and the total was under-counted. The sum must be taken over the **index set**
with a function (`SumOver(S, [i \in ObjectIds |-> objects[i].amount])`), never
over the set of values. A model that cannot fail its invariants for a reason like
this is not being checked at all.
