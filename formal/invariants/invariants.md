# The invariants as the TLA+ model states them

This file pairs each invariant the **TLA+ model** (`../tla/UvoTransition.tla`)
checks with its INV id and with the Rust test that covers it in the real engine.

> Scope: the model checks **twelve** of the twenty invariants over the complete
> reachable state graph of a bounded abstraction (~1592 distinct states, depth 4):
> INV-01/02/03/04/08/09/10/12/13/14/18/20. It is not a refinement proof;
> `../tla/README.md` states what it does not cover. The other eight are covered by
> Rust tests only (`crates/uvo-execution/tests/invariants.rs`,
> `crates/uvo-format/tests/properties.rs`).

## The predicates

```
TypeOK ==
    /\ objects      \in [ ObjectIds -> ObjectRec ]
    /\ identities   \in [ Identities -> IdentityRec ]
    /\ mandates     \in SUBSET (Identities \X Identities)
    /\ applied      \in SUBSET TxIds
    /\ issued       \in [ Assets -> Nat ]
    /\ consumed     \in [ ObjectIds -> Nat ]
    /\ appliedCount \in [ TxIds -> Nat ]
    /\ issuers      \in SUBSET (Assets \X Identities)
    /\ badTrust     \in SUBSET TxIds
    /\ unauthorized \in SUBSET TxIds
    /\ mandateSpent \in [ (Identities \X Identities) -> Nat ]
    /\ overLimit    \in SUBSET TxIds
    /\ foreignTx    \in SUBSET TxIds
    /\ foreignObjectSpent \in SUBSET TxIds
    /\ lockedSpent  \in SUBSET TxIds
    /\ classMixed   \in SUBSET TxIds
    /\ rootChanged  \in SUBSET TxIds

Inv01Conservation  == \A a \in Assets : UnspentOf(a) = issued[a]
Inv02NoDoubleSpend == \A i \in ObjectIds : consumed[i] <= 1
Inv03Authorised    == unauthorized = {}
Inv04IssuerOnly    == \A p \in issuers : p[2] = IssuerOf[p[1]]
Inv08TrustedDevice == badTrust = {}
Inv09Delegation    == ( \A k \in (Identities \X Identities) : mandateSpent[k] <= MandateLimit ) /\ overLimit = {}
Inv10DomainSeparation == foreignTx = {}
Inv12NoReplay      == \A t \in TxIds : appliedCount[t] <= 1
Inv13Locks         == lockedSpent = {}
Inv14AssetDistinct == classMixed = {}
Inv18IdentityContinuity == rootChanged = {} /\ ( \A e \in Identities : identities[e].root = GenesisRoot[e] )
Inv20CrossDomain   == foreignObjectSpent = {}
```

`UnspentOf(a)` sums the amounts of the unspent objects of asset `a`; `issued[a]`
is a ghost counter increased by every `Issue`. The sum is taken over the **index
set** with a function, not over the set of values — see the lesson at the end of
`../tla/README.md`.

## The correspondence

| Predicate | INV | Enforced in Rust by | Rust test |
|---|---|---|---|
| `TypeOK` | — | the Rust types themselves | (compile time) |
| `Inv01Conservation` | INV-01 | `uvo-execution::apply_transfer` (outputs must equal inputs) | `inv01_conservation_positive` / `_negative` |
| `Inv02NoDoubleSpend` | INV-02 | the `ObjectState::Spent` tombstone in `apply_transfer` | `inv02_double_spend_positive` / `_negative` |
| `Inv03Authorised` | INV-03 | `uvo-execution::apply` + `identity_authorised` (every operation's signer must hold the required authority) | `inv03_authorization_positive` / `_negative` |
| `Inv04IssuerOnly` | INV-04 | the issuer check in `apply_issue` | `inv04_issuance_positive` / `_negative` |
| `Inv08TrustedDevice` | INV-08 | the untrusted-device gate in `uvo-execution::apply` | `inv08_revocation_positive` / `_negative` |
| `Inv09Delegation` | INV-09 | `uvo-authority::evaluate` + the mandate spend counter in `apply_transfer` | `inv09_delegation_positive` / `_negative` |
| `Inv10DomainSeparation` | INV-10 | the `domain` gate in `apply` | `inv10_domain_positive` / `_negative` |
| `Inv12NoReplay` | INV-12 | the `State::applied` set | `inv12_replay_positive` / `_negative` |
| `Inv13Locks` | INV-13 | the lock gate in `apply_transfer` | `inv13_locks_positive` / `_negative` |
| `Inv14AssetDistinct` | INV-14 | the asset-class equality check in `apply_transfer` | `inv14_asset_distinct_positive` / `_negative` |
| `Inv18IdentityContinuity` | INV-18 | `apply_bind_identity` (root fixed, only devices/epoch change) | `inv18_recovery_positive` / `_negative` |
| `Inv20CrossDomain` | INV-20 | the object-domain gate in `apply_transfer` | `inv20_cross_domain_positive` / `_negative` |

## Why ghosts, not just guards

Every action's guard already prevents the violation it guards. The ghost records
exist so that the property is checkable **as a state predicate**: if someone
removes a guard from the model, TLC no longer merely explores a different
transition relation — it produces a counterexample that names the invariant. That
is what makes the check a regression guard on the model rather than a decoration.

## The invariants the model does NOT state

INV-05, INV-06, INV-07, INV-11, INV-15, INV-16, INV-17 and INV-19 are not
modelled. Each is outside a state-transition abstraction: INV-05 (Rust
determinism) and INV-06 (atomicity of the Rust `apply`) are properties of the
implementation, not of the modelled relation; INV-07 (hash-linked `TxId`) and
INV-15 (canonical CBOR) are properties of the binary codec; INV-11 (unsigned
`Quantity`) is a property of the type system; INV-16 (mandate expiry) needs a
clock the model does not carry (a lock here is active or absent, a mandate has a
limit but no validity window); INV-17 (sub-mandate amplification) needs nested
mandates the model reduces away. They are covered by the Rust tests listed in
`../../docs/invariants-status.md`. INV-19 (accounting Σ deltas = 0) is the
entity-level restatement of INV-01 and is not stated separately.

Every modelled invariant was mutation-checked for liveness — removing the guard
it mirrors makes TLC report `InvNN… is violated`:
`docs/status/2026-12-11-uvo-final-build/formal-coverage.md` records each run.
