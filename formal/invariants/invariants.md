# The invariants as the TLA+ models state them

This file pairs each invariant the **TLA+ models** (`../tla/`) check with its INV
id, with the Rust code that enforces it, and with the **TLC verdict and mutation
evidence** for the model.

> Scope: `../tla/UvoTransition.tla` checks **twelve** of the twenty invariants over
> the complete reachable state graph of a bounded abstraction covering **all
> sixteen instructions** (~1620 distinct states, depth 4):
> INV-01/02/03/04/08/09/10/12/13/14/18/20. It is not a refinement proof;
> `../tla/README.md` states what it does not cover. The other eight are covered by
> Rust tests only (`crates/uvo-execution/tests/invariants.rs`,
> `crates/uvo-format/tests/properties.rs`). `../tla/UvoOrdering.tla` additionally
> checks three ordering predicates -- the quorum-intersection `QuorumAgreement`,
> plus `Agreement` and `NoSplitView` (~648 states).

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

Each modelled invariant was mutation-checked: remove the single guard it mirrors
from `../tla/UvoTransition.tla`, re-run TLC, and confirm the **matching** invariant
is the one reported (VERIFIED -- every line below was observed; the harness mutates
a copy, so the module on disk is never changed). See
`docs/status/2026-12-11-uvo-final-build/formal-coverage.md` for the full log.

| Invariant | Guard removed (the action's real guard) | TLC reported |
|---|---|---|
| `Inv01Conservation` | `OutputTotalOf(c, k, outs) = InputTotalOf(c, ins)` (Transfer, per-class) | `Error: Invariant Inv01Conservation is violated.` |
| `Inv01Conservation` | `outA.amount = objects[inA].amount` (Exchange, leg A) | `Error: Invariant Inv01Conservation is violated.` |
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

Two gaps, stated as facts:

- **`Inv02NoDoubleSpend`.** Removing Transfer's `~ objects[i].spent` guard admits
  the re-consumption of a spent object, but the outputs then add unspent supply
  against no issue, so `Inv01Conservation` is the invariant TLC reports first. The
  two are coupled in this encoding; INV-02's own falsification is not isolated.
- **`Inv20CrossDomain`, the Transfer guard.** Removing Transfer's
  `objects[i].domain = MyDomain` guard alone produces **no** counterexample: no
  foreign-domain object can exist while the `Issue` guard is in place, and
  removing that guard trips INV-20 by itself. The Transfer guard is
  defence-in-depth and its removal is not separately observable.

## Why ghosts, not just guards

Every action's guard already prevents the violation it guards. The ghost records
exist so that the property is checkable **as a state predicate**: if someone
removes a guard from the model, TLC no longer merely explores a different
transition relation -- it produces a counterexample that names the invariant. That
is what makes the check a regression guard on the model rather than a decoration.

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
