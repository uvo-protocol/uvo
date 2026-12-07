--------------------------------- MODULE UvoTransition ---------------------------------
(***************************************************************************************)
(* UVO - a bounded TLA+ MODEL of the economic transition function F(S, T) = S'.        *)
(*                                                                                     *)
(* This module models the *economic* part of the UVO engine (crates/uvo-execution)     *)
(* for four operations: Issue, Transfer, Delegate and BindIdentity. Its purpose is to  *)
(* state, as machine-checkable safety predicates, five of the twenty invariants:       *)
(*                                                                                     *)
(*   INV-01  quantity conservation per asset class                                     *)
(*   INV-02  no double-spend of a finalized object                                     *)
(*   INV-04  no issuance except by the asset's issuer                                  *)
(*   INV-08  every signer device is trusted by its identity (BindIdentity exempt)      *)
(*   INV-12  no replay of a finalized transaction                                      *)
(*                                                                                     *)
(* HONESTY: this is a MODEL. Running TLC (see UvoTransition.cfg) checks these          *)
(* predicates over every reachable state of THIS bounded abstraction. It is NOT a      *)
(* refinement proof that the Rust implements this module, and it does NOT model        *)
(* cryptography, monetary precision, the HIDE identity log, locks, expiry, mandate      *)
(* limits, multiple signers or multi-owner transfers. See README.md and               *)
(* ../invariants/invariants.md for the precise scope.                                  *)
(*                                                                                     *)
(* The state mirrors uvo-state::State (crates/uvo-state/src/lib.rs):                   *)
(*   objects     ~ objects      (ValueObject: asset, amount, owner, spent; + `used`)   *)
(*   identities  ~ identities   (IdentitySnapshot.devices)                             *)
(*   mandates    ~ mandates     (reduced to (principal, delegate) transfer grants)     *)
(*   applied     ~ applied      (the set of finalized transaction ids)                 *)
(*   history     is a GHOST log (see below) not present in State                       *)
(***************************************************************************************)

EXTENDS Naturals, FiniteSets, Sequences, TLC

(***************************************************************************************)
(* Constants. The config file supplies deliberately tiny values (a finite model).      *)
(***************************************************************************************)

CONSTANTS
    Assets,         \* the asset classes                e.g. {"a1","a2"}
    Identities,     \* the identities                   e.g. {"id1","id2","id3"}
    Devices,        \* the signing devices              e.g. {"dev1","dev2"}
    Amounts,        \* the quantities                   e.g. {0,1,2,4}
    ObjectIds,      \* the finite pool of object slots  e.g. {1,2,3}
    TxIds,          \* the finite pool of tx ids        e.g. {1,2,3,4}
    MaxOut,         \* outputs per transfer (bound)     e.g. 2
    IssuerPairs,    \* {<<asset, issuer>>}   - governance, mirrors AssetClass.issuer
    InitTrustPairs  \* {<<identity, device>>} - the genesis trusted-device sets

ASSUME Amounts \subseteq Nat
ASSUME MaxOut \in Nat /\ MaxOut > 0
ASSUME \A a \in Assets : \E e \in Identities : <<a, e>> \in IssuerPairs
ASSUME \A p \in InitTrustPairs : p[1] \in Identities /\ p[2] \in Devices

(***************************************************************************************)
(* Derived governance facts.                                                           *)
(***************************************************************************************)

\* The issuer of an asset class (INV-04). Mirrors AssetClass.issuer.
Issuer(a) == CHOOSE e \in Identities : <<a, e>> \in IssuerPairs

\* The device set of an identity at genesis. An identity with {} is "unknown":
\* mirrors State.identities not containing the key.
InitialTrust(e) == { d \in Devices : <<e, d>> \in InitTrustPairs }

(***************************************************************************************)
(* Types.                                                                              *)
(***************************************************************************************)

\* One value object. `used` distinguishes an allocated slot from a free one;
\* a spent object stays in its slot (the double-spend tombstone, as in Rust).
ObjectRec ==
    [ used   : BOOLEAN,
      asset  : Assets,
      amount : Amounts,
      owner  : Identities,
      spent  : BOOLEAN ]

\* One transfer output (asset is inherited from the inputs).
OutputRec == [ amount : Amounts, owner : Identities ]

HistoryKind == {"issue", "transfer", "delegate", "bind"}

\* A ghost log entry. The log is what makes the transition-type invariants
\* (INV-02, INV-04, INV-08, INV-12) checkable as *state* predicates: it records,
\* for every accepted step, who signed it, whether that device was trusted, the
\* asset and amount (for Issue) and the set of input slots (for Transfer).
HistoryRec ==
    [ tx      : TxIds,
      kind    : HistoryKind,
      sid     : Identities,
      sdev    : Devices,
      trusted : BOOLEAN,
      inSet   : SUBSET ObjectIds,
      asset   : Assets,
      amount  : Amounts ]

(***************************************************************************************)
(* Variables.                                                                          *)
(***************************************************************************************)

VARIABLES
    objects,      \* [ObjectIds -> ObjectRec]
    identities,   \* [Identities -> SUBSET Devices]  ({} = unknown identity)
    mandates,     \* SUBSET (Identities \X Identities)  (principal, delegate)
    applied,      \* SUBSET TxIds
    history       \* Seq(HistoryRec)  - the ghost log

vars == << objects, identities, mandates, applied, history >>

(***************************************************************************************)
(* Helpers.                                                                            *)
(***************************************************************************************)

DefaultObject ==
    [ used   |-> FALSE,
      asset  |-> CHOOSE a \in Assets : TRUE,
      amount |-> 0,
      owner  |-> CHOOSE e \in Identities : TRUE,
      spent  |-> FALSE ]

IsKnown(e) == identities[e] # {}

Trusted(e, d) == d \in identities[e]

FreeSlots      == { i \in ObjectIds : ~ objects[i].used }
SpendableSlots == { i \in ObjectIds : objects[i].used /\ ~ objects[i].spent }

\* Sum a quantity over a SET of slot ids, preserving multiplicity by pairing each
\* id with its value (a bare set of values would collapse equal amounts).
InputTotal(s) ==
    FoldSet( LAMBDA p, acc : p[2] + acc, 0,
             { << i, objects[i].amount >> : i \in s } )

\* Sum a quantity over a SEQUENCE of outputs.
OutputTotal(outs) ==
    FoldSet( LAMBDA p, acc : p[2] + acc, 0,
             { << j, outs[j].amount >> : j \in DOMAIN outs } )

\* The total unspent supply of one asset class (mirrors State.total_supply).
TotalUnspent(a) ==
    FoldSet( LAMBDA p, acc : p[2] + acc, 0,
             { << i, objects[i].amount >> :
                 i \in { j \in ObjectIds :
                           objects[j].used /\ ~ objects[j].spent
                           /\ objects[j].asset = a } } )

\* The total authorised issuance of one asset class, read off the ghost log.
IssuedFromHistory(a) ==
    FoldSet( LAMBDA p, acc : p[2] + acc, 0,
             { << k, history[k].amount >> :
                 k \in { j \in DOMAIN history :
                           history[j].kind = "issue"
                           /\ history[j].asset = a } } )

(***************************************************************************************)
(* Init.                                                                               *)
(***************************************************************************************)

Init ==
    /\ objects    = [ i \in ObjectIds |-> DefaultObject ]
    /\ identities = [ e \in Identities |-> InitialTrust(e) ]
    /\ mandates   = {}
    /\ applied    = {}
    /\ history    = << >>

(***************************************************************************************)
(* Issue - mint `amt` of asset `a` to `to`. Mirrors apply_issue.                       *)
(* Guards: only the issuer may issue (INV-04), the recipient must exist, the amount    *)
(* is positive, the signer device is trusted (INV-08), the tx id is fresh (INV-12).    *)
(***************************************************************************************)

Issue(a, to, amt, t, sid, sdev, slot) ==
    /\ a \in Assets
    /\ to \in Identities
    /\ amt \in Amounts
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ slot \in ObjectIds
    /\ t \notin applied                       \* INV-12: no replay
    /\ IsKnown(to)                            \* recipient must be registered
    /\ amt > 0                                \* no zero-amount issue
    /\ IsKnown(sid)
    /\ Trusted(sid, sdev)                     \* INV-08: trusted device
    /\ sid = Issuer(a)                        \* INV-04: issuer-only
    /\ slot \in FreeSlots
        /\ objects' = [ objects EXCEPT ![slot] =
           [ used |-> TRUE, asset |-> a, amount |-> amt,
             owner |-> to, spent |-> FALSE ] ]
    /\ identities' = identities
    /\ mandates'   = mandates
    /\ applied'    = applied \cup {t}
    /\ history'    = Append(history,
           [ tx |-> t, kind |-> "issue", sid |-> sid, sdev |-> sdev,
             trusted |-> (sdev \in identities[sid]),
             inSet |-> {}, asset |-> a, amount |-> amt ])

(***************************************************************************************)
(* Transfer - consume `ins` and produce `outs`. Mirrors apply_transfer.                *)
(* Guards: inputs exist and are unspent (INV-02), single asset class, outputs sum       *)
(* exactly to inputs (INV-01), the signer is the owner or an authorised delegate with  *)
(* a trusted device (INV-08), the tx id is fresh (INV-12).                             *)
(***************************************************************************************)

Transfer(a, owner, ins, outs, outSlots, t, sid, sdev) ==
    /\ a \in Assets
    /\ owner \in Identities
    /\ ins \subseteq ObjectIds
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ t \notin applied                                    \* INV-12: no replay
    /\ ins # {}                                            \* a transfer consumes something
    /\ ins \subseteq SpendableSlots                        \* INV-02: only unspent inputs
    /\ ( \A i \in ins : objects[i].asset = a /\ objects[i].owner = owner )
    /\ IsKnown(owner)
    /\ ( \A j \in DOMAIN outs : outs[j].amount > 0 /\ IsKnown(outs[j].owner) )
    /\ InputTotal(ins) = OutputTotal(outs)                 \* INV-01: conservation
    /\ ( \A j \in DOMAIN outs : outSlots[j] \in FreeSlots )
    /\ ( \A j1, j2 \in DOMAIN outs : outSlots[j1] = outSlots[j2] => j1 = j2 )
    /\ ( \/ ( sid = owner /\ Trusted(sid, sdev) )
         \/ ( \E d \in Identities :
                 << owner, d >> \in mandates /\ sid = d /\ Trusted(sid, sdev) ) )
    /\ objects' = [ i \in ObjectIds |->
           IF i \in ins
           THEN [ objects[i] EXCEPT !.spent = TRUE ]
           ELSE IF i \in Range(outSlots)
                THEN [ used |-> TRUE, asset |-> a,
                       amount |-> outs[ CHOOSE j \in DOMAIN outs : outSlots[j] = i ].amount,
                       owner  |-> outs[ CHOOSE j \in DOMAIN outs : outSlots[j] = i ].owner,
                       spent  |-> FALSE ]
                ELSE objects[i] ]
    /\ identities' = identities
    /\ mandates'   = mandates
    /\ applied'    = applied \cup {t}
    /\ history'    = Append(history,
           [ tx |-> t, kind |-> "transfer", sid |-> sid, sdev |-> sdev,
             trusted |-> (sdev \in identities[sid]),
             inSet |-> ins, asset |-> a, amount |-> 0 ])

(***************************************************************************************)
(* Delegate - the principal grants the delegate a transfer mandate. Mirrors             *)
(* apply_delegate for the base case (no parent): only the principal may grant it.       *)
(***************************************************************************************)

Delegate(principal, delegate, t, sid, sdev) ==
    /\ principal \in Identities
    /\ delegate \in Identities
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ t \notin applied                                    \* INV-12: no replay
    /\ principal # delegate
    /\ IsKnown(principal)
    /\ IsKnown(delegate)
    /\ sid = principal /\ Trusted(sid, sdev)               \* only the principal (INV-08)
    /\ << principal, delegate >> \notin mandates
    /\ objects'    = objects
    /\ identities' = identities
    /\ mandates'   = mandates \cup { << principal, delegate >> }
    /\ applied'    = applied \cup {t}
    /\ history'    = Append(history,
           [ tx |-> t, kind |-> "delegate", sid |-> sid, sdev |-> sdev,
             trusted |-> (sdev \in identities[sid]),
             inSet |-> {}, asset |-> CHOOSE a \in Assets : TRUE, amount |-> 0 ])

(***************************************************************************************)
(* BindIdentity - register or update an identity's trusted device set. Mirrors           *)
(* apply_bind_identity. A founding bind (unknown identity) and a recovery bind are       *)
(* self-authorised by a declared device; an ordinary update needs a currently-trusted    *)
(* device. INV-08 is deliberately exempt for this operation (it is the operation that    *)
(* changes the device set).                                                              *)
(***************************************************************************************)

BindIdentity(identity, newDevices, t, sid, sdev, viaRecovery) ==
    /\ identity \in Identities
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ viaRecovery \in BOOLEAN
    /\ t \notin applied                                    \* INV-12: no replay
    /\ newDevices \subseteq Devices /\ newDevices # {}     \* at least one device remains
    /\ sid = identity                                      \* a signer rebinds only itself
    /\ ( \/ ( ~ IsKnown(identity) /\ sdev \in newDevices )          \* founding
         \/ ( IsKnown(identity) /\
              ( \/ ( ~ viaRecovery /\ Trusted(identity, sdev) )     \* ordinary update
                \/ ( viaRecovery  /\ sdev \in newDevices ) ) ) )    \* recovery
    /\ objects'    = objects
    /\ identities' = [ identities EXCEPT ![identity] = newDevices ]
    /\ mandates'   = mandates
    /\ applied'    = applied \cup {t}
    /\ history'    = Append(history,
           [ tx |-> t, kind |-> "bind", sid |-> sid, sdev |-> sdev,
             trusted |-> (sdev \in identities[sid]),
             inSet |-> {}, asset |-> CHOOSE a \in Assets : TRUE, amount |-> 0 ])

(***************************************************************************************)
(* The transition relation and the specification.                                      *)
(***************************************************************************************)

Next ==
    \/ \E a \in Assets, to \in Identities, amt \in Amounts,
          t \in TxIds, sid \in Identities, sdev \in Devices, slot \in ObjectIds :
         Issue(a, to, amt, t, sid, sdev, slot)
    \/ \E a \in Assets, owner \in Identities, ins \in SUBSET ObjectIds,
          outs \in UNION { [ 1 .. k -> OutputRec ] : k \in 1 .. MaxOut },
          outSlots \in [ DOMAIN outs -> ObjectIds ],
          t \in TxIds, sid \in Identities, sdev \in Devices :
         Transfer(a, owner, ins, outs, outSlots, t, sid, sdev)
    \/ \E principal \in Identities, delegate \in Identities,
          t \in TxIds, sid \in Identities, sdev \in Devices :
         Delegate(principal, delegate, t, sid, sdev)
    \/ \E identity \in Identities, newDevices \in SUBSET Devices,
          t \in TxIds, sid \in Identities, sdev \in Devices, viaRecovery \in BOOLEAN :
         BindIdentity(identity, newDevices, t, sid, sdev, viaRecovery)

Spec == Init /\ [][Next]_vars

(***************************************************************************************)
(* Invariants.                                                                         *)
(***************************************************************************************)

TypeOK ==
    /\ objects    \in [ ObjectIds -> ObjectRec ]
    /\ identities \in [ Identities -> SUBSET Devices ]
    /\ mandates   \in SUBSET (Identities \X Identities)
    /\ applied    \in SUBSET TxIds
    /\ history    \in Seq(HistoryRec)

\* INV-01: total unspent supply per asset equals the total authorised issuance.
\* Holds because Transfer spends a sum S and creates outputs summing to the same S
\* (unchanged), while Issue raises both sides by the same amount.
Inv01Conservation ==
    \A a \in Assets : TotalUnspent(a) = IssuedFromHistory(a)

\* INV-02: no object slot is ever consumed by two accepted steps.
Inv02NoDoubleSpend ==
    \A i, j \in DOMAIN history :
        i < j => history[i].inSet \cap history[j].inSet = {}

\* INV-04: every Issue was authorised by the issuer of its asset class.
Inv04IssuerOnly ==
    \A k \in DOMAIN history :
        history[k].kind = "issue" => history[k].sid = Issuer(history[k].asset)

\* INV-08: every accepted step except BindIdentity was signed by a device that
\* was trusted at the time (the log stores the verdict computed from the pre-state).
Inv08TrustedDevice ==
    \A k \in DOMAIN history :
        history[k].kind # "bind" => history[k].trusted

\* INV-12: no transaction id appears twice in the log.
Inv12NoReplay ==
    \A i, j \in DOMAIN history : i < j => history[i].tx # history[j].tx

\* The `applied` set and the log agree on exactly which transactions are finalized.
AppliedConsistent ==
    \A t \in TxIds :
        (t \in applied) <=> (\E k \in DOMAIN history : history[k].tx = t)

=======================================================================================
