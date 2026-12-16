# UVO formal model (`formal/tla/`)

Five small, bounded **TLA+** models, checked by TLC:

- `UvoTransition.tla` -- a model of the UVO economic transition function
  `F(S, T) = S'`, the part of the protocol implemented in
  `crates/uvo-execution/src/lib.rs`. It covers **every instruction** (all sixteen
  `TxBody` variants) and states, as machine-checkable safety predicates, twelve of
  the twenty invariants listed in
  [`docs/invariants-status.md`](../../docs/invariants-status.md).
- `UvoOrdering.tla` -- a model of **one agreement round**, the shape the loopback
  prototype in `crates/uvo-net` implements: a leader proposes a commitment, every
  node votes for it, a value is **committed** once a quorum of `2f+1` of `3f+1`
  nodes voted for it, and a round whose leader equivocated is refused. It states
  the **quorum-intersection** safety `QuorumAgreement` (no two distinct values are
  both committed) plus `Agreement` and `NoSplitView`.
- `UvoHotstuff.tla` -- a model of the **HotStuff direct 3-chain commit rule**
  (`GD-0019`): a block (`QC`) needs a `2f+1`-of-`3f+1` quorum of votes, and a
  block is **committed** when it, its child and its grandchild each carry a QC.
  It states `CommittedAgreement` (no two blocks on conflicting branches are both
  committed).
- `UvoPartition.tla` -- a model of **partition protection** (UVO-0008
  NR-17..NR-19): two partitions cannot communicate, each reaches a quorum for a
  different successor of one parent, and `NoTwoConflictingFinal` states that at
  most one successor is final -- closed by the **quorum rule**, not the transport.
- `UvoFork.tla` -- a **fork-resolution** model: two competing branches from
  genesis, one canonical tip that can switch between them (a reorg, through which
  a branch loses), and `NoReorgOfCommitted`: a block committed with
  `FinalityDepth` confirmations is never reversed -- closed by the **finality
  guard on the reorg rule**, not by the depth threshold itself.

> **These are MODELS, not proofs.** TLC checks the stated predicates over every
> reachable state of the *abstractions* below. None of them proves that the Rust
> refines it, and `UvoTransition` does **not** model cryptography, money
> precision, the HIDE identity log, lock/lease/loan expiry (there is no clock),
> mandate expiry or scope, or multi-owner transfers. The precise scope is in
> [What the models do NOT establish](#what-the-models-do-not-establish).

## Files

| File | Purpose |
|---|---|
| `UvoTransition.tla` | the economic module: state, `Init`, `Next`, `Spec`, invariant predicates |
| `UvoTransition.cfg` | its TLC config: the specification and the invariant list |
| `UvoOrdering.tla` | the ordering module: state, `Init`, `Next`, `Spec`, `QuorumAgreement`, `Agreement`, `NoSplitView` |
| `UvoOrdering.cfg` | its TLC config |
| `UvoHotstuff.tla` | the HotStuff commit module: the block tree, the QC quorum, the 3-chain commit rule, `CommittedAgreement` |
| `UvoHotstuff.cfg` | its TLC config |
| `UvoPartition.tla` | the partition module: partitions, per-partition proposals and votes, `NoTwoConflictingFinal` |
| `UvoPartition.cfg` | its TLC config |
| `UvoFork.tla` | the fork module: the two-branch block tree, `Produce`, `SetTip` (with the finality guard), `NoReorgOfCommitted` |
| `UvoFork.cfg` | its TLC config (the bound is documented in a comment there) |
| `README.md` | this file |
| `../invariants/invariants.md` | the invariants, cross-referenced to INV ids and Rust tests |

## How to run TLC

You need `tla2tools.jar` (the TLA+ tools, which include TLC). TLC resolves a
module **by name from the current directory**, so run it from this directory:

```powershell
curl.exe -L -o ..\..\.copilot-tmp\tla2tools.jar https://github.com/tlaplus/tlaplus/releases/latest/download/tla2tools.jar
cd formal\tla
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoTransition.cfg UvoTransition.tla
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoOrdering.cfg UvoOrdering.tla
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoHotstuff.cfg UvoHotstuff.tla
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoPartition.cfg UvoPartition.tla
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoFork.cfg UvoFork.tla
```

A clean run of `UvoTransition` ends with:

```
Model checking completed. No error has been found.
18670 states generated, 1839 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 4.
```

and a clean run of `UvoOrdering` with:

```
Model checking completed. No error has been found.
3885 states generated, 648 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 10.
```

and clean runs of the two newer models with:

```
Model checking completed. No error has been found.
256472 states generated, 44560 distinct states found, 0 states left on queue.   (UvoHotstuff, depth 22)
Model checking completed. No error has been found.
2484 states generated, 1236 distinct states found, 0 states left on queue.      (UvoPartition, depth 6)
```

and a clean run of the fork model with:

```
Model checking completed. No error has been found.
622 states generated, 125 distinct states found, 0 states left on queue.        (UvoFork, depth 10)
```

(The state counts drift by a few between runs.) A violation prints a concrete
counterexample trace and stops. Java 11 or newer is required. The checks are
finite because every set a model draws from is a definition inside the module.

All five checks run as one blocking CI gate: the `formal` job in
`.github/workflows/ci.yml` runs `node scripts/check-formal.mjs`. That script
locates `tla2tools.jar` (an explicit `$UVO_TLA2TOOLS_JAR`, then
`.copilot-tmp/tla2tools.jar`, then a per-machine cache it downloads into
otherwise), copies each module and config into a temporary directory -- so TLC's
`states/` metadata never dirties the tree -- and fails (exit 1) unless **every**
model reports `No error has been found.` and `0 states left on queue.` It ALSO
fails if a config's `INVARIANTS` list is not exactly the set of names the script
requires, so deleting an invariant from a config cannot silently weaken the
check.

## The economic model (`UvoTransition.tla`)

### State

The real fields plus ghost records that turn the transitional rules into
checkable state predicates:

- `objects` -- a finite pool of slots, each free or a value object with `asset`,
  `amount`, `owner`, `spent`, `locked`, `domain` (mirrors `uvo-state::State.objects`).
  A spent object stays in its slot: the double-spend tombstone; `locked` is an
  active encumbrance (INV-13); `domain` is fixed at creation (INV-20).
- `identities` -- an identity's trusted device set and its (immutable) HIDE log
  root (mirrors `uvo-state::IdentitySnapshot`).
- `mandates` -- reduced to the `(principal, delegate)` transfer grants.
- `applied` -- the set of finalized transaction ids (`State.applied`).
- `attests` -- the attestations registry, reduced to `(attester, subject)` pairs
  (the digest is opaque and erased here).
- `onLoan` -- the set of object slots under an outstanding loan.
- `issued` -- GHOST: total issued per asset (INV-01).
- `destroyed` -- GHOST: total destroyed per asset (burn / consume / redeem), so
  INV-01 reads `UnspentOf(a) + destroyed[a] = issued[a]`. Every action accounts
  for -- and destroys, or moves -- only the **live** (unspent) portion of its
  inputs (`Live`/`LiveAmountOf`): an already-spent tombstone carries no live
  amount, which is what keeps INV-01 true even when a spent-guard is removed, so
  INV-02 is falsifiable on its own (see the separability notes below).
- `doubleSpent` -- GHOST: operations whose inputs included an already-**spent**
  object (INV-02).
- `appliedCount` -- GHOST: how often each tx id was applied (INV-12).
- `issuerActs` -- GHOST: the `(asset, identity)` pairs that performed an
  issuer-only act -- issue, burn and redeem (INV-04).
- `badTrust` -- GHOST: actions whose signer was not trusted (INV-08).
- `unauthorized` -- GHOST: actions whose signer was not authorised (INV-03).
- `mandateSpent`, `overLimit` -- GHOST: cumulative delegated spend and the
  actions that would exceed its limit (INV-09).
- `foreignTx` -- GHOST: actions carrying another economic domain (INV-10).
- `foreignObject` -- GHOST: actions that created or consumed a foreign-domain
  object (INV-20).
- `lockedUsed` -- GHOST: actions on a locked or on-loan object (INV-13).
- `classMixed` -- GHOST: transfers whose inputs span asset classes (INV-14).
- `rootChanged` -- GHOST: binds that changed an identity root (INV-18).

### Operations (`Next`)

Every instruction of `crates/uvo-execution`, with its real guards and ghost
updates:

- `Issue` -- mirrors `apply_issue`: only the asset's issuer, a positive amount, a
  trusted signer device, a fresh tx id, a free slot, transaction and object
  domains both the state's domain.
- `Transfer` -- mirrors `apply_transfer`: non-empty unspent inputs of one asset
  class owned by one identity, not encumbered, in the state's domain; **per-class
  conservation of the live inputs** (`InputTotalOf(c, Live(ins))`); an owner or a
  mandated delegate whose cumulative spend stays within the limit. An output may
  be re-minted into a consumed input's slot, which is why INV-02 tracks consuming
  a *spent* object, not a slot.
- `Delegate` / `RevokeMandate` -- mirror `apply_delegate` / `apply_revoke_mandate`:
  only the principal may grant or revoke.
- `BindIdentity` -- mirrors `apply_bind_identity`: a founding bind is self-authored
  by a declared device, an ordinary update needs a currently-trusted device, a
  recovery bind self-attests a declared device; the root is fixed (INV-18).
- `Lock` / `Unlock` -- mirror `apply_lock` / `apply_unlock`.
- `Burn` -- mirrors `apply_burn`: the class's issuer destroys objects of one class,
  lowering the supply (`destroyed`).
- `Consume` -- mirrors `apply_consume`: the common owner extinguishes its objects.
- `Redeem` -- mirrors `apply_redeem`: authorised by **both** the common owner and
  the class's issuer.
- `Exchange` -- mirrors `apply_exchange`: a two-leg atomic swap; each leg is
  modelled as 1-in/1-out of one class (per-leg conservation), every input of both
  legs authorised.
- `Lease` / `Pledge` -- mirror `apply_lease` / `apply_pledge`: the owner encumbers
  an object in favour of a counterparty (a term's clock is abstracted away; an
  already-encumbered object may not be encumbered again).
- `Lend` -- mirrors `apply_lend`: the borrower takes possession and may spend it;
  an object already on loan cannot be lent again.
- `Attest` -- mirrors `apply_attest`: the attester must be a signer and the
  statement must be new.
- `Prove` -- mirrors `apply_prove`: the record must exist and a signer must be its
  attester.

### Invariants

`TypeOK` plus twelve of the twenty invariants, listed under `INVARIANTS` in the
config: `Inv01Conservation`, `Inv02NoDoubleSpend`, `Inv03Authorised`,
`Inv04IssuerOnly`, `Inv08TrustedDevice`, `Inv09Delegation`,
`Inv10DomainSeparation`, `Inv12NoReplay`, `Inv13Locks`, `Inv14AssetDistinct`,
`Inv18IdentityContinuity`, `Inv20CrossDomain`. Each is a state predicate over a
ghost record: the guard in the operation prevents the violation, and the ghost
exists so that removing the guard makes TLC produce a counterexample that names
the invariant. This was mutation-checked per guard -- see
`docs/status/2026-12-11-uvo-final-build/formal-coverage.md` for the run log.

### Separating the coupled negatives (INV-01, INV-02, INV-14, INV-20)

An earlier revision minted every transfer output as one declared class and
checked total conservation. A class-mixed transfer then also broke conservation,
so removing the INV-14 guard tripped `Inv01Conservation` first. The model now
gives every output its **own** asset and checks conservation **per class**
(INV-01) while "the inputs share one class" is a separate guard (INV-14). Removing
the class guard admits a class-mixed transfer whose outputs reconstruct each
class, so INV-01 keeps holding and TLC reports `Inv14AssetDistinct` -- verified.

Two further couplings were removed the same way, so that each guard's removal
trips exactly its own invariant (every line probe-verified; the sweep and its
outputs are recorded in `../invariants/invariants.md`):

- **INV-02 vs INV-01 (the spent-guard).** Removing Transfer's `~ spent` guard
  used to admit a re-consumption whose outputs added unspent supply against no
  issue, so `Inv01Conservation` was reported first. Conservation and destruction
  are now stated over the **live** portion of the inputs (`Live`), which is the
  whole input set while the spent-guard is in place -- so the unmutated model is
  unchanged, and TLC's clean run of the reshaped module passes -- while a
  re-consumed tombstone carries no live amount under the mutation. The same
  reshape covers `Burn`/`Consume`/`Redeem` (destroyed = live portion) and
  `Exchange` (each leg conserves the live amount; a zero-value leg is not
  representable, so the legs alone refuse a spent input). TLC now reports
  `Inv02NoDoubleSpend` and nothing else for each spent-guard removal.
- **INV-20's consumption-side guards.** Removing Transfer's
  `objects[i].domain = MyDomain` guard used to produce **no** counterexample: no
  foreign-domain object can exist while every creation guard is in place. The
  state now seeds exactly one (slot 3, domain "D2", accounted as issued), the
  abstraction of a storage anomaly or a future cross-domain import -- the
  situation the consumption-side guards exist to refuse. The seed violates
  nothing by itself (INV-20 tracks the actions that touch it); removing the
  Transfer-side guard now trips `Inv20CrossDomain` on its own, exactly as
  removing the Issue-side guard always did.

## The ordering model (`UvoOrdering.tla`)

A single bounded round over a fixed validator set of `n = 3f + 1 = 4` nodes
(`f = 1`, a quorum of `2f + 1 = 3`), the shape `crates/uvo-net` implements. The
model carries the two checks the prototype performs as **two layers**.

**Layer 1 -- the quorum (the fundamental safety).**

- `Vote(n)` -- node `n` casts its ONE vote, for the commitment the leader sent it
  (`voted[n] = None` is the vote-at-most-once guard; the leader may have sent
  different nodes different commitments, so votes diverge under equivocation).
- `Commit(v)` -- `v` reaches a quorum: `Cardinality(VotersFor(v)) >= 2f+1`. This
  action carries **no** equivocation guard: the quorum and vote-once rules alone
  must stop two distinct values committing.

`QuorumAgreement` = no two distinct values are both committed. It follows from
**quorum intersection**: two sets of size `>= 2f+1` inside a universe of `3f+1`
cannot be disjoint (`2(2f+1) = 4f+2 > 3f+1`, so they share `>= f+1` node), and a
node votes at most once, so the shared node cannot have voted for both values --
hence the second value cannot also reach a quorum. This is the property a full
BFT proof needs and the earlier revision of this model did not state.

**Layer 2 -- the equivocation refusal (the prototype's extra check).**

- `Propose(vA, vB, subset)` -- the leader chooses the commitment it sends each
  node. This is where **equivocation** lives: it may send `vA` to `subset` and a
  different `vB` to the rest.
- `Conclude` -- records the round's decision, enabled only while the leader sent
  every node the same commitment. **The equivocation guard.**
- `DetectEquivocation` -- a leader that sent conflicting commitments is refused,
  and no node decides.

`Agreement` = no two nodes that decided decided conflicting values.
`NoSplitView` = a round with an equivocating leader lets no node decide.

All three hold (**648 distinct states, depth 10**). The two layers are
**separable**, which the mutation evidence shows (each run on a *copy* of the
module, the module on disk left byte-identical):

- Weaken the quorum threshold `>= 2f+1` on `Commit` to `>= 1` or to `>= f+1`: TLC
  reports `Error: Invariant QuorumAgreement is violated.` (a trace that votes for
  two values and commits BOTH) -- the non-vacuity of the quorum, and the property
  the previous revision lacked.
- Remove the `NoEquivocation` guard from `Conclude`: TLC reports
  `Error: Invariant Agreement is violated.` (and `NoSplitView`) -- the
  non-vacuity of the equivocation guard, unchanged from before.

`crates/uvo-net/src/sim.rs` implements both checks; that crate's docs state
exactly what it does and does not guarantee.

## The HotStuff commit-rule model (`UvoHotstuff.tla`)

`GD-0019` (2026-12-15) names the network layer's protocol: **HotStuff** (Yin,
Malkhi, Reiter, Gueta and Abraham, PODC 2019), with the **direct 3-chain commit
rule**, a QC of `2f + 1` of `3f + 1` votes and the **state commitment** as the
agreement value. This module models that commit RULE over `n = 3f + 1 = 4` nodes
(`f = 1`, a quorum of `2f + 1 = 3`) and a depth-4 block tree.

- `QC(b)` -- block `b` carries a **quorum certificate** when `qvotes[b] >= 2f+1`.
  `Vote(b)` grows the count, bounded at the quorum, and honours
  **one-vote-per-height** (`OneVotePerHeight`, maintained by `Vote` and checked by
  `TypeOK`): the votes any height's blocks gather never exceed the `n = 4` nodes.
- `Commit(b)` -- the **direct 3-chain rule**: `b` is committed when `b`, a child of
  `b`, and a grandchild of `b` EACH carry a QC.

`CommittedAgreement` = no two blocks on conflicting branches are both committed.
It follows from **quorum intersection + one-vote-per-height**: two quorums of
`2f+1` inside `3f+1` must intersect (`2(2f+1) = 4f+2 > 3f+1`), and the shared node
voted once at that height, so **at most one block per height carries a QC**. A
3-chain occupies three consecutive heights, and in this depth-4 tree every 3-chain
commit sits at height `<= 2`, so any two 3-chains' height ranges overlap and the
two committed blocks are forced to be ancestor-related.

It holds (**44560 distinct states, depth 22**). The 3-chain depth and the quorum
are each **load-bearing** (each mutation runs on a *copy* of the module, the
module on disk left byte-identical):

- Drop the grandchild conjunct from `Commit` (a 2-chain rule): TLC reports
  `Error: Invariant CommittedAgreement is violated.` -- the trace commits `bA`
  (height 1, only its child `cA`'s QC) and `dB` (height 3, only its child `eB`'s
  QC), two blocks on conflicting branches.
- Weaken the quorum (`Quorum == F + 1`): TLC reports
  `Error: Invariant CommittedAgreement is violated.` -- the trace commits two
  siblings `bA` and `bB` at height 1, each from a disjoint half of the 4 nodes.

`crates/uvo-hotstuff` is the deterministic Rust model of the same rule; neither it
nor this module is a running consensus protocol.

## The partition model (`UvoPartition.tla`)

UVO-0008 section 2.5 (**NR-17..NR-19**) requires an ordering layer whose safety
holds under partition: no two conflicting successors of one parent MAY both be
final. This module models that finality RULE over `n = 3f + 1 = 4` nodes and one
parent block with two different successors `s1` and `s2`.

- `partOf` splits the 4 nodes into two **partitions**; nodes in different
  partitions cannot exchange votes, so each partition proposes one successor
  (`prop`) and `CastVote` lets a node vote only for its own partition's proposal.
- `Finalize(s)` marks a successor **final** once `Cardinality(VotersFor(s)) >= 2f+1`.

`NoTwoConflictingFinal` = at most one successor of the parent is final. It holds
**by the quorum rule, not the transport**: a quorum for `s1` and one for `s2` are
each `2f+1 = 3` nodes, two quorums of 3 inside 4 must intersect, and a node votes
once -- so a partition cannot host two disjoint quorums (`3 + 3 = 6 > 4 = n`).

It holds (**1236 distinct states, depth 6**). Weaken the quorum
(`Quorum == F + 1`) and TLC reports
`Error: Invariant NoTwoConflictingFinal is violated.` -- the trace reaches
`final = {"s1", "s2"}` from partitions `{n0, n1}` and `{n2, n3}`, each a 2-vote
quorum. The mutation runs on a *copy* of the module, the module on disk left
byte-identical.

## The fork model (`UvoFork.tla`)

UVO-0007 section 1: a transaction is **final** when its effect "can never be
reversed or replaced by any later act of the system"; NR-18: where two histories
compete, the domain's finality rule -- not the transport -- decides which
survives. This module models the **reorganisation shape** that statement has to
survive: a bounded block tree with a genesis root and **two branches that fork at
genesis** (blocks `1..4` and `5..8`, heights 1..4).

- `Produce(b)` -- mine the next block of either branch. Both branches can be
  extended in any order: that is how a competing branch forms.
- `SetTip(t)` -- make `t` the canonical tip: ordinary progress, or a **reorg**
  through which a branch loses. Two premises: the tip is monotone in height (the
  longest branch wins ties), and the **finality guard** -- every already
  committed block stays canonical under the new tip. A block becomes
  **committed** once it lies on the canonical branch with `FinalityDepth = 2`
  further canonical blocks on top of it; the ghost `committed` records every
  block that ever was.

`NoReorgOfCommitted` = every block that was ever committed is still on the
canonical branch -- no committed transaction is ever reversed. It holds
(**125 distinct states, depth 10**) **by the guard, not by the depth**: the depth
threshold only decides *when* a block becomes final; the reorg rule is what
protects the committed prefix, exactly as the quorum rule is what protects
finality in `UvoPartition.tla`.

Every premise is **load-bearing** (each mutation runs on a *copy* of the module,
the module on disk left byte-identical; the runs are recorded in
`../invariants/invariants.md`):

- Drop the finality guard from `SetTip`: TLC reports
  `Error: Invariant NoReorgOfCommitted is violated.` -- the trace produces
  `{1, 2, 3}` and `{5, 6, 7}`, commits block `1` by raising the tip to `3`, then
  switches to `7` and strands `1` on the losing branch.
- Keep only the height clause of the guard (drop the same-branch clause): a
  switch to the deeper **other** branch trips it.
- Keep only the same-branch clause and drop the monotone tip: a retreat below a
  committed block trips it.

Two **non-vacuity probes** (the listed invariant is the witnessed state's
negation, so a violation means the state is reachable) confirm the scenario is
not empty: commits are reachable, and so is the reorganisable state -- a rival
branch produced at the canonical height. What is *not* modelled: votes, quorums,
view change, message loss, asynchrony, partition healing, time and the HIDE
signatures; finality is abstracted to the bounded depth rule (the 3-chain commit
rule itself is `UvoHotstuff.tla`, the partition case `UvoPartition.tla`), and it
is a bounded model, not a proof for every tree or depth.

## Bounds

The constants are definitions inside each module, deliberately tiny: 2 assets
(`a1`, `a2`) with distinct issuers, 2 identities, 1 device, `Amounts = {1}`,
3 object slots (one of them seeded with the foreign-domain object, see above),
3 transaction ids, `MaxOut = 2`, `MandateLimit = 0`, 2 domains and 2 roots. The
reachable graph of `UvoTransition` is **1839 distinct states at depth 4**; that
of `UvoOrdering` is 648 at depth 10 (4 nodes, 2 values, one vote phase); that of
`UvoHotstuff` is 44560 at depth 22 (4 nodes, 8 blocks over 5 heights, the vote
count per block capped at the quorum); that of `UvoPartition` is 1236 at depth 6
(4 nodes, 2 partitions, 2 successors, one vote per node); and that of `UvoFork`
is 125 at depth 10 (2 branches, 4 blocks each, `FinalityDepth = 2`) -- small on
purpose: the models show that the *guards* imply the invariants, not that a large
space was searched. The `UvoFork.cfg` bound comment records why depth 4 with
finality 2 is the smallest bound at which every premise of the reorg rule is
separately falsifiable.

- **`Amounts = {1}` and `MandateLimit = 0` are deliberate.** With a singleton
  amount set a single payment of 1 to a non-owner already exceeds a zero limit, so
  an over-limit spend (INV-09) stays representable while the state space stays
  small enough that TLC finishes in seconds. Both are BOUNDS, not protocol values.
- **`MaxOut = 2` and slot re-minting.** Two outputs let a transfer span two asset
  classes (the class-mixed illustration above). An output may be minted into a
  consumed input's slot; a spent object that is *not* re-minted stays as a
  tombstone.

## What the models do NOT establish

- **No refinement.** Nothing here proves the Rust implements these modules. The
  correspondence is by inspection, crate by crate.
- **No cryptography.** Signatures, the HIDE identity log and key management are
  abstracted away; "trusted device" is a set membership.
- **No monetary precision.** Amounts are a tiny finite set, not `u128`.
- **No lock, lease, loan or mandate *expiry*, and no mandate scope beyond the
  cumulative limit.** A lock or loan is active or absent (no `expires_at`); a
  mandate's asset / recipient scope and `valid_from` are not modelled, only its
  spend limit (INV-09). Expiry (INV-16) and scope are in the Rust tests.
- **No multi-signer or multi-owner transfers.**
- **Not all twenty invariants of the transition model.** INV-05 (Rust
  determinism), INV-06 (atomicity), INV-07 (hash-linked history), INV-11
  (unsigned quantities), INV-15 (binary encoding), INV-16 (expiry), INV-17
  (sub-mandate amplification) and INV-19 (accounting) are **not** modelled: they
  are properties of the binary codec, the type system, the clock/expiry, or the
  accounting layer. They are covered by
  `crates/uvo-execution/tests/invariants.rs` and
  `crates/uvo-format/tests/properties.rs`. The per-invariant reason is in
  `docs/status/2026-12-11-uvo-final-build/formal-coverage.md`.
- **The ordering model is not a network or a safety proof.** It models the
  quorum-intersection safety over a *static* validator set with votes and no
  message loss, plus the prototype's equivocation refusal. It does not model
  message loss, re-ordering, asynchrony, view change, membership change or the
  HIDE envelope signatures, and the intersection argument here is over the
  reachable states of the bounded model, not a parametric proof for every `f`.
- **The HotStuff model is the commit RULE, not the protocol.** `UvoHotstuff.tla`
  models the direct 3-chain rule over a bounded block tree; it is **not the
  paper's full safety/liveness proof**, and it does not model message loss,
  re-ordering, asynchrony, view change, leader election, the lock/unlock voting
  rule, pipelining, membership change, checkpointing/state-sync or the HIDE
  signatures. The intersection argument is over the reachable states of the
  `n = 4` model, **not a parametric proof for every `f`**, and it is not a
  refinement proof of `crates/uvo-hotstuff`.
- **The partition model is the finality RULE, not a transport.** `UvoPartition.tla`
  shows the partition hazard is closed by the *quorum rule* over a total
  partition; it does not model message loss within a partition, re-ordering,
  asynchrony, partition healing/merging, membership change, time (NR-19's
  wall-clock prohibition) or the commitment comparison of NR-14/NR-16, and it is
  not a parametric proof for every `f`.
- **The fork model is the reorg RULE, not a consensus protocol.** `UvoFork.tla`
  shows that the committed prefix survives a competing branch when the reorg
  rule refuses to strand it; it does not model votes, quorums, view change,
  message loss, asynchrony, partition healing, membership change, time or the
  HIDE signatures, and its `FinalityDepth = 2` is a bounded stand-in for the
  per-profile finality rule, not the rule itself. It is a bounded model (2
  branches, 4 blocks each), not a proof for every tree or depth, and it does not
  say when a branch *should* win -- only that whatever became final is not
  reversed.

## A modelling lesson recorded here

The first version computed the unspent total with
`SumOf({ objects[i].amount : i \in S })`. TLC reported an INV-01 violation at the
second issue: `{1, 1}` is a **set**, so the two equal amounts collapsed to one
and the total was under-counted. The sum must be taken over the **index set**
with a function (`SumOver(S, [i \in ObjectIds |-> objects[i].amount])`), never
over the set of values. A model that cannot fail its invariants for a reason like
this is not being checked at all.
