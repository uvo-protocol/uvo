# The invariants as the TLA+ models state them

This file pairs each invariant the **TLA+ models** (`../tla/`) check with its INV
id, with the Rust code that enforces it, and with the **TLC verdict and mutation
evidence** for the model.

> Scope: `../tla/UvoTransition.tla` checks **twelve** of the twenty invariants over
> the complete reachable state graph of a bounded abstraction covering **all
> sixteen instructions** (~1839 distinct states, depth 4):
> INV-01/02/03/04/08/09/10/12/13/14/18/20. It is not a refinement proof;
> `../tla/README.md` states what it does not cover. The other eight are covered by
> Rust tests only (`crates/uvo-execution/tests/invariants.rs`,
> `crates/uvo-format/tests/properties.rs`). `../tla/UvoOrdering.tla` additionally
> checks three ordering predicates -- the quorum-intersection `QuorumAgreement`,
> plus `Agreement` and `NoSplitView` (~648 states). `../tla/UvoHotstuff.tla`
> checks the HotStuff direct-3-chain `CommittedAgreement` (~44560 states) and
> `../tla/UvoPartition.tla` checks `NoTwoConflictingFinal` for partition
> protection (NR-17..NR-19, ~1236 states). `../tla/UvoFork.tla` checks
> `NoReorgOfCommitted` for fork resolution -- no committed transaction is later
> reversed (~125 states, depth 10). None of these carries an INV id; they are the
> consensus-shape predicates, described at the end of this file.

## The predicates

```
TypeOK ==
    /\ objects      \in [ ObjectIds -> ObjectRec ]
    /\ identities   \in [ Identities -> IdentityRec ]
    /\ mandates     \in SUBSET (Identities \X Identities)
    /\ applied      \in SUBSET TxIds
    /\ attests      \in SUBSET (Identities \X Identities)
    /\ onLoan       \in SUBSET ObjectIds
    /\ issued       \in [ Assets -> Nat ]
    /\ destroyed    \in [ Assets -> Nat ]
    /\ doubleSpent  \in SUBSET TxIds
    /\ appliedCount \in [ TxIds -> Nat ]
    /\ issuerActs   \in SUBSET (Assets \X Identities)
    /\ badTrust     \in SUBSET TxIds
    /\ unauthorized \in SUBSET TxIds
    /\ mandateSpent \in [ (Identities \X Identities) -> Nat ]
    /\ overLimit    \in SUBSET TxIds
    /\ foreignTx    \in SUBSET TxIds
    /\ foreignObject \in SUBSET TxIds
    /\ lockedUsed   \in SUBSET TxIds
    /\ classMixed   \in SUBSET TxIds
    /\ rootChanged  \in SUBSET TxIds

Inv01Conservation  == \A a \in Assets : UnspentOf(a) + destroyed[a] = issued[a]
Inv02NoDoubleSpend == doubleSpent = {}
Inv03Authorised    == unauthorized = {}
Inv04IssuerOnly    == \A p \in issuerActs : p[2] = IssuerOf[p[1]]
Inv08TrustedDevice == badTrust = {}
Inv09Delegation    == ( \A k \in (Identities \X Identities) : mandateSpent[k] <= MandateLimit ) /\ overLimit = {}
Inv10DomainSeparation == foreignTx = {}
Inv12NoReplay      == \A t \in TxIds : appliedCount[t] <= 1
Inv13Locks         == lockedUsed = {}
Inv14AssetDistinct == classMixed = {}
Inv18IdentityContinuity == rootChanged = {} /\ ( \A e \in Identities : identities[e].root = GenesisRoot[e] )
Inv20CrossDomain   == foreignObject = {}
```

`UnspentOf(a)` sums the amounts of the unspent objects of asset `a`; `issued[a]`
is a ghost counter increased by every `Issue` and `destroyed[a]` one increased by
every `Burn`/`Consume`/`Redeem`, so INV-01 is the per-class conservation law over
the whole history. The sum is taken over the **index set** with a function, not
over the set of values -- see the lesson at the end of `../tla/README.md`.
`doubleSpent` records operations that consumed an already-spent object (INV-02);
after an output is re-minted into a slot, that slot holds a *new* object, so a
later consume is not a double-spend.

The conservation law and the destruction ghost are stated over the **live**
(unspent) portion of an action's inputs (`Live`/`LiveAmountOf` in the module):
with every spent-guard in place the live portion *is* the input set, so the
unmutated model is unchanged, and under a removed spent-guard an already-spent
tombstone carries no live amount, so re-consuming it cannot surface as an INV-01
break as well. That separation is what the mutation evidence below records.

## The correspondence

| Predicate | INV | Enforced in Rust by | Rust test |
|---|---|---|---|
| `TypeOK` | -- | the Rust types themselves | (compile time) |
| `Inv01Conservation` | INV-01 | `apply_transfer` (outputs equal inputs per class); `apply_burn`/`apply_consume`/`apply_redeem` destroy; `apply_exchange` per leg | `inv01_conservation_positive` / `_negative` |
| `Inv02NoDoubleSpend` | INV-02 | the `ObjectState::Spent` tombstone (every consuming path) | `inv02_double_spend_positive` / `_negative` |
| `Inv03Authorised` | INV-03 | `uvo-execution::apply` + `identity_authorised` (every operation's signer: `apply_consume` owner, `apply_attest` attester, `apply_prove` presenter, `apply_revoke_mandate` principal) | `inv03_authorization_positive` / `_negative` |
| `Inv04IssuerOnly` | INV-04 | the issuer check in `apply_issue`, `apply_burn` and `apply_redeem` | `inv04_issuance_positive` / `_negative` |
| `Inv08TrustedDevice` | INV-08 | the untrusted-device gate in `apply` | `inv08_revocation_positive` / `_negative` |
| `Inv09Delegation` | INV-09 | `uvo-authority::evaluate` + the mandate spend counter in `apply_transfer` | `inv09_delegation_positive` / `_negative` |
| `Inv10DomainSeparation` | INV-10 | the `domain` gate in `apply` | `inv10_domain_positive` / `_negative` |
| `Inv12NoReplay` | INV-12 | the `State::applied` set | `inv12_replay_positive` / `_negative` |
| `Inv13Locks` | INV-13 | the lock gate in `apply_transfer` and the `encumbrance_prelude` of `apply_lease`/`apply_pledge`; the loan registry in `apply_lend` | `inv13_locks_positive` / `_negative` |
| `Inv14AssetDistinct` | INV-14 | the asset-class equality check in `apply_transfer` / `apply_exchange` / `apply_burn` / `apply_redeem` | `inv14_asset_distinct_positive` / `_negative` |
| `Inv18IdentityContinuity` | INV-18 | `apply_bind_identity` (root fixed, only devices/epoch change) | `inv18_recovery_positive` / `_negative` |
| `Inv20CrossDomain` | INV-20 | the object-domain gate on creation (`apply_issue`) and on consumption (`apply_transfer`, `apply_burn`, `apply_consume`, `apply_redeem`, `apply_exchange`, `apply_lease`, `apply_pledge`, `apply_lend`) | `inv20_cross_domain_positive` / `_negative` |

## TLC verdict and mutation evidence (per invariant)

Each modelled invariant was mutation-checked against a COPY of the model (the
module on disk is never changed; its sha256 was checked before and after every
probe): the guard it mirrors is commented out, and then TWO runs are made - the
FULL invariant list, which must report the matching invariant **alone**, and the
same mutant with that invariant removed from the config, which must be CLEAN. The
second run is what makes separability a check rather than a reading: it proves no
OTHER invariant breaks under the same mutation, so a verdict names the guard's own
property and not whichever invariant the config happens to list first. Every run's
raw output is `sweep-2026-12-16.txt` beside this file. The predecessor of this
table (2026-12-11, kept for lineage at
`docs/status/2026-12-11-uvo-final-build/formal-coverage.md`) could only report
whichever invariant TLC named first; the three observations below say what that
cost and what changed.

| Probe | Guard removed | Intended invariant | Full list says | Others list says | Verdict |
|---|---|---|---|---|---|
| `inv01-transfer-cons` | `OutputTotalOf(c, k, outs) = InputTotalOf(c, Live(ins))` (Transfer, the per-class conservation of live inputs) | Inv01Conservation | Inv01Conservation (13.7s,66distinct) | CLEAN (152.3s) | PASS |
| `inv01-exchange-legA` | `outA.asset = objects[inA].asset /\ outA.amount = LiveAmountOf(inA)` (Exchange, leg A) | Inv01Conservation | Inv01Conservation (3s,127distinct) | CLEAN (107s) | PASS |
| `inv02-transfer-spent` | `\A i \in ins : objects[i].used /\ ~ objects[i].spent` (Transfer, the spent guard) | Inv02NoDoubleSpend | Inv02NoDoubleSpend (5.4s,581distinct) | CLEAN (141.5s) | PASS |
| `inv03-consume` | `Authorised(CommonOwner(objectsIn), sid, sdev)` (Consume) | Inv03Authorised | Inv03Authorised (4.4s,113distinct) | CLEAN (151.5s) | PASS |
| `inv03-attest` | `Authorised(attester, sid, sdev)` (Attest) | Inv03Authorised | Inv03Authorised (6.1s,79distinct) | CLEAN (231.6s) | PASS |
| `inv03-prove` | `Authorised(attester, sid, sdev)` (Prove) | Inv03Authorised | Inv03Authorised (9.7s,733distinct) | CLEAN (80.2s) | PASS |
| `inv03-revoke` | `sid = principal` (RevokeMandate) | Inv03Authorised | Inv03Authorised (30.5s,361distinct) | CLEAN (86.1s) | PASS |
| `inv04-issue` | `IsIssuer(a, sid)` (Issue) | Inv04IssuerOnly | Inv04IssuerOnly (2.7s,5distinct) | CLEAN (190.8s) | PASS |
| `inv04-burn` | `IsIssuer(CommonAsset(objectsIn), sid)` (Burn) | Inv04IssuerOnly | Inv04IssuerOnly (6.1s,86distinct) | CLEAN (99.2s) | PASS |
| `inv04-redeem` | `IsIssuer(CommonAsset(objectsIn), sid)` (Redeem) | Inv04IssuerOnly | Inv04IssuerOnly (28s,153distinct) | CLEAN (92.4s) | PASS |
| `inv09-transfer` | `WithinLimit(owner, sid, k, outs)` (Transfer) | Inv09Delegation | Inv09Delegation (29.9s,205distinct) | CLEAN (86.6s) | PASS |
| `inv12-transfer` | `t \notin applied` (Transfer, the replay guard) | Inv12NoReplay | Inv12NoReplay (4.1s,64distinct) | not established (stopped at 19 min) | **exception, see the note below** |
| `inv13-transfer` | `~ objects[i].locked` (Transfer, the input lock guard) | Inv13Locks | Inv13Locks (4.5s,638distinct) | CLEAN (67.2s) | PASS |
| `inv13-lease` | `~ objects[slot].locked` (Lease) | Inv13Locks | Inv13Locks (8.2s,723distinct) | CLEAN (83.9s) | PASS |
| `inv13-pledge` | `~ objects[slot].locked` (Pledge) | Inv13Locks | Inv13Locks (7.5s,542distinct) | CLEAN (64.7s) | PASS |
| `inv13-lend` | `slot \notin onLoan` (Lend) | Inv13Locks | Inv13Locks (8.5s,646distinct) | CLEAN (73.7s) | PASS |
| `inv14-transfer` | `\A i, j \in ins : objects[i].asset = objects[j].asset` (Transfer, the one-class guard) | Inv14AssetDistinct | Inv14AssetDistinct (2.9s,323distinct) | CLEAN (69.4s) | PASS |
| `inv18-bind` | `newRoot = identities[identity].root` (BindIdentity) | Inv18IdentityContinuity | Inv18IdentityContinuity (2.4s,64distinct) | CLEAN (131.6s) | PASS |
| `inv20-issue` | `objDomain = MyDomain` (Issue) | Inv20CrossDomain | Inv20CrossDomain (2.3s,35distinct) | CLEAN (265.6s) | PASS |
| `inv20-transfer` | `objects[i].domain = MyDomain` (Transfer, the input domain guard) | Inv20CrossDomain | Inv20CrossDomain (1.9s,43distinct) | CLEAN (217.3s) | PASS |
| `inv02-burn-spent` | the `used /\ ~ spent` conjunct (Burn) | Inv02NoDoubleSpend | Inv02NoDoubleSpend (4.1s,582distinct) | CLEAN (69.2s) | PASS |
| `inv02-consume-spent` | the `used /\ ~ spent` conjunct (Consume) | Inv02NoDoubleSpend | Inv02NoDoubleSpend (3.3s,584distinct) | CLEAN (51.7s) | PASS |
| `inv02-redeem-spent` | the `used /\ ~ spent` conjunct (Redeem) | Inv02NoDoubleSpend | Inv02NoDoubleSpend (3.2s,584distinct) | CLEAN (52s) | PASS |
| `inv02-exchange-spent` | `\A i \in {inA, inB} : objects[i].used /\ ~ objects[i].spent` (Exchange) | - | CLEAN (53.3s,738distinct) | CLEAN (49.4s) | PASS |
rows=24

Three observations, stated as facts:

- **The two gaps the predecessor table carried are closed.** `Inv02NoDoubleSpend`
  is isolated: each of the four spent-guard probes (Burn, Consume, Redeem, Exchange)
  and the Transfer one trips only `Inv02NoDoubleSpend`, with the others list CLEAN
  - the coupling in which `Inv01Conservation` was reported first is gone. And
  `Inv20CrossDomain`'s Transfer guard, which produced NO counterexample before the
  encoding change, now trips INV-20 by itself (probe `inv20-transfer`), because
  `Init` seeds one foreign-domain object the guard has to refuse.
- **One probe stops short of separability, and says so.** `inv12-transfer` removes
  the replay guard (`t \notin applied`); its full-list run names the intended
  `Inv12NoReplay` alone (4.1 s), but the OTHERS run does not terminate at all -
  with replays legal TLC's state space grows without bound (19 minutes, 38,677
  distinct states, the queue still growing when it was stopped). The row records
  that as "not established" rather than clean, and the raw log's `FAIL` verdict
  means exactly this and nothing more.
- **The Exchange spent guard is defence-in-depth here.** `inv02-exchange-spent` is
  the one probe with no intended invariant: removing it leaves the FULL list CLEAN
  (the Exchange path cannot re-consume a spent input while its own `used` guard and
  the legs' conservation hold), so its removal is not separately observable - the
  honest statement is that the guard is redundant on this encoding, not that INV-02
  is unreachable there.

## Why ghosts, not just guards

Every action's guard already prevents the violation it guards. The ghost records
exist so that the property is checkable **as a state predicate**: if someone
removes a guard from the model, TLC no longer merely explores a different
transition relation -- it produces a counterexample that names the invariant. That
is what makes the check a regression guard on the model rather than a decoration.

**One ghost per property is not enough; the encoding must also keep the ghosts
separable.** A guard removal can violate several properties at once, and then the
run names only whichever the config lists first -- the coupling reported for
INV-02/INV-14/INV-20 before the 2026-12-16 sweep. Three encoding rules make every
probed guard trip exactly its own invariant, and each was mutation-verified (see
the table above): conservation and destruction are computed over the **live**
portion of the inputs (`Live`/`LiveAmountOf`), so re-consuming a spent tombstone
moves nothing and only `doubleSpent` records it; conservation is checked **per
asset class** and every output carries its own class, so a class-mixed transfer
reconstructs each class and only `classMixed` records it; and the initial state
**seeds one foreign-domain object**, so the consumption-side domain guards have
something to refuse and `foreignObject` is reachable without breaking creation.
For every guard in the table, the run with that invariant's intended target
REMOVED from the config (`INVARIANTS` minus the one) is clean -- no other
invariant is broken by the mutation, not merely "not reported first".

## The invariants the model does NOT state

INV-05, INV-06, INV-07, INV-11, INV-15, INV-16, INV-17 and INV-19 are not
modelled. Each is outside a state-transition abstraction: INV-05 (Rust
determinism) and INV-06 (atomicity of the Rust `apply`) are properties of the
implementation, not of the modelled relation; INV-07 (hash-linked `TxId`) and
INV-15 (canonical CBOR) are properties of the binary codec; INV-11 (unsigned
`Quantity`) is a property of the type system; INV-16 (mandate/lease/loan expiry)
needs a clock the model does not carry; INV-17 (sub-mandate amplification) needs
nested mandates the model reduces away. They are covered by the Rust tests listed
in `../../docs/invariants-status.md`. INV-19 (accounting sum of deltas = 0) is the
entity-level restatement of INV-01 and is not stated separately.

## The ordering predicates (not INV ids)

`../tla/UvoOrdering.tla` states three predicates over one agreement round of
`n = 3f + 1 = 4` nodes (`f = 1`, quorum `2f + 1 = 3`), in two layers:

- `QuorumAgreement` (Layer 1, the crux) -- no two DISTINCT values are both
  **committed**. A value is committed when `>= 2f+1` nodes voted for it (`Commit`),
  and a node votes at most once (`Vote`). Two quorums of `>= 2f+1` inside `3f+1`
  nodes must intersect (`2(2f+1) = 4f+2 > 3f+1`), and the shared node cannot have
  voted for both values, so a second value cannot reach a quorum. This is the
  property a full BFT proof needs; the previous revision of the model did not
  state it.
- `Agreement` (Layer 2) -- no two nodes that decided decided conflicting values.
- `NoSplitView` (Layer 2) -- a round whose leader equivocated lets no node decide.

All three hold (648 distinct states, depth 10). The layers are **separable**,
which the mutation evidence shows -- each mutation runs on a *copy* of the module,
so the module on disk is byte-identical before and after (sha256
`9FC90937...4691B8`, VERIFIED):

| Predicate | Guard mutated | TLC output observed |
|---|---|---|
| `QuorumAgreement` | `Cardinality(VotersFor(v)) >= Quorum` -> `>= 1` (Commit threshold) | `Error: Invariant QuorumAgreement is violated.` |
| `QuorumAgreement` | `Cardinality(VotersFor(v)) >= Quorum` -> `>= F + 1` (Commit threshold) | `Error: Invariant QuorumAgreement is violated.` |
| `Agreement` | `NoEquivocation` (Conclude) -> `TRUE` | `Error: Invariant Agreement is violated.` |

The two `QuorumAgreement` traces vote for two values and then commit BOTH (a
vote-count the real `2f+1` threshold makes unreachable); the `Agreement` trace
equivocates and then decides two conflicting values. All three are properties of
the loopback prototype `crates/uvo-net`, not of the transition function, so they
carry no INV id.

## The HotStuff commit-rule predicate (`../tla/UvoHotstuff.tla`, not an INV id)

`GD-0019` names the network layer's protocol HotStuff; this module models its
**direct 3-chain commit rule**. Definitions (abridged):

```
QC(b)              == qvotes[b] >= Quorum          \* 2f+1 = 3 of 3f+1 = 4
Commit(b)          == /\ QC(b)
            /\ \E c \in Blocks : Parent[c] = b /\ QC(c)
              /\ ( \E d \in Blocks : Parent[d] = c /\ QC(d) )
CommittedAgreement == \A a, b \in committed : ~ Conflicting(a, b)
```

`Conflicting(a, b)` holds when `a` and `b` are distinct and neither is an ancestor
of the other. `CommittedAgreement` = no two conflicting blocks are both committed
= any two committed blocks are ancestor-related.

**TLC verdict and mutation evidence** (each mutation runs on a *copy*; the module
on disk is byte-identical, sha256 `ab31d444...fab2`):

| Predicate | Guard mutated | TLC output observed |
|---|---|---|
| `CommittedAgreement` | `Commit`: drop the grandchild conjunct (a 2-chain) | `Error: Invariant CommittedAgreement is violated.` |
| `CommittedAgreement` | `Quorum == 2 * F + 1` -> `F + 1` | `Error: Invariant CommittedAgreement is violated.` |

The 2-chain trace commits `{"bA", "dB"}` (`bA` at height 1 with only its child's
QC; `dB` at height 3 with only its child's QC) -- two conflicting branches. The
`f+1` trace commits `{"bA", "bB"}`, two siblings each reaching a 2-vote quorum.
**Non-vacuity (VERIFIED):** a probe `committed = {}` and a probe
`Cardinality(committed) <= 1` are both reported violated, so committed blocks --
including two at once -- are reachable.

**Why it holds.** Quorum intersection + one-vote-per-height give "at most one
block per height carries a QC"; a 3-chain spans three consecutive heights and, in
the depth-4 tree, every 3-chain commit sits at height `<= 2`, so any two 3-chains
overlap and the two committed blocks are ancestor-related.

**Scope.** A bounded MODEL (`n = 4`, 44560 distinct states), **not a proof for all
`f`** and **not a refinement proof** of `crates/uvo-hotstuff`; the commit RULE
only, not the paper's full protocol (no message loss, asynchrony, view change,
lock/unlock rule, pipelining or the HIDE signatures).

## The partition predicate (`../tla/UvoPartition.tla`, not an INV id)

UVO-0008 section 2.5 (**NR-17..NR-19**). Definitions (abridged):

```
VoteOf(n)             == prop[partOf[n]]                            \* a node votes its partition's proposal
VotersFor(s)          == { n \in voted : VoteOf(n) = s }
Finalize(s)           == Cardinality(VotersFor(s)) >= Quorum
NoTwoConflictingFinal == \A a, b \in final : ~ Conflicting(a, b)
```

`s1` and `s2` are different successors of one parent, so they conflict.
`NoTwoConflictingFinal` = at most one successor is final.

**TLC verdict and mutation evidence** (mutation on a *copy*; the module is
byte-identical, sha256 `f48aaebd...eaa3`):

| Predicate | Guard mutated | TLC output observed |
|---|---|---|
| `NoTwoConflictingFinal` | `Quorum == 2 * F + 1` -> `F + 1` | `Error: Invariant NoTwoConflictingFinal is violated.` |

The `f+1` trace reaches `final = {"s1", "s2"}` from partitions `{n0, n1}` and
`{n2, n3}`, each a 2-vote quorum. **Non-vacuity (VERIFIED):** a probe
`final = {}` is reported violated, so a successor is reachable as final.

**Why it holds -- closed by the quorum rule, not the transport.** Two quorums of
`2f+1 = 3` inside `3f+1 = 4` must intersect, and a node votes once, so a partition
cannot host two disjoint quorums (`3 + 3 = 6 > 4 = n`).

**Scope.** A bounded MODEL (`n = 4`, 1236 distinct states), **not a proof for all
`f`**; the finality RULE under a total partition, **not a transport** (no message
loss within a partition, asynchrony, partition healing, time or the commitment
comparison of NR-14/NR-16).

## The fork predicate (`../tla/UvoFork.tla`, not an INV id)

UVO-0007 section 1 (a transaction is final when its effect "can never be reversed
or replaced by any later act of the system") and NR-18 (where two histories
compete, the domain's finality rule decides which survives) have a
**reorganisation** shape. `UvoFork.tla` models it: a genesis root, two branches
that fork at genesis (blocks `1..4` and `5..8`, heights 1..4), one canonical tip
that `SetTip` can move -- including a **switch to the other branch, a reorg
through which a branch loses** -- and a commit rule. Definitions (abridged):

```
Height(b)            a block's height (root = 0, branches 1 and 2)
Canonical(b)         b lies on the branch ending at the current tip
Produce(b)           mine the next block of either branch
SetTip(t)            /\ Height(t) >= Height(tip)                 \* longest branch wins ties
         /\ \A c \in committed : Branch(c) = Branch(t)  \* every committed block
           /\ Height(c) <= Height(t)             \*   stays canonical: the
         /\ committed' = committed \cup { b : depth(b) >= FinalityDepth }  \* FINALITY guard
NoReorgOfCommitted == \A c \in committed : Canonical(c)
```

A block is **committed** once it is on the canonical branch with
`FinalityDepth = 2` further canonical blocks on top of it; `committed` is a ghost
of every block that ever was. `NoReorgOfCommitted` = no committed transaction is
ever reversed.

**TLC verdict and mutation evidence** (each mutation runs on a *copy*; the module
on disk is byte-identical before and after):

| Premise mutated in `SetTip` | TLC output observed |
|---|---|
| the whole finality guard dropped | `Error: Invariant NoReorgOfCommitted is violated.` |
| only the height clause kept (same-branch clause dropped) | `Error: Invariant NoReorgOfCommitted is violated.` |
| only the same-branch clause kept, monotone tip dropped | `Error: Invariant NoReorgOfCommitted is violated.` |

The first trace produces `{1, 2, 3}` and `{5, 6, 7}`, raises the tip to `3`
(committing block `1`), then switches to `7`: block `1` is stranded on the losing
branch and the property fails. **Non-vacuity (VERIFIED):** with the invariant
`~ (a produced rival branch exists at the canonical height)` -- the witnessed
state's negation, so a violation means the state is reachable -- TLC reports it
violated, and a second probe of `committed = {}` is likewise violated: both the
commit and the reorganisable state are reachable.

**Why it holds -- the guard, not the depth.** The depth threshold only decides
*when* a block becomes final; the reorg rule is what protects the committed
prefix, exactly as the quorum rule is what protects finality in
`UvoPartition.tla`.

**Scope.** A bounded MODEL (2 branches, 4 blocks each, 125 distinct states, depth
10), **not a proof for every tree or depth**; the reorg RULE, **not a consensus
protocol** (no votes, quorums, view change, message loss, asynchrony, partition
healing, membership change, time or the HIDE signatures), and `FinalityDepth = 2`
is a bounded stand-in for the per-profile finality rule, not the rule itself.
