# The invariants as the TLA+ model states them

This file pairs each invariant the **TLA+ model** (`../tla/UvoTransition.tla`)
checks with its INV id and with the Rust test that covers it in the real engine.

> Scope: the model checks **six** of the twenty invariants over the complete
> reachable state graph of a bounded abstraction (424 distinct states, depth 4).
> It is not a refinement proof; `../tla/README.md` states what it does not cover.
> The other fourteen invariants are covered by Rust tests only
> (`crates/uvo-execution/tests/invariants.rs`, `crates/uvo-format/tests/properties.rs`).

## The predicates

```
TypeOK ==
    /\ objects      \in [ ObjectIds -> ObjectRec ]
    /\ identities   \in [ Identities -> SUBSET Devices ]
    /\ mandates     \in SUBSET (Identities \X Identities)
    /\ applied      \in SUBSET TxIds
    /\ issued       \in [ Assets -> Nat ]
    /\ consumed     \in [ ObjectIds -> Nat ]
    /\ appliedCount \in [ TxIds -> Nat ]
    /\ issuers      \in SUBSET (Assets \X Identities)
    /\ badTrust     \in SUBSET TxIds
    /\ unauthorized \in SUBSET TxIds

Inv01Conservation  == \A a \in Assets : UnspentOf(a) = issued[a]
Inv02NoDoubleSpend == \A i \in ObjectIds : consumed[i] <= 1
Inv03Authorised    == unauthorized = {}
Inv04IssuerOnly    == \A p \in issuers : p[2] = IssuerOf[p[1]]
Inv08TrustedDevice == badTrust = {}
Inv12NoReplay      == \A t \in TxIds : appliedCount[t] <= 1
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
| `Inv12NoReplay` | INV-12 | the `State::applied` set | `inv12_replay_positive` / `_negative` |

## Why ghosts, not just guards

Every action's guard already prevents the violation it guards. The ghost records
exist so that the property is checkable **as a state predicate**: if someone
removes a guard from the model, TLC no longer merely explores a different
transition relation — it produces a counterexample that names the invariant. That
is what makes the check a regression guard on the model rather than a decoration.

## The invariants the model does NOT state

INV-05, INV-06, INV-07, INV-09, INV-10, INV-11, INV-13, INV-14, INV-15, INV-16,
INV-17, INV-18, INV-19 and INV-20 are not modelled. Four of them (INV-05,
INV-10, INV-18, INV-20) are structural in the real engine (determinism, the domain
gate, the fixed identity root, the object-domain gate), and the rest need features
the model abstracts away (locks, expiry, mandate limits, multiple signers,
asset-class mixing, encoding). They are covered by the Rust tests listed in
`../../docs/invariants-status.md`.
