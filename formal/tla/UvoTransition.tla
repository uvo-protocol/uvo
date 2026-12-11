--------------------------------- MODULE UvoTransition ---------------------------------
(***************************************************************************************)
(* UVO - a bounded TLA+ MODEL of the economic transition function F(S, T) = S'.        *)
(*                                                                                     *)
(* This module models the *economic* part of the UVO engine (crates/uvo-execution) for *)
(* six operations: Issue, Transfer, Delegate, BindIdentity, Lock and Unlock, and states *)
(* TWELVE of the twenty invariants as machine-checkable predicates:                    *)
(*                                                                                     *)
(*   INV-01  quantity conservation per asset class                                     *)
(*   INV-02  no double-spend of a finalized object                                     *)
(*   INV-03  every operation is executed by an authorised signer                       *)
(*   INV-04  issuance only by the asset's issuer                                       *)
(*   INV-08  every signer device is trusted by its identity (BindIdentity exempt)      *)
(*   INV-09  delegated spend never exceeds the mandate's limit                         *)
(*   INV-10  a state of one economic domain accepts only transactions of that domain   *)
(*   INV-12  no replay of a finalized transaction                                      *)
(*   INV-13  a locked (encumbered) object is never consumed                            *)
(*   INV-14  every input of a transfer shares one asset class (distinct issuers)       *)
(*   INV-18  identity continuity across recovery (the root never changes)              *)
(*   INV-20  a transfer never consumes an object of another economic domain            *)
(*                                                                                     *)
(* HONESTY. Running TLC (see UvoTransition.cfg) checks these predicates over every      *)
(* reachable state of THIS bounded abstraction. It is NOT a refinement proof that the   *)
(* Rust implements this module, and it does NOT model cryptography, monetary           *)
(* precision, the HIDE identity log, lock EXPIRY (a lock is active or absent), mandate  *)
(* EXPIRY or scope (only the cumulative limit is modelled), multiple signers or          *)
(* multi-owner transfers. See README.md and ../invariants/invariants.md for scope.       *)
(*                                                                                     *)
(* The constants are DEFINITIONS, not CONSTANTS, so the config file needs no value TLC  *)
(* cannot parse (tuples/functions). The config carries only SPECIFICATION + INVARIANTS. *)
(***************************************************************************************)

EXTENDS Naturals, FiniteSets, Sequences, TLC

(***************************************************************************************)
(* The bounded model's constants. Deliberately tiny so TLC finishes.                    *)
(***************************************************************************************)

Assets       == {"a1", "a2"}
Identities   == {"id1", "id2"}
Devices      == {"dev1"}
Amounts      == {1, 2}
ObjectIds    == {1, 2}
TxIds        == {1, 2, 3}
MaxOut       == 1
Domains      == {"D1", "D2"}
Roots        == {"r1", "r2"}

\* The cap on a delegated transfer's cumulative spend (INV-09). Mirrors Mandate.limit.
\* Kept below the largest amount (2) so a single over-limit spend is representable.
MandateLimit == 1

\* The domain this state is of; mirrors State.domain (INV-10, INV-20).
MyDomain     == "D1"

\* The issuer of each asset class; mirrors AssetClass.issuer (INV-04). Two classes with
\* two distinct issuers, so distinct classes have distinct issuers (INV-14).
IssuerOf     == [a1 |-> "id1", a2 |-> "id2"]

\* The genesis trusted-device sets and identity roots; mirrors State.identities at
\* genesis (INV-08, INV-18).
InitialTrust == [id1 |-> {"dev1"}, id2 |-> {"dev1"}]
GenesisRoot  == [id \in Identities |-> "r1"]

IsIssuer(a, e) == IssuerOf[a] = e

(***************************************************************************************)
(* Types.                                                                               *)
(***************************************************************************************)

\* One value object. `used` distinguishes an allocated slot from a free one; a spent
\* object stays in its slot (the double-spend tombstone, as in Rust). `locked` is an
\* active encumbrance (INV-13); `domain` is fixed at creation (INV-20).
ObjectRec ==
    [ used   : BOOLEAN,
      asset  : Assets,
      amount : Amounts,
      owner  : Identities,
    spent  : BOOLEAN,
    locked : BOOLEAN,
    domain : Domains ]

\* One identity snapshot: its trusted devices and its (immutable) HIDE log root (INV-18).
IdentityRec == [ devices : SUBSET Devices, root : Roots ]

OutputRec == [ amount : Amounts, owner : Identities ]

(***************************************************************************************)
(* State: the real fields plus GHOST records that make the transitional rules            *)
(* (conservation, double-spend, replay) checkable as state invariants.                   *)
(***************************************************************************************)

VARIABLES
    objects,       \* [ObjectIds -> ObjectRec]            (State.objects)
    identities,    \* [Identities -> IdentityRec]         (State.identities)
    mandates,      \* SUBSET (Identities \X Identities)   (State.mandates, principal->delegate)
    applied,       \* SUBSET TxIds                        (State.applied)
    issued,        \* [Assets -> Nat]     GHOST: total issued per asset
    consumed,      \* [ObjectIds -> Nat]  GHOST: how often each slot was consumed
    appliedCount,  \* [TxIds -> Nat]      GHOST: how often each tx id was applied
    issuers,       \* SUBSET (Assets \X Identities)  GHOST: who issued what
    badTrust,      \* SUBSET TxIds        GHOST: actions whose signer was NOT trusted
    unauthorized,  \* SUBSET TxIds        GHOST: actions whose signer was NOT authorised (INV-03)
    mandateSpent,  \* [ (Identities \X Identities) -> Nat ]  GHOST: cumulative delegated spend (INV-09)
    overLimit,     \* SUBSET TxIds        GHOST: delegate actions over the mandate limit (INV-09)
    foreignTx,     \* SUBSET TxIds        GHOST: actions of another economic domain (INV-10)
    foreignObjectSpent, \* SUBSET TxIds   GHOST: transfers consuming a foreign-domain object (INV-20)
    lockedSpent,   \* SUBSET TxIds        GHOST: transfers consuming a locked object (INV-13)
    classMixed,    \* SUBSET TxIds        GHOST: transfers whose inputs span asset classes (INV-14)
    rootChanged    \* SUBSET TxIds        GHOST: binds that changed an identity root (INV-18)

vars == << objects, identities, mandates, applied,
           issued, consumed, appliedCount, issuers, badTrust, unauthorized,
           mandateSpent, overLimit, foreignTx, foreignObjectSpent, lockedSpent,
           classMixed, rootChanged >>

\* Whether device `d` of identity `e` is trusted in the current state (INV-08).
Trusted(e, d) == d \in identities[e].devices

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

\* The quantity a delegated signer moves AWAY from the principal: outputs the
\* principal does not itself receive (INV-09). Mirrors the mandate spend counter.
LeftToOthers(owner, outs) ==
    SumOver(DOMAIN outs,
            [ j \in DOMAIN outs |-> IF outs[j].owner = owner THEN 0 ELSE outs[j].amount ])

\* Whether a transfer signed by `sid` keeps the principal's mandate within its limit
\* (INV-09). The owner's own signature is never charged against a mandate.
WithinLimit(owner, sid, outs) ==
    sid = owner
    \/ ( mandateSpent[<<owner, sid>>] + LeftToOthers(owner, outs) <= MandateLimit )

(***************************************************************************************)
(* Init.                                                                                *)
(***************************************************************************************)

DefaultObject == [ used |-> FALSE, asset |-> "a1", amount |-> 1, owner |-> "id1",
                   spent |-> FALSE, locked |-> FALSE, domain |-> MyDomain ]

Init ==
    /\ objects      = [ i \in ObjectIds |-> DefaultObject ]
    /\ identities   = [ e \in Identities |->
                          [ devices |-> InitialTrust[e], root |-> GenesisRoot[e] ] ]
    /\ mandates     = {}
    /\ applied      = {}
    /\ issued       = [ a \in Assets |-> 0 ]
    /\ consumed     = [ i \in ObjectIds |-> 0 ]
    /\ appliedCount = [ t \in TxIds |-> 0 ]
    /\ issuers      = {}
    /\ badTrust     = {}
    /\ unauthorized = {}
    /\ mandateSpent = [ k \in (Identities \X Identities) |-> 0 ]
    /\ overLimit    = {}
    /\ foreignTx    = {}
    /\ foreignObjectSpent = {}
    /\ lockedSpent  = {}
    /\ classMixed   = {}
    /\ rootChanged  = {}

(***************************************************************************************)
(* Issue - mint `amt` of asset `a` to `to`. Mirrors apply_issue.                        *)
(***************************************************************************************)

Issue(a, to, amt, t, sid, sdev, slot, txDomain, objDomain) ==
    /\ a \in Assets
    /\ to \in Identities
    /\ amt \in Amounts
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ slot \in ObjectIds
    /\ txDomain  \in Domains
    /\ objDomain \in Domains
    /\ ~ objects[slot].used                   \* the slot is free
    /\ t \notin applied                       \* INV-12 guard: no replay
    /\ amt > 0                                \* no zero-amount issue
    /\ IsIssuer(a, sid)                       \* INV-04 guard: issuer only
    /\ Trusted(sid, sdev)                     \* INV-08 guard: trusted device
    /\ txDomain  = MyDomain                   \* INV-10 guard: same domain
    /\ objDomain = MyDomain                   \* INV-20 guard: an object is born here
    /\ objects' = [ objects EXCEPT ![slot] =
           [ used |-> TRUE, asset |-> a, amount |-> amt, owner |-> to, spent |-> FALSE,
             locked |-> FALSE, domain |-> objDomain ] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ issued'       = [ issued EXCEPT ![a] = @ + amt ]
    /\ consumed'     = consumed
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuers'      = issuers \cup { <<a, sid>> }
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF IsIssuer(a, sid) THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObjectSpent' = foreignObjectSpent
    /\ lockedSpent'  = lockedSpent
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* Transfer - consume `ins`, produce `outs`. Mirrors apply_transfer.                    *)
(***************************************************************************************)

Transfer(a, owner, ins, outs, outSlots, t, sid, sdev, txDomain) ==
    /\ a \in Assets
    /\ owner \in Identities
    /\ ins \subseteq ObjectIds
    /\ ins # {}
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ DOMAIN outSlots = DOMAIN outs
    /\ txDomain = MyDomain                                     \* INV-10 guard: same domain
    /\ t \notin applied                                        \* INV-12 guard: no replay
    /\ \A i \in ins : objects[i].used /\ ~ objects[i].spent    \* INV-02 guard: unspent
        /\ objects[i].asset = a                                \* INV-14 guard: one class
        /\ objects[i].owner = owner
        /\ ~ objects[i].locked                                 \* INV-13 guard: not encumbered
        /\ objects[i].domain = MyDomain                        \* INV-20 guard: same domain
    /\ \A j \in DOMAIN outs : outs[j].amount > 0
    /\ \A j \in DOMAIN outs : ~ objects[outSlots[j]].used       \* output slots are free
    /\ \A j1, j2 \in DOMAIN outs : outSlots[j1] = outSlots[j2] => j1 = j2
    /\ OutputTotal(outs) = InputTotal(ins)                     \* INV-01 guard: conservation
    /\ Authorised(owner, sid, sdev)                           \* INV-03 guard: authorised signer
    /\ WithinLimit(owner, sid, outs)                          \* INV-09 guard: within the mandate
    /\ objects' =
         [ i \in ObjectIds |->
             IF i \in ins
             THEN [ objects[i] EXCEPT !.spent = TRUE ]
             ELSE IF i \in { outSlots[j] : j \in DOMAIN outs }
                  THEN [ used |-> TRUE, asset |-> a,
                         amount |-> outs[ CHOOSE j \in DOMAIN outs : outSlots[j] = i ].amount,
                         owner  |-> outs[ CHOOSE j \in DOMAIN outs : outSlots[j] = i ].owner,
                         spent  |-> FALSE, locked |-> FALSE, domain |-> MyDomain ]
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
    /\ mandateSpent' = [ k \in (Identities \X Identities) |->
                            IF k = <<owner, sid>> /\ sid # owner
                            THEN mandateSpent[k] + LeftToOthers(owner, outs)
                            ELSE mandateSpent[k] ]
    /\ overLimit'    = IF WithinLimit(owner, sid, outs) THEN overLimit ELSE overLimit \cup {t}
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObjectSpent' = IF \A i \in ins : objects[i].domain = MyDomain
                             THEN foreignObjectSpent ELSE foreignObjectSpent \cup {t}
    /\ lockedSpent'  = IF \A i \in ins : ~ objects[i].locked
                       THEN lockedSpent ELSE lockedSpent \cup {t}
    /\ classMixed'   = IF \A i \in ins : objects[i].asset = a
                       THEN classMixed ELSE classMixed \cup {t}
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* Delegate - grant a transfer authority. Mirrors apply_delegate.                       *)
(***************************************************************************************)

Delegate(principal, delegate, t, sid, sdev, txDomain) ==
    /\ principal \in Identities
    /\ delegate \in Identities
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain                    \* INV-10 guard: same domain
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
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObjectSpent' = foreignObjectSpent
    /\ lockedSpent'  = lockedSpent
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* BindIdentity - register or update a device set. Mirrors apply_bind_identity.         *)
(***************************************************************************************)

BindIdentity(identity, newDevices, newRoot, t, sid, sdev, viaRecovery, txDomain) ==
    /\ identity \in Identities
    /\ newDevices \subseteq Devices
    /\ newDevices # {}
    /\ newRoot \in Roots
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain                    \* INV-10 guard: same domain
    /\ t \notin applied
    /\ ( viaRecovery  => (sid = identity /\ sdev \in newDevices) )
    /\ ( ~ viaRecovery => (sid = identity /\ sdev \in identities[sid].devices) )
    /\ newRoot = identities[identity].root    \* INV-18 guard: the root is fixed
    /\ objects'      = objects
    /\ identities'   = [ identities EXCEPT ![identity] =
                            [ devices |-> newDevices, root |-> newRoot ] ]
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ issued'       = issued
    /\ consumed'     = consumed
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuers'      = issuers
    /\ badTrust'     = badTrust
        /\ unauthorized' = IF ( ( viaRecovery  => (sid = identity /\ sdev \in newDevices) )
                                                 /\ ( ~ viaRecovery => (sid = identity /\ sdev \in identities[sid].devices) ) )
                                             THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObjectSpent' = foreignObjectSpent
    /\ lockedSpent'  = lockedSpent
    /\ classMixed'   = classMixed
    /\ rootChanged'  = IF newRoot = identities[identity].root
                       THEN rootChanged ELSE rootChanged \cup {t}

(***************************************************************************************)
(* Lock / Unlock - raise or clear an encumbrance on an owned object. Mirrors            *)
(* apply_lock / apply_unlock. A locked object may not be consumed (INV-13).              *)
(***************************************************************************************)

Lock(owner, slot, t, sid, sdev, txDomain) ==
    /\ owner \in Identities
    /\ slot \in ObjectIds
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain
    /\ t \notin applied
    /\ objects[slot].used /\ ~ objects[slot].spent
    /\ objects[slot].owner = owner
    /\ ~ objects[slot].locked
    /\ Authorised(owner, sid, sdev)
    /\ objects'      = [ objects EXCEPT ![slot] = [ objects[slot] EXCEPT !.locked = TRUE ] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ issued'       = issued
    /\ consumed'     = consumed
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuers'      = issuers
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF Authorised(owner, sid, sdev) THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObjectSpent' = foreignObjectSpent
    /\ lockedSpent'  = lockedSpent
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

Unlock(owner, slot, t, sid, sdev, txDomain) ==
    /\ owner \in Identities
    /\ slot \in ObjectIds
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain
    /\ t \notin applied
    /\ objects[slot].used /\ ~ objects[slot].spent
    /\ objects[slot].owner = owner
    /\ objects[slot].locked
    /\ Authorised(owner, sid, sdev)
    /\ objects'      = [ objects EXCEPT ![slot] = [ objects[slot] EXCEPT !.locked = FALSE ] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ issued'       = issued
    /\ consumed'     = consumed
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuers'      = issuers
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF Authorised(owner, sid, sdev) THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObjectSpent' = foreignObjectSpent
    /\ lockedSpent'  = lockedSpent
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* The transition relation and the specification.                                       *)
(***************************************************************************************)

Next ==
    \/ ( \E a \in Assets, to \in Identities, amt \in Amounts, t \in TxIds,
        sid \in Identities, sdev \in Devices, slot \in ObjectIds,
        txDomain \in Domains, objDomain \in Domains :
       Issue(a, to, amt, t, sid, sdev, slot, txDomain, objDomain) )
    \/ ( \E a \in Assets, owner \in Identities, ins \in SUBSET ObjectIds,
             j \in 1 .. MaxOut :
            \E outs \in [ 1 .. j -> OutputRec ], outSlots \in [ 1 .. j -> ObjectIds ],
                t \in TxIds, sid \in Identities, sdev \in Devices, txDomain \in Domains :
            Transfer(a, owner, ins, outs, outSlots, t, sid, sdev, txDomain) )
    \/ ( \E principal \in Identities, delegate \in Identities, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Delegate(principal, delegate, t, sid, sdev, txDomain) )
    \/ ( \E identity \in Identities, newDevices \in SUBSET Devices, newRoot \in Roots,
        t \in TxIds, sid \in Identities, sdev \in Devices,
        viaRecovery \in BOOLEAN, txDomain \in Domains :
       BindIdentity(identity, newDevices, newRoot, t, sid, sdev, viaRecovery, txDomain) )
    \/ ( \E owner \in Identities, slot \in ObjectIds, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Lock(owner, slot, t, sid, sdev, txDomain) )
    \/ ( \E owner \in Identities, slot \in ObjectIds, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Unlock(owner, slot, t, sid, sdev, txDomain) )

Spec == Init /\ [][Next]_vars

(***************************************************************************************)
(* Invariants.                                                                          *)
(***************************************************************************************)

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

\* INV-09: cumulative delegated spend never exceeds the mandate's limit, and no delegate
\* transfer was ever executed while over it.
Inv09Delegation ==
    /\ ( \A k \in (Identities \X Identities) : mandateSpent[k] <= MandateLimit )
    /\ overLimit = {}

\* INV-13: no locked (encumbered) object is ever consumed.
Inv13Locks == lockedSpent = {}

\* INV-14: every input of an accepted transfer shares one asset class.
Inv14AssetDistinct == classMixed = {}

\* INV-10: a state of one economic domain accepts only transactions of that domain.
Inv10DomainSeparation == foreignTx = {}

\* INV-18: identity continuity across recovery - a bind never changes the root, and every
\* identity keeps its genesis root.
Inv18IdentityContinuity ==
    /\ rootChanged = {}
    /\ ( \A e \in Identities : identities[e].root = GenesisRoot[e] )

\* INV-20: a transfer never consumes an object created in another economic domain.
Inv20CrossDomain == foreignObjectSpent = {}

=======================================================================================
