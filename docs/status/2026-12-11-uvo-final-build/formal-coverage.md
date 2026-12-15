# TLA+ invariant coverage -- `formal/tla/`

- **Date:** 2026-12-15 (updated from 2026-12-11)
- **Files:** `formal/tla/UvoTransition.{tla,cfg}` (the economic transition model),
  `formal/tla/UvoOrdering.{tla,cfg}` (the single-round ordering model),
  `formal/tla/UvoHotstuff.{tla,cfg}` (the HotStuff 3-chain commit model) and
  `formal/tla/UvoPartition.{tla,cfg}` (the partition-protection model)
- **Gate:** `node scripts/check-formal.mjs` (also the `formal` job in `.github/workflows/ci.yml`)

This is what the bounded **models** check, and -- for each of the twenty
invariants -- whether the transition abstraction can express it. It is not a
refinement proof; see `formal/tla/README.md`.

## The gate run

```
$ node scripts/check-formal.mjs
check-formal: UvoTransition: config lists all 13 expected invariants.
... Model checking completed. No error has been found.
16519 states generated, 1620 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 4.
check-formal: UvoTransition: PASS - TLC found no error; 1620 distinct states.
check-formal: UvoOrdering: config lists all 4 expected invariants.
... Model checking completed. No error has been found.
3885 states generated, 648 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 10.
check-formal: UvoOrdering: PASS - TLC found no error; 648 distinct states.
check-formal: UvoHotstuff: config lists all 2 expected invariants.
... Model checking completed. No error has been found.
256472 states generated, 44560 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 22.
check-formal: UvoHotstuff: PASS - TLC found no error; 44560 distinct states.
check-formal: UvoPartition: config lists all 2 expected invariants.
... Model checking completed. No error has been found.
2484 states generated, 1236 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 6.
check-formal: UvoPartition: PASS - TLC found no error; 1236 distinct states.
check-formal: PASS - 4 model(s) checked cleanly.
```

- **Distinct states:** UvoTransition 1620, UvoOrdering 648, UvoHotstuff 44560,
  UvoPartition 1236 (**MEASURED**, one run each; TLC also reports 16519 / 3885 /
  256472 / 2484 generated).
- **Wall clock:** ~6 s for UvoTransition, ~1 s each for the other three (TLC
  alone), far under the gate's per-model 12-min bound.
- **Exit code:** 0.

The gate runs **every** model registered in its `MODELS` list (today
`UvoTransition`, `UvoOrdering`, `UvoHotstuff` and `UvoPartition`), and fails if a
config's `INVARIANTS` list is not exactly the set the script requires, so deleting
an invariant from a config turns it red -- see the mutation evidence below.

To run TLC by hand (from `formal/tla/`):

```powershell
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoTransition.cfg UvoTransition.tla
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoOrdering.cfg UvoOrdering.tla
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoHotstuff.cfg UvoHotstuff.tla
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoPartition.cfg UvoPartition.tla
```

## Coverage of the twenty invariants

`TypeOK` (the state is well-typed) is checked too but is not an INV id. All
sixteen `TxBody` instructions are modelled: Issue, Transfer, Delegate,
RevokeMandate, BindIdentity, Lock, Unlock, Burn, Consume, Redeem, Exchange,
Lease, Pledge, Lend, Attest, Prove.

| INV | Property | Modelled? | Where it appears in the model |
|---|---|---|---|
| INV-01 | Quantity conservation per asset class | **yes** | `Inv01Conservation` -- `UnspentOf(a) + destroyed[a] = issued[a]` |
| INV-02 | No double-spend | **yes** | `Inv02NoDoubleSpend` -- `doubleSpent = {}` |
| INV-03 | Every operation authorised | **yes** | `Inv03Authorised` -- `unauthorized = {}` |
| INV-04 | Issuance/burn/redeem only by the issuer | **yes** | `Inv04IssuerOnly` -- `\A p \in issuerActs : p[2] = IssuerOf[p[1]]` |
| INV-05 | Deterministic `F(S,T)=S'` | no | a property of the Rust `apply`, not of the modelled relation |
| INV-06 | Atomicity of local transactions | no | a property of the Rust `apply` (clone-then-commit) |
| INV-07 | Hash-linked history | no | a property of the `TxId` codec (SHA-256 of canonical body) |
| INV-08 | Revocations respected | **yes** | `Inv08TrustedDevice` -- `badTrust = {}` |
| INV-09 | Delegation limits respected | **yes** | `Inv09Delegation` -- `mandateSpent[k] <= MandateLimit` /\ `overLimit = {}` |
| INV-10 | Economic domains separated | **yes** | `Inv10DomainSeparation` -- `foreignTx = {}` |
| INV-11 | No negative balances | no | a property of the unsigned `Quantity` type |
| INV-12 | No reuse of finalized transactions | **yes** | `Inv12NoReplay` -- `appliedCount[t] <= 1` |
| INV-13 | Locks/encumbrances respected | **yes** | `Inv13Locks` -- `lockedUsed = {}` (a lock or loan is active/absent; no expiry) |
| INV-14 | Assets of different issuers are distinct | **yes** | `Inv14AssetDistinct` -- `classMixed = {}` |
| INV-15 | Binary representation compatibility | no | a property of the canonical CBOR codec |
| INV-16 | Expiry conditions respected | no | needs a clock the model does not carry |
| INV-17 | No privilege amplification | no | needs nested mandates the model reduces away |
| INV-18 | Identity continuity across recovery | **yes** | `Inv18IdentityContinuity` -- `rootChanged = {}` /\ root `= GenesisRoot` |
| INV-19 | Accounting obligations conserved | no | the entity-level restatement of INV-01 |
| INV-20 | Cross-domain migration consistency | **yes** | `Inv20CrossDomain` -- `foreignObject = {}` |

**Twelve modelled** (INV-01/02/03/04/08/09/10/12/13/14/18/20). The eight not
modelled are outside a pure state-transition abstraction (implementation, codec,
type system, clock); stating them in this model would be faking it. They are
covered by `crates/uvo-execution/tests/invariants.rs` and
`crates/uvo-format/tests/properties.rs`.

## Liveness: each modelled invariant fails when its guard is removed

A predicate that can never be false pins nothing. Each modelled invariant was
mutation-checked: remove the single guard it mirrors, re-run TLC, see it report
the invariant (VERIFIED -- each line below was observed), on a **copy** of the
module, so the file on disk is byte-identical before and after. The harness is
`node`-driven; the command for each run is the hand-run TLC command above.

| Invariant | Guard removed from `UvoTransition.tla` | TLC output observed |
|---|---|---|
| `Inv01Conservation` | `OutputTotalOf(c, k, outs) = InputTotalOf(c, ins)` (Transfer) | `Error: Invariant Inv01Conservation is violated.` |
| `Inv01Conservation` | `outA.asset = objects[inA].asset /\ outA.amount = objects[inA].amount` (Exchange leg A) | `Error: Invariant Inv01Conservation is violated.` |
| `Inv03Authorised` | `Authorised(CommonOwner(objectsIn), sid, sdev)` (Consume) | `Error: Invariant Inv03Authorised is violated.` |
| `Inv03Authorised` | `Authorised(attester, sid, sdev)` (Attest) | `Error: Invariant Inv03Authorised is violated.` |
| `Inv03Authorised` | `Authorised(attester, sid, sdev)` (Prove) | `Error: Invariant Inv03Authorised is violated.` |
| `Inv03Authorised` | `sid = principal` (RevokeMandate) | `Error: Invariant Inv03Authorised is violated.` |
| `Inv04IssuerOnly` | `IsIssuer(a, sid)` (Issue) | `Error: Invariant Inv04IssuerOnly is violated.` |
| `Inv04IssuerOnly` | `IsIssuer(CommonAsset(objectsIn), sid)` (Burn) | `Error: Invariant Inv04IssuerOnly is violated.` |
| `Inv04IssuerOnly` | `IsIssuer(CommonAsset(objectsIn), sid)` (Redeem) | `Error: Invariant Inv04IssuerOnly is violated.` |
| `Inv09Delegation` | `WithinLimit(owner, sid, k, outs)` (Transfer) | `Error: Invariant Inv09Delegation is violated.` |
| `Inv12NoReplay` | `t \notin applied` (Transfer) | `Error: Invariant Inv12NoReplay is violated.` |
| `Inv13Locks` | `~ objects[i].locked` (Transfer input) | `Error: Invariant Inv13Locks is violated.` |
| `Inv13Locks` | `~ objects[slot].locked` (Lease) | `Error: Invariant Inv13Locks is violated.` |
| `Inv13Locks` | `~ objects[slot].locked` (Pledge) | `Error: Invariant Inv13Locks is violated.` |
| `Inv13Locks` | `slot \notin onLoan` (Lend) | `Error: Invariant Inv13Locks is violated.` |
| `Inv14AssetDistinct` | `\A i, j \in ins : objects[i].asset = objects[j].asset` (Transfer) | `Error: Invariant Inv14AssetDistinct is violated.` |
| `Inv18IdentityContinuity` | `newRoot = identities[identity].root` (BindIdentity) | `Error: Invariant Inv18IdentityContinuity is violated.` |
| `Inv20CrossDomain` | `objDomain = MyDomain` (Issue) | `Error: Invariant Inv20CrossDomain is violated.` |

Every new instruction's guard is exercised above: Burn and Redeem trip
INV-04, Consume / Attest / Prove / RevokeMandate trip INV-03, Exchange trips
INV-01, Lease / Pledge / Lend trip INV-13. Two gaps are stated as facts, not
faked:

- **INV-02.** Removing Transfer's `~ objects[i].spent` guard admits re-consuming
  a spent object, but the outputs then add unspent supply against no issue, so
  TLC reports `Inv01Conservation` first. INV-02 and INV-01 are coupled in this
  encoding; INV-02's own falsification is not isolated.
- **INV-20, the Transfer guard.** Removing Transfer's
  `objects[i].domain = MyDomain` guard alone produces **no** counterexample: no
  foreign-domain object can exist while the `Issue` guard is in place, and
  removing *that* guard trips INV-20 by itself. The Transfer guard is
  defence-in-depth.

## The ordering model

`formal/tla/UvoOrdering.tla` models one agreement round over a fixed validator
set of `n = 3f + 1 = 4` nodes (`f = 1`, quorum `2f + 1 = 3`) in **two layers**,
and states three predicates.

**Layer 1, the quorum (the fundamental safety).** A vote phase: each node votes
once (`Vote`), and a value is **committed** when `Cardinality(VotersFor(v)) >=
2f+1` (`Commit`). The predicate is `QuorumAgreement` -- **no two distinct values
are both committed** -- justified by quorum intersection: two sets of size
`>= 2f+1` in a universe of `3f+1` cannot be disjoint (`2(2f+1) = 4f+2 > 3f+1`),
and a node votes at most once, so the shared node cannot have voted for both
values. This is the `2f+1`-of-`3f+1` property a full BFT proof needs, and the one
the previous revision of this model did **not** state.

**Layer 2, the equivocation refusal (the prototype's extra check).**
`Agreement` (no two nodes that decided decided conflicting values) and
`NoSplitView` (a round whose leader equivocated lets no node decide), unchanged.

All three hold (648 distinct states, depth 10). The layers are **separable** and
each guard is load-bearing (VERIFIED; each mutation runs on a copy of the module,
the module on disk byte-identical before and after):

| Predicate | Guard mutated | TLC output observed |
|---|---|---|
| `QuorumAgreement` | `Cardinality(VotersFor(v)) >= Quorum` -> `>= 1` (Commit) | `Error: Invariant QuorumAgreement is violated.` |
| `QuorumAgreement` | `Cardinality(VotersFor(v)) >= Quorum` -> `>= F + 1` (Commit) | `Error: Invariant QuorumAgreement is violated.` |
| `Agreement` | `NoEquivocation` (Conclude) -> `TRUE` | `Error: Invariant Agreement is violated.` |

The `QuorumAgreement` traces vote for two values and commit BOTH; the
`Agreement` trace equivocates and decides two conflicting values. This models the
checks the loopback prototype `crates/uvo-net` performs; it still does **not**
model message loss, asynchrony, view change, membership change or the HIDE
envelope signatures, and the intersection argument is over the bounded model's
reachable states, not a parametric proof for every `f`.

## The HotStuff commit-rule model (`UvoHotstuff.tla`)

`GD-0019` (2026-12-15) names the network layer's protocol: **HotStuff** (Yin,
Malkhi, Reiter, Gueta and Abraham, PODC 2019), with the **direct 3-chain commit
rule**, a QC of `2f + 1` of `3f + 1` votes, and the **state commitment** as the
agreement value. `UvoHotstuff.tla` is the bounded TLA+ model of that commit RULE,
over `n = 3f + 1 = 4` nodes (`f = 1`, quorum 3) and a depth-4 block tree.

- A block carries a **QC** when at least `2f + 1 = 3` of the 4 nodes voted for it
  (`QC(b) == qvotes[b] >= Quorum`). A node casts at most one vote at each height
  (`Vote`; `TypeOK` carries the one-vote-per-height rule).
- `Commit(b)` is the **direct 3-chain rule**: `b` is committed when `b`, a child
  of `b`, and a grandchild of `b` EACH carry a QC.
- The safety predicate is **`CommittedAgreement`**: no two blocks on conflicting
  branches are both committed -- equivalently, any two committed blocks are
  ancestor-related.

**Why it holds (quorum intersection + one-vote-per-height).** Two quorums of
`2f + 1` inside `3f + 1` must intersect (`2(2f+1) = 4f+2 > 3f+1`), and the shared
node voted once at that height, so **at most one block per height can carry a
QC**. A 3-chain occupies three consecutive heights; in this depth-4 tree every
3-chain commit sits at height `<= 2`, so the height ranges of any two 3-chains
overlap and the single-QC-per-height fact forces the two committed blocks to be
ancestor-related.

**Verdict and mutation evidence.** `CommittedAgreement` holds over the reachable
states (**44560 distinct states, depth 22, VERIFIED**). Both the 3-chain depth and
the quorum are load-bearing (each run edits a *copy*; the module on disk is
byte-identical, `sha256 ab31d444...fab2`):

| Mutation | Guard removed / weakened | TLC reports |
|---|---|---|
| 2-chain | drop the grandchild conjunct in `Commit` (`b` and its child only) | `Error: Invariant CommittedAgreement is violated.` |
| quorum `f+1` | `Quorum == 2 * F + 1` -> `F + 1` | `Error: Invariant CommittedAgreement is violated.` |

The 2-chain trace commits `{"bA", "dB"}` -- `bA` at height 1 (needing only its
child `cA`'s QC) and `dB` at height 3 (needing only its child `eB`'s QC), two
blocks on conflicting branches. The `f+1` trace commits `{"bA", "bB"}` -- two
siblings at height 1, each gathering a 2-vote quorum from a disjoint half of the
4 nodes.

**Non-vacuity (VERIFIED).** A probe invariant `committed = {}` is reported
violated, so a block IS reachable as committed; a probe
`Cardinality(committed) <= 1` is reported violated, so a state with TWO committed
blocks (both ancestor-related) is reachable. The predicate is not vacuous.

**Honesty.** This is a bounded MODEL (`n = 4`), **not a proof for all `f`** and
**not a refinement proof of the Rust**. It models the commit RULE, not the paper's
full protocol: no message loss, re-ordering, asynchrony, view change, leader
election, lock/unlock voting rule, pipelining, membership change, checkpointing,
state-sync or liveness, and none of the HIDE signatures. `GD-0019` and
`crates/uvo-hotstuff` say the same thing in their own words: the Rust crate is a
deterministic model of the same rule, and neither is a running protocol.

## The partition model (`UvoPartition.tla`)

`spec/consensus/network.md` section 2.5 (**NR-17..NR-19**) requires that a domain
with more than one writer MUST run an ordering layer whose safety holds under
partition: no two conflicting successors of one parent MAY both be final.
`UvoPartition.tla` is the bounded model of that finality RULE under a total
partition, over `n = 3f + 1 = 4` nodes and one parent block with two different
successors `s1` and `s2`.

- The 4 nodes are split into two **partitions** (`partOf`); nodes in different
  partitions cannot exchange votes, so each partition proposes one successor
  (`prop`) and a node votes only for its own partition's proposal (`CastVote`).
- A successor is **final** when at least `2f + 1 = 3` nodes voted for it
  (`Finalize`).
- The safety predicate is **`NoTwoConflictingFinal`**: at most one successor of
  the parent is final.

**Why it holds -- the partition hazard is closed by the quorum rule, not the
transport.** A quorum for `s1` needs `2f + 1 = 3` nodes, likewise for `s2`; two
quorums of 3 inside 4 must intersect (`2(2f+1) > 3f+1`), and a node votes once, so
the shared node cannot have voted for both. Equivalently a partition cannot host
two disjoint quorums (`3 + 3 = 6 > 4 = n`). The transport is not what makes this
safe, and no transport can make a too-small quorum safe.

**Verdict and mutation evidence.** `NoTwoConflictingFinal` holds over the reachable
states (**1236 distinct states, depth 6, VERIFIED**). The quorum is load-bearing
(the run edits a *copy*; the module on disk is byte-identical,
`sha256 f48aaebd...eaa3`):

| Mutation | Guard weakened | TLC reports |
|---|---|---|
| quorum `f+1` | `Quorum == 2 * F + 1` -> `F + 1` | `Error: Invariant NoTwoConflictingFinal is violated.` |

The `f+1` trace reaches `final = {"s1", "s2"}`: partition 1 is `{n0, n1}`
proposing `s1` and partition 2 is `{n2, n3}` proposing `s2`, and each gathers a
2-vote quorum from its own half. **Non-vacuity (VERIFIED):** a probe invariant
`final = {}` is reported violated, so a successor IS reachable as final.

**Honesty.** This is a bounded MODEL (`n = 4`), **not a proof for all `f`**. It
models the finality RULE under a total partition, **not a transport** and not a
synchronisation protocol: no message loss within a partition, re-ordering,
asynchrony, view change, leader election, partition healing/merging, membership
change, time or the wall-clock prohibition (NR-19), the HIDE signatures or the
commitment comparison of NR-14/NR-16. `GD-0019` records the same limitation.

## Mutation evidence for the gate itself

The gate must go red when a listed invariant is removed from a config, not only
when TLC finds a counterexample. `EXPECTED_INVARIANTS` (now the per-model
`MODELS` list) enforces that: a config whose `INVARIANTS` list is not exactly the
required set fails the gate ("missing:" / "unexpected:"). Removing a name from
`UvoTransition.cfg` (or `UvoOrdering.cfg`, `UvoHotstuff.cfg`, `UvoPartition.cfg`)
turns the run red before TLC even starts checking.

Every mutation above was driven by a **scratch harness that edits TEMP copies** of
the modules; the repository `.tla` files are read but never written, and the
harness records their `sha256` before and after and fails if they differ. The two
new modules were unchanged across all six runs
(`UvoHotstuff.tla` `sha256 ab31d444fb764cd615fa1b596cd9a57b48b233f03a8de1880ccfb8f1ccd1fab2`,
`UvoPartition.tla` `sha256 f48aaebdc97b14300132ff995b5bee5a1705fc951aa84196ae1f8c840df0eaa3`,
before and after, VERIFIED), and `node scripts/check-formal.mjs` re-ran green
afterwards.

## A defect this round fixed: making INV-14 separable from INV-01

In the previous revision every transfer output was minted as one declared asset
class and conservation was checked as a single total. A **class-mixed** transfer
(a case the INV-14 guard forbids) then also broke conservation, so removing the
class guard tripped `Inv01Conservation` first -- INV-14's independent
falsification was not isolated.

Fixed by giving each output its **own** asset and checking conservation **per
class** (INV-01) while "the inputs share one class" is its own guard (INV-14), and
by allowing an output to be re-minted into a consumed input's slot. Removing the
class guard now admits a class-mixed transfer whose outputs reconstruct each
class: INV-01 keeps holding and TLC reports `Inv14AssetDistinct is violated`
(VERIFIED).

## Scope notes

- **Model, not proof.** TLC checks the predicates over the reachable states of
  each abstraction; nothing here proves the Rust refines the module.
- **Bounds chosen to stay small and live:** 2 assets, 2 identities, 1 device,
  `Amounts = {1}`, 2 object slots, 3 transaction ids, `MaxOut = 2`,
  `MandateLimit = 0`, 2 domains, 2 roots. `MaxOut = 2` is what keeps a class-mixed
  transfer reachable; `Amounts = {1}` with `MandateLimit = 0` is what keeps the
  state space small enough for TLC to finish in seconds while leaving an
  over-limit spend (INV-09) representable.
- **`docs/invariants-status.md`:** it states that the model checks twelve
  invariants, which matches the model -- the earlier note here that it "still says
  six" is obsolete and has been removed.
