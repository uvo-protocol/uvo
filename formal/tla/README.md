# UVO formal model (`formal/tla/`)

`UvoTransition.tla` is a small, bounded **TLA+** model of the UVO economic
transition function `F(S, T) = S'` — the part of the protocol implemented in
`crates/uvo-execution/src/lib.rs`. Its job is to state, as machine-checkable
safety predicates, twelve of the twenty invariants listed in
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
12409 states generated, 1592 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 4.
```

(The state count drifts by a few between runs; `1592 distinct` is what the gate
last reported on this machine, in about 1 s.) A violation prints a concrete
counterexample trace and stops.

Java 11 or newer is required. The check is finite because every set the model
draws from is a definition inside the module.

The same check runs as a blocking CI gate: the `formal` job in
`.github/workflows/ci.yml` runs `node scripts/check-formal.mjs`. That script
locates `tla2tools.jar` (an explicit `$UVO_TLA2TOOLS_JAR`, then
`.copilot-tmp/tla2tools.jar`, then a per-machine cache it downloads into
otherwise), copies the module and config into a temporary directory — so TLC's
`states/` metadata never dirties the tree — and fails (exit 1) unless TLC
reports `No error has been found.` and `0 states left on queue.` It ALSO fails
if the config's `INVARIANTS` list is not exactly the set of names the script
requires, so deleting an invariant from the config cannot silently weaken the
check.

## What the model does

- **State** — the real fields plus ghost records that turn the transitional
  rules into checkable state predicates:
  - `objects` — a finite pool of slots, each free or a value object with
    `asset`, `amount`, `owner`, `spent`, `locked`, `domain` (mirrors
    `uvo-state::State.objects`). A spent object stays in its slot: the
    double-spend tombstone; `locked` is an active encumbrance (INV-13); `domain`
    is fixed at creation (INV-20).
  - `identities` — an identity's trusted device set and its (immutable) HIDE log
    root (mirrors `uvo-state::IdentitySnapshot`: `devices`, `root`).
  - `mandates` — reduced to the `(principal, delegate)` transfer grants used by
    `apply_transfer`.
  - `applied` — the set of finalized transaction ids (`State.applied`).
  - `issued` — GHOST: total issued per asset, so INV-01 is a state invariant.
  - `consumed` — GHOST: how often each object slot was consumed (INV-02).
  - `appliedCount` — GHOST: how often each tx id was applied (INV-12).
  - `issuers` — GHOST: the `(asset, identity)` pairs that issued (INV-04).
  - `badTrust` — GHOST: actions whose signer was not trusted (INV-08).
  - `unauthorized` — GHOST: actions whose signer was not authorised (INV-03).
  - `mandateSpent`, `overLimit` — GHOST: cumulative delegated spend per mandate
    and the actions that would exceed its limit (INV-09).
  - `foreignTx` — GHOST: actions carrying another economic domain (INV-10).
  - `foreignObjectSpent` — GHOST: transfers consuming a foreign-domain object (INV-20).
  - `lockedSpent` — GHOST: transfers consuming a locked object (INV-13).
  - `classMixed` — GHOST: transfers whose inputs do not match the declared class (INV-14).
  - `rootChanged` — GHOST: binds that changed an identity root (INV-18).

- **Operations** (`Next`):
  - `Issue` — mirrors `apply_issue`: only the asset's issuer, a positive amount,
    a trusted signer device, a fresh tx id, a free slot, a transaction domain and
    an object domain (both the state's domain).
  - `Transfer` — mirrors `apply_transfer`: non-empty unspent inputs of one asset
    class owned by one identity, not encumbered, in the state's domain, outputs
    summing exactly to the inputs, an owner or a mandated delegate with a trusted
    device whose cumulative spend stays within the mandate's limit.
  - `Delegate` — mirrors the base case of `apply_delegate`: only the principal
    may grant.
  - `BindIdentity` — mirrors `apply_bind_identity`: a founding bind is
    self-authored by a declared device; an ordinary update needs a
    currently-trusted device; a recovery bind self-attests a declared device.
    INV-08 is deliberately exempt for this operation, as in the Rust; the root is
    fixed (INV-18).
  - `Lock` / `Unlock` — mirrors `apply_lock` / `apply_unlock`: the owner (or a
    delegate) raises or clears an encumbrance on an owned, unspent object.

- **Invariants** — `TypeOK` plus twelve of the twenty invariants, listed under
  `INVARIANTS` in the config: `Inv01Conservation`, `Inv02NoDoubleSpend`,
  `Inv03Authorised`, `Inv04IssuerOnly`, `Inv08TrustedDevice`, `Inv09Delegation`,
  `Inv10DomainSeparation`, `Inv12NoReplay`, `Inv13Locks`, `Inv14AssetDistinct`,
  `Inv18IdentityContinuity`, `Inv20CrossDomain`. Each is a state predicate over a
  ghost record (never a naked guard): the guard in the operation prevents the
  violation, and the ghost exists so that removing the guard makes TLC produce a
  counterexample that names the invariant. This was mutation-checked per
  invariant — removing the lock / domain / limit / root / object-domain guard
  each makes TLC report the matching `InvNN… is violated` (see
  `docs/status/2026-12-11-uvo-final-build/formal-coverage.md`).

## Bounds

The constants are definitions inside the module, deliberately tiny: 2 assets
(`a1`, `a2`) with distinct issuers, 2 identities, 1 device, `Amounts = {1,2}`,
2 object slots, 3 transaction ids, `MaxOut = 1`, 2 domains and 2 roots. They are
a two-identity genesis trust set with a fixed genesis root. The complete
reachable state graph is ~1592 distinct states at depth 4 — small on purpose: the
model shows that the *guards* imply the invariants, not that a large space was
searched.

**`MaxOut = 1` is deliberate.** With only two object slots, a two-output transfer
would need three distinct slots (one input + two free outputs) and so could never
fire. Making `MaxOut = 1` (1-in, 1-out moves) is what keeps `Transfer` *reachable*
— a defect in the earlier revision, where the two-output encoding left `Transfer`
dead and INV-01/INV-02 vacuously true. The output count is now a bound variable
(`j \in 1..MaxOut`), so raising `MaxOut` and the slot count together re-enables
splits.

## What the model does NOT establish

- **No refinement.** Nothing here proves the Rust code implements this module.
  The correspondence is by inspection, crate by crate.
- **No cryptography.** Signatures, the HIDE identity log and key management are
  abstracted away; "trusted device" is a set membership, not a verified key.
- **No monetary precision.** Amounts are a tiny finite set, not `u128`.
- **No lock or mandate *expiry*, and no mandate scope beyond the cumulative
  limit.** A lock is active or absent (no `expires_at`); a mandate's asset /
  recipient scope and `valid_from` are not modelled, only its spend limit
  (INV-09). Expiry (INV-16) and scope are in the Rust tests.
- **No multi-signer or multi-owner transfers.**
- **Not all twenty invariants.** INV-05 (Rust determinism), INV-06 (atomicity),
  INV-07 (hash-linked history), INV-11 (unsigned quantities), INV-15 (binary
  encoding), INV-16 (expiry), INV-17 (sub-mandate amplification) and INV-19
  (accounting) are **not** modelled: they are properties of the binary codec,
  the type system, the clock/expiry, or the accounting layer, none of which this
  state-transition abstraction contains. They are covered by
  `crates/uvo-execution/tests/invariants.rs` and
  `crates/uvo-format/tests/properties.rs`. The per-invariant reason is in
  `docs/status/2026-12-11-uvo-final-build/formal-coverage.md`.

## A modelling lesson recorded here

The first version computed the unspent total with
`SumOf({ objects[i].amount : i \in S })`. TLC reported an INV-01 violation at the
second issue: `{1, 1}` is a **set**, so the two equal amounts collapsed to one
and the total was under-counted. The sum must be taken over the **index set**
with a function (`SumOver(S, [i \in ObjectIds |-> objects[i].amount])`), never
over the set of values. A model that cannot fail its invariants for a reason like
this is not being checked at all.
