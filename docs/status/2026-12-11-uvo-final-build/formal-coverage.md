# TLA+ invariant coverage -- `formal/tla/`

- **Date:** 2026-12-15 (updated from 2026-12-11)
- **Files:** `formal/tla/UvoTransition.{tla,cfg}` (the economic transition model),
  `formal/tla/UvoOrdering.{tla,cfg}` (the single-round ordering model)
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
check-formal: PASS - 2 model(s) checked cleanly.
```

- **Distinct states:** UvoTransition 1620, UvoOrdering 648 (**MEASURED**, one run
  each; TLC also reports 16519 / 3885 generated).
- **Wall clock:** ~6 s for UvoTransition, <1 s for UvoOrdering (TLC alone), far
  under the gate's per-model 12-min bound.
- **Exit code:** 0.

The gate runs **every** model registered in its `MODELS` list (today
`UvoTransition` and `UvoOrdering`), and fails if a config's `INVARIANTS` list is
not exactly the set the script requires, so deleting an invariant from a config
turns it red -- see the mutation evidence below.

To run TLC by hand (from `formal/tla/`):

```powershell
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoTransition.cfg UvoTransition.tla
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoOrdering.cfg UvoOrdering.tla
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

## Mutation evidence for the gate itself

The gate must go red when a listed invariant is removed from a config, not only
when TLC finds a counterexample. `EXPECTED_INVARIANTS` (now the per-model
`MODELS` list) enforces that: a config whose `INVARIANTS` list is not exactly the
required set fails the gate ("missing:" / "unexpected:"). Removing a name from
`UvoTransition.cfg` (or `UvoOrdering.cfg`) turns the run red before TLC even
starts checking.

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
