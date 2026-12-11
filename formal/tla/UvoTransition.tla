--------------------------------- MODULE UvoTransition ---------------------------------
(***************************************************************************************)
(* UVO - a bounded TLA+ MODEL of the economic transition function F(S, T) = S'.        *)
(*                                                                                     *)
(* This module models the *economic* part of the UVO engine (crates/uvo-execution) for *)
(* four operations: Issue, Transfer, Delegate and BindIdentity, and states six of the  *)
(* twenty invariants as machine-checkable predicates:                                  *)
(*                                                                                     *)
(*   INV-01  quantity conservation per asset class                                     *)
(*   INV-02  no double-spend of a finalized object                                     *)
(*   INV-03  every operation is executed by an authorised signer                       *)
(*   INV-04  issuance only by the asset's issuer                                       *)
(*   INV-08  every signer device is trusted by its identity (BindIdentity exempt)      *)
(*   INV-12  no replay of a finalized transaction                                      *)
(*                                                                                     *)
(* HONESTY. Running TLC (see UvoTransition.cfg) checks these predicates over every      *)
(* reachable state of THIS bounded abstraction. It is NOT a refinement proof that the   *)
(* Rust implements this module, and it does NOT model cryptography, monetary           *)
(* precision, the HIDE identity log, locks, expiry, mandate limits, multiple signers    *)
(* or multi-owner transfers. See README.md and ../invariants/invariants.md for scope.   *)
(*                                                                                     *)
(* The constants are DEFINITIONS, not CONSTANTS, so the config file needs no value TLC  *)
(* cannot parse (tuples/functions). The config carries only SPECIFICATION + INVARIANTS. *)
(***************************************************************************************)

EXTENDS Naturals, FiniteSets, Sequences, TLC

(***************************************************************************************)
(* The bounded model's constants. Deliberately tiny so TLC finishes.                    *)
(***************************************************************************************)

Assets       == {"a1"}
Identities   == {"id1", "id2"}
Devices      == {"dev1"}
Amounts      == {1, 2}
ObjectIds    == {1, 2}
TxIds        == {1, 2, 3}
MaxOut       == 2

\* The issuer of each asset class; mirrors AssetClass.issuer (INV-04).
IssuerOf     == [a1 |-> "id1"]

\* The genesis trusted-device sets; mirrors State.identities at genesis (INV-08).
InitialTrust == [id1 |-> {"dev1"}, id2 |-> {"dev1"}]

IsIssuer(a, e) == IssuerOf[a] = e

(***************************************************************************************)
(* Types.                                                                               *)
(***************************************************************************************)

\* One value object. `used` distinguishes an allocated slot from a free one; a spent
\* object stays in its slot (the double-spend tombstone, as in Rust).
ObjectRec ==
    [ used   : BOOLEAN,
      asset  : Assets,
      amount : Amounts,
      owner  : Identities,
      spent  : BOOLEAN ]

OutputRec == [ amount : Amounts, owner : Identities ]

(***************************************************************************************)
(* State: the real fields plus GHOST records that make the transitional rules            *)
(* (conservation, double-spend, replay) checkable as state invariants.                   *)
(***************************************************************************************)

VARIABLES
    objects,       \* [ObjectIds -> ObjectRec]            (State.objects)
    identities,    \* [Identities -> SUBSET Devices]      (State.identities)
    mandates,      \* SUBSET (Identities \X Identities)   (State.mandates, principal->delegate)
    applied,       \* SUBSET TxIds                        (State.applied)
    issued,        \* [Assets -> Nat]     GHOST: total issued per asset
    consumed,      \* [ObjectIds -> Nat]  GHOST: how often each slot was consumed
    appliedCount,  \* [TxIds -> Nat]      GHOST: how often each tx id was applied
    issuers,       \* SUBSET (Assets \X Identities)  GHOST: who issued what
    badTrust,      \* SUBSET TxIds        GHOST: actions whose signer was NOT trusted
    unauthorized   \* SUBSET TxIds        GHOST: actions whose signer was NOT authorised (INV-03)

vars == << objects, identities, mandates, applied,
           issued, consumed, appliedCount, issuers, badTrust, unauthorized >>

\* Whether device `d` of identity `e` is trusted in the current state (INV-08).
Trusted(e, d) == d \in identities[e]

\* Authorisation (INV-03): the owner signs with a trusted device, or a mandate holder
\* of the owner signs. Mirrors identity_authorised for apply_transfer.
Authorised(owner, sid, sdev) ==
    \/ ( sid = owner /\ Trusted(sid, sdev) )
    \/ ( \E d \in Identities :
            <<owner, d>> \in mandates /\ sid = d /\ Trusted(sid, sdev) )

(***************************************************************************************)
(* Helpers.                                                                             *)
(***************************************************************************************)

\* Sum a function `f` over a finite set `S`. Summing over the INDEX set (and not
\* over the set of values) matters: `{ objects[i].amount : i \in S }` is a SET,
\* so two objects of equal amount would collapse into one and conservation would
\* be checked against the wrong total.
RECURSIVE SumOver(_, _)
SumOver(S, f) ==
    IF S = {} THEN 0 ELSE LET x == CHOOSE y \in S : TRUE IN f[x] + SumOver(S \ {x}, f)

AmountOf(i) == objects[i].amount

\* The indices of the unspent objects of one asset class.
UnspentIndices(a) == { j \in ObjectIds :
                         objects[j].used /\ ~ objects[j].spent /\ objects[j].asset = a }

\* Total unspent supply of one asset class (mirrors State.total_supply).
UnspentOf(a) ==
    SumOver(UnspentIndices(a), [ i \in ObjectIds |-> AmountOf(i) ])

InputTotal(ins)   == SumOver(ins, [ i \in ObjectIds |-> AmountOf(i) ])
OutputTotal(outs) == SumOver(DOMAIN outs, [ j \in DOMAIN outs |-> outs[j].amount ])

(***************************************************************************************)
(* Init.                                                                                *)
(***************************************************************************************)

DefaultObject == [ used |-> FALSE, asset |-> "a1", amount |-> 1, owner |-> "id1", spent |-> FALSE ]

Init ==
    /\ objects      = [ i \in ObjectIds |-> DefaultObject ]
    /\ identities   = InitialTrust
    /\ mandates     = {}
    /\ applied      = {}
    /\ issued       = [ a \in Assets |-> 0 ]
    /\ consumed     = [ i \in ObjectIds |-> 0 ]
    /\ appliedCount = [ t \in TxIds |-> 0 ]
    /\ issuers      = {}
    /\ badTrust     = {}
    /\ unauthorized = {}

(***************************************************************************************)
(* Issue - mint `amt` of asset `a` to `to`. Mirrors apply_issue.                        *)
(***************************************************************************************)

Issue(a, to, amt, t, sid, sdev, slot) ==
    /\ a \in Assets
    /\ to \in Identities
    /\ amt \in Amounts
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ slot \in ObjectIds
    /\ ~ objects[slot].used                   \* the slot is free
    /\ t \notin applied                       \* INV-12 guard: no replay
    /\ amt > 0                                \* no zero-amount issue
    /\ IsIssuer(a, sid)                       \* INV-04 guard: issuer only
    /\ Trusted(sid, sdev)                     \* INV-08 guard: trusted device
    /\ objects' = [ objects EXCEPT ![slot] =
           [ used |-> TRUE, asset |-> a, amount |-> amt, owner |-> to, spent |-> FALSE ] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ issued'       = [ issued EXCEPT ![a] = @ + amt ]
    /\ consumed'     = consumed
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuers'      = issuers \cup { <<a, sid>> }
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF IsIssuer(a, sid) THEN unauthorized ELSE unauthorized \cup {t}

(***************************************************************************************)
(* Transfer - consume `ins`, produce `outs`. Mirrors apply_transfer.                    *)
(***************************************************************************************)

Transfer(a, owner, ins, outs, outSlots, t, sid, sdev) ==
    /\ a \in Assets
    /\ owner \in Identities
    /\ ins \subseteq ObjectIds
    /\ ins # {}
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ DOMAIN outSlots = DOMAIN outs
    /\ t \notin applied                                        \* INV-12 guard: no replay
    /\ \A i \in ins : objects[i].used /\ ~ objects[i].spent    \* INV-02 guard: unspent
        /\ objects[i].asset = a /\ objects[i].owner = owner
    /\ \A j \in DOMAIN outs : outs[j].amount > 0
    /\ \A j \in DOMAIN outs : ~ objects[outSlots[j]].used       \* output slots are free
    /\ \A j1, j2 \in DOMAIN outs : outSlots[j1] = outSlots[j2] => j1 = j2
    /\ OutputTotal(outs) = InputTotal(ins)                     \* INV-01 guard: conservation
    /\ Authorised(owner, sid, sdev)                           \* INV-03 guard: authorised signer
    /\ objects' =
         [ i \in ObjectIds |->
             IF i \in ins
             THEN [ objects[i] EXCEPT !.spent = TRUE ]
             ELSE IF i \in { outSlots[j] : j \in DOMAIN outs }
                  THEN [ used |-> TRUE, asset |-> a,
                         amount |-> outs[ CHOOSE j \in DOMAIN outs : outSlots[j] = i ].amount,
                         owner  |-> outs[ CHOOSE j \in DOMAIN outs : outSlots[j] = i ].owner,
                         spent  |-> FALSE ]
                  ELSE objects[i] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ issued'       = issued
    /\ consumed'     = [ i \in ObjectIds |-> IF i \in ins THEN consumed[i] + 1 ELSE consumed[i] ]
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuers'      = issuers
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF Authorised(owner, sid, sdev) THEN unauthorized ELSE unauthorized \cup {t}

(***************************************************************************************)
(* Delegate - grant a transfer authority. Mirrors apply_delegate.                       *)
(***************************************************************************************)

Delegate(principal, delegate, t, sid, sdev) ==
    /\ principal \in Identities
    /\ delegate \in Identities
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ t \notin applied
    /\ sid = principal                        \* only the principal may grant
    /\ Trusted(sid, sdev)
    /\ objects'      = objects
    /\ identities'   = identities
    /\ mandates'     = mandates \cup { <<principal, delegate>> }
    /\ applied'      = applied \cup {t}
    /\ issued'       = issued
    /\ consumed'     = consumed
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuers'      = issuers
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF sid = principal THEN unauthorized ELSE unauthorized \cup {t}

(***************************************************************************************)
(* BindIdentity - register or update a device set. Mirrors apply_bind_identity.         *)
(***************************************************************************************)

BindIdentity(identity, newDevices, t, sid, sdev, viaRecovery) ==
    /\ identity \in Identities
    /\ newDevices \subseteq Devices
    /\ newDevices # {}
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ t \notin applied
    /\ ( viaRecovery  => (sid = identity /\ sdev \in newDevices) )
    /\ ( ~ viaRecovery => (sid = identity /\ sdev \in identities[sid]) )
    /\ objects'      = objects
    /\ identities'   = [ identities EXCEPT ![identity] = newDevices ]
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ issued'       = issued
    /\ consumed'     = consumed
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuers'      = issuers
    /\ badTrust'     = badTrust
        /\ unauthorized' = IF ( ( viaRecovery  => (sid = identity /\ sdev \in newDevices) )
                                                 /\ ( ~ viaRecovery => (sid = identity /\ sdev \in identities[sid]) ) )
                                             THEN unauthorized ELSE unauthorized \cup {t}

(***************************************************************************************)
(* The transition relation and the specification.                                       *)
(***************************************************************************************)

Next ==
    \/ ( \E a \in Assets, to \in Identities, amt \in Amounts, t \in TxIds,
          sid \in Identities, sdev \in Devices, slot \in ObjectIds :
         Issue(a, to, amt, t, sid, sdev, slot) )
    \/ ( \E a \in Assets, owner \in Identities, ins \in SUBSET ObjectIds,
              outs \in UNION { [ 1 .. j -> OutputRec ] : j \in 1 .. MaxOut },
              outSlots \in [ 1 .. MaxOut -> ObjectIds ], t \in TxIds,
          sid \in Identities, sdev \in Devices :
         Transfer(a, owner, ins, outs, outSlots, t, sid, sdev) )
    \/ ( \E principal \in Identities, delegate \in Identities, t \in TxIds,
          sid \in Identities, sdev \in Devices :
         Delegate(principal, delegate, t, sid, sdev) )
    \/ ( \E identity \in Identities, newDevices \in SUBSET Devices, t \in TxIds,
          sid \in Identities, sdev \in Devices, viaRecovery \in BOOLEAN :
         BindIdentity(identity, newDevices, t, sid, sdev, viaRecovery) )

Spec == Init /\ [][Next]_vars

(***************************************************************************************)
(* Invariants.                                                                          *)
(***************************************************************************************)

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

\* INV-01: the unspent supply of every asset class equals what was issued of it.
Inv01Conservation == \A a \in Assets : UnspentOf(a) = issued[a]

\* INV-02: no object is ever consumed twice.
Inv02NoDoubleSpend == \A i \in ObjectIds : consumed[i] <= 1

\* INV-03: no operation was ever executed by an unauthorised signer.
Inv03Authorised == unauthorized = {}

\* INV-04: only the declared issuer of an asset class ever issues it.
Inv04IssuerOnly == \A p \in issuers : p[2] = IssuerOf[p[1]]

\* INV-08: no action was ever signed by an untrusted device.
Inv08TrustedDevice == badTrust = {}

\* INV-12: no transaction id is ever applied twice.
Inv12NoReplay == \A t \in TxIds : appliedCount[t] <= 1

=======================================================================================
