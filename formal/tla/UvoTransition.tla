--------------------------------- MODULE UvoTransition ---------------------------------
(***************************************************************************************)
(* UVO - a bounded TLA+ MODEL of the economic transition function F(S, T) = S'.        *)
(*                                                                                     *)
(* This module models the *economic* part of the UVO engine (crates/uvo-execution) for *)
(* every instruction (all sixteen TxBody variants): Issue, Transfer, Delegate,          *)
(* RevokeMandate, BindIdentity, Lock, Unlock, Burn, Consume, Redeem, Exchange, Lease,   *)
(* Pledge, Lend, Attest and Prove. It states TWELVE of the twenty invariants as         *)
(* machine-checkable predicates:                                                       *)
(*                                                                                     *)
(*   INV-01  quantity conservation per asset class                                     *)
(*   INV-02  no operation ever consumes an already-spent object                        *)
(*   INV-03  every operation is executed by an authorised signer                       *)
(*   INV-04  issuance, burn and redeem only by the asset's issuer                      *)
(*   INV-08  every signer device is trusted by its identity (BindIdentity exempt)      *)
(*   INV-09  delegated spend never exceeds the mandate's limit                         *)
(*   INV-10  a state of one economic domain accepts only transactions of that domain   *)
(*   INV-12  no replay of a finalized transaction                                      *)
(*   INV-13  a locked (encumbered) object is never consumed or re-encumbered           *)
(*   INV-14  every input of a transfer shares one asset class (distinct issuers)       *)
(*   INV-18  identity continuity across recovery (the root never changes)              *)
(*   INV-20  objects are created and consumed only in the current economic domain      *)
(*                                                                                     *)
(* HONESTY. Running TLC (see UvoTransition.cfg) checks these predicates over every      *)
(* reachable state of THIS bounded abstraction. It is NOT a refinement proof that the   *)
(* Rust implements this module, and it does NOT model cryptography, monetary           *)
(* precision, the HIDE identity log, lock EXPIRY (a lock is active or absent), lease   *)
(* or loan TERMS (a term has no clock here), mandate EXPIRY or scope (only the         *)
(* cumulative limit is modelled), the attestation digest (opaque and erased here),     *)
(* multiple signers, or multi-owner transfers. See README.md and                       *)
(* ../invariants/invariants.md for the exact scope.                                    *)
(*                                                                                     *)
(* SEPARABILITY. Every guard this file states was mutation-checked: removing it from a *)
(* COPY trips exactly the one invariant it mirrors, never two (see                     *)
(* ../invariants/invariants.md for the observed TLC output per guard). The shape that  *)
(* makes that true: an action's economic effect is computed over the LIVE portion of   *)
(* its inputs (see `Live`), conservation and destruction are stated per class, and the *)
(* initial state seeds one foreign-domain object so the consumption-side domain guards *)
(* have something observable to refuse.                                                *)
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
Amounts      == {1}
ObjectIds    == {1, 2, 3}
TxIds        == {1, 2, 3}
MaxOut       == 2
Domains      == {"D1", "D2"}
Roots        == {"r1", "r2"}

\* The cap on a delegated transfer's cumulative spend (INV-09). Mirrors Mandate.limit.
\* Set to 0 so that (with the singleton amount set) a single payment of 1 to a non-owner
\* already exceeds it -- an over-limit spend stays representable, so INV-09 is falsifiable.
MandateLimit == 0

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

\* One transfer / exchange output. Unlike the earlier model this carries its own asset,
\* so a transfer (or an exchange leg) can reconstruct a per-class total and INV-01 stays
\* separable from INV-14 (see the class-mixed transfer illustration in README.md).
OutputRec == [ asset : Assets, amount : Amounts, owner : Identities ]

(***************************************************************************************)
(* State: the real fields plus GHOST records that make the transitional rules            *)
(* (conservation, double-spend, replay) checkable as state invariants.                   *)
(***************************************************************************************)

VARIABLES
    objects,       \* [ObjectIds -> ObjectRec]            (State.objects)
    identities,    \* [Identities -> IdentityRec]         (State.identities)
    mandates,      \* SUBSET (Identities \X Identities)   (State.mandates, principal->delegate)
    applied,       \* SUBSET TxIds                        (State.applied)
    attests,       \* SUBSET (Identities \X Identities)   (State.attestations, attester->subject)
    onLoan,        \* SUBSET ObjectIds                    (State.loans, keyed by object)
    issued,        \* [Assets -> Nat]     GHOST: total issued per asset
    destroyed,     \* [Assets -> Nat]     GHOST: total destroyed (burned/consumed/redeemed)
    doubleSpent,   \* SUBSET TxIds        GHOST: operations whose inputs included a spent object (INV-02)
    appliedCount,  \* [TxIds -> Nat]      GHOST: how often each tx id was applied
    issuerActs,    \* SUBSET (Assets \X Identities)  GHOST: issuer-only acts (INV-04)
    badTrust,      \* SUBSET TxIds        GHOST: actions whose signer was NOT trusted
    unauthorized,  \* SUBSET TxIds        GHOST: signer NOT authorised (INV-03)
    mandateSpent,  \* [ (Identities \X Identities) -> Nat ]  GHOST: cumulative delegated spend (INV-09)
    overLimit,     \* SUBSET TxIds        GHOST: delegate actions over the mandate limit (INV-09)
    foreignTx,     \* SUBSET TxIds        GHOST: actions of another economic domain (INV-10)
    foreignObject, \* SUBSET TxIds        GHOST: actions on/creating a foreign-domain object (INV-20)
    lockedUsed,    \* SUBSET TxIds        GHOST: actions on a locked or on-loan object (INV-13)
    classMixed,    \* SUBSET TxIds        GHOST: transfers whose inputs span asset classes (INV-14)
    rootChanged    \* SUBSET TxIds        GHOST: binds that changed an identity root (INV-18)

vars == << objects, identities, mandates, applied, attests, onLoan,
           issued, destroyed, doubleSpent, appliedCount, issuerActs, badTrust, unauthorized,
           mandateSpent, overLimit, foreignTx, foreignObject, lockedUsed,
           classMixed, rootChanged >>

\* Whether device `d` of identity `e` is trusted in the current state (INV-08).
Trusted(e, d) == d \in identities[e].devices

\* Authorisation (INV-03): the owner signs with a trusted device, or a mandate holder
\* of the owner signs. Mirrors identity_authorised in crates/uvo-execution.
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

\* The indices of `S` whose slots hold a live (unspent) object. Every action moves or
\* destroys exactly the live portion of its inputs: with every spent-guard in place
\* `Live(S)` is `S` on every reachable state, so the unmutated model is unchanged;
\* with a spent-guard removed, an already-spent tombstone carries no live amount, so
\* touching it again has no economic effect and only the INV-02 ghost records it.
\* That is what makes INV-02 independently falsifiable: the mutation no longer
\* surfaces as an INV-01 conservation break as well.
Live(S) == { i \in S : ~ objects[i].spent }

\* The live amount of one object: the amount an action can actually move or destroy.
\* Zero for a spent tombstone (an exchange leg of zero is not representable, so the
\* leg conservation alone refuses a spent input).
LiveAmountOf(i) == IF objects[i].spent THEN 0 ELSE objects[i].amount

\* The indices of the unspent objects of one asset class.
UnspentIndices(a) == { j \in ObjectIds :
                         objects[j].used /\ ~ objects[j].spent /\ objects[j].asset = a }

\* Total unspent supply of one asset class (mirrors State.total_supply).
UnspentOf(a) ==
    SumOver(UnspentIndices(a), [ i \in ObjectIds |-> AmountOf(i) ])

\* The total amount held in the objects of set `S` that belong to asset class `c`.
InputTotalOf(c, S) ==
    SumOver({ i \in S : objects[i].asset = c }, [ i \in ObjectIds |-> AmountOf(i) ])

\* The total amount a set of outputs of asset class `c` carries (INV-01).
OutputTotalOf(c, k, outs) ==
    SumOver({ j \in 1 .. k : outs[j].asset = c }, [ j \in 1 .. k |-> outs[j].amount ])

\* The common asset class of the objects in a non-empty set (its inputs share one class
\* by the INV-14 guard, so this is well-defined exactly when the guard holds).
CommonAsset(S) == CHOOSE c \in Assets : \A i \in S : objects[i].asset = c

\* The common owner of a set of objects (unique by the operations' own guard).
CommonOwner(S) == CHOOSE e \in Identities : \A i \in S : objects[i].owner = e

\* The quantity a delegated signer moves AWAY from the principal: outputs the
\* principal does not itself receive (INV-09). Mirrors the mandate spend counter.
LeftToOthers(owner, k, outs) ==
    SumOver(1 .. k,
            [ j \in 1 .. k |-> IF outs[j].owner = owner THEN 0 ELSE outs[j].amount ])

\* Whether a transfer signed by `sid` keeps the principal's mandate within its limit
\* (INV-09). The owner's own signature is never charged against a mandate.
WithinLimit(owner, sid, k, outs) ==
    sid = owner
    \/ ( mandateSpent[<<owner, sid>>] + LeftToOthers(owner, k, outs) <= MandateLimit )

(***************************************************************************************)
(* Init.                                                                                *)
(***************************************************************************************)

DefaultObject == [ used |-> FALSE, asset |-> "a1", amount |-> 1, owner |-> "id1",
                   spent |-> FALSE, locked |-> FALSE, domain |-> MyDomain ]

\* A state may already hold an object minted in ANOTHER economic domain: a storage
\* anomaly or a future cross-domain import. That is the situation the consumption-side
\* domain guards (INV-20) exist to refuse, and the only way a foreign object can exist
\* while every creation guard is in place. The model seeds exactly one (slot 3, domain
\* "D2"), so removing a consumption-side domain guard has something to bite: the seed
\* itself violates nothing (INV-20 tracks the actions that touch it, not the storage),
\* and it is accounted as issued so INV-01 stays a pure equation.
ForeignSeed == [ used |-> TRUE, asset |-> "a1", amount |-> 1, owner |-> "id1",
                 spent |-> FALSE, locked |-> FALSE, domain |-> "D2" ]

Init ==
    /\ objects      = [ i \in ObjectIds |-> IF i = 3 THEN ForeignSeed ELSE DefaultObject ]
    /\ identities   = [ e \in Identities |->
                          [ devices |-> InitialTrust[e], root |-> GenesisRoot[e] ] ]
    /\ mandates     = {}
    /\ applied      = {}
    /\ attests      = {}
    /\ onLoan       = {}
    /\ issued       = [ a \in Assets |-> IF a = "a1" THEN 1 ELSE 0 ]
    /\ destroyed    = [ a \in Assets |-> 0 ]
    /\ doubleSpent  = {}
    /\ appliedCount = [ t \in TxIds |-> 0 ]
    /\ issuerActs   = {}
    /\ badTrust     = {}
    /\ unauthorized = {}
    /\ mandateSpent = [ k \in (Identities \X Identities) |-> 0 ]
    /\ overLimit    = {}
    /\ foreignTx    = {}
    /\ foreignObject = {}
    /\ lockedUsed   = {}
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
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = [ issued EXCEPT ![a] = @ + amt ]
    /\ destroyed'    = destroyed
    /\ doubleSpent'  = doubleSpent
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = IF IsIssuer(a, sid) THEN issuerActs ELSE issuerActs \cup {<<a, sid>>}
    /\ badTrust'     = IF Trusted(sid, sdev) THEN badTrust ELSE badTrust \cup {t}
    /\ unauthorized' = unauthorized
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = IF objDomain = MyDomain THEN foreignObject ELSE foreignObject \cup {t}
    /\ lockedUsed'   = lockedUsed
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* Transfer - consume `ins`, produce `outs`. Mirrors apply_transfer.                    *)
(*                                                                                     *)
(* A transfer's outputs carry their own asset class, and its conservation is checked    *)
(* PER CLASS (INV-01), while "the inputs share one class" is its own guard (INV-14).    *)
(* That is what makes the two invariants separable: removing the class guard admits a   *)
(* class-mixed transfer whose outputs still reconstruct each class, so INV-01 keeps     *)
(* holding and only INV-14 is violated. An output slot may be a consumed input slot (a  *)
(* re-mint), which is why INV-02 tracks consuming a *spent* object and not a slot.      *)
(*                                                                                     *)
(* Conservation is stated over `Live(ins)`, which is `ins` while the spent-guard above  *)
(* is in place (so the unmutated model is unchanged). Removing the spent-guard admits a *)
(* transfer whose inputs mix a spent tombstone with a live object; the tombstone then   *)
(* carries no live amount, the outputs reconstruct only the live part, and only INV-02  *)
(* (via `doubleSpent`) is violated -- INV-01 keeps holding. That is what makes the two  *)
(* independently falsifiable. An output slot may be a consumed input slot (a re-mint),  *)
(* which is why INV-02 tracks consuming a *spent* object and not a slot.                *)
(***************************************************************************************)

Transfer(owner, ins, k, outs, outSlots, t, sid, sdev, txDomain) ==
    /\ owner \in Identities
    /\ ins \subseteq ObjectIds
    /\ ins # {}
    /\ k \in 1 .. MaxOut
    /\ outs     \in [ 1 .. k -> OutputRec ]
    /\ outSlots \in [ 1 .. k -> ObjectIds ]
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain                                     \* INV-10 guard: same domain
    /\ t \notin applied                                        \* INV-12 guard: no replay
    /\ \A i \in ins : objects[i].used /\ ~ objects[i].spent    \* INV-02 guard: unspent
        /\ objects[i].owner = owner
        /\ ~ objects[i].locked                                 \* INV-13 guard: not encumbered
        /\ objects[i].domain = MyDomain                        \* INV-20 guard: same domain
    /\ \A j \in 1 .. k : outs[j].amount > 0
    /\ \A j \in 1 .. k : outSlots[j] \in ins \/ ~ objects[outSlots[j]].used  \* output slot: free or an input
    /\ \A j1, j2 \in 1 .. k : outSlots[j1] = outSlots[j2] => j1 = j2        \* outputs to distinct slots
    /\ \A c \in Assets : OutputTotalOf(c, k, outs) = InputTotalOf(c, Live(ins))   \* INV-01 guard: per-class conservation of the live inputs
    /\ \A i, j \in ins : objects[i].asset = objects[j].asset                \* INV-14 guard: one input class
    /\ Authorised(owner, sid, sdev)                           \* INV-03 guard: authorised signer
    /\ WithinLimit(owner, sid, k, outs)                       \* INV-09 guard: within the mandate
    /\ objects' =
         [ i \in ObjectIds |->
             IF \E j \in 1 .. k : outSlots[j] = i
             THEN LET j == CHOOSE j \in 1 .. k : outSlots[j] = i
                  IN [ used |-> TRUE, asset |-> outs[j].asset, amount |-> outs[j].amount,
                       owner |-> outs[j].owner, spent |-> FALSE, locked |-> FALSE,
                       domain |-> MyDomain ]
             ELSE IF i \in ins
                  THEN [ objects[i] EXCEPT !.spent = TRUE ]
                  ELSE objects[i] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = destroyed
    /\ doubleSpent'  = IF \A i \in ins : ~ objects[i].spent
                       THEN doubleSpent ELSE doubleSpent \cup {t}
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = issuerActs
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF Authorised(owner, sid, sdev) THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = [ k2 \in (Identities \X Identities) |->
                            IF k2 = <<owner, sid>> /\ sid # owner
                            THEN mandateSpent[k2] + LeftToOthers(owner, k, outs)
                            ELSE mandateSpent[k2] ]
    /\ overLimit'    = IF WithinLimit(owner, sid, k, outs) THEN overLimit ELSE overLimit \cup {t}
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = IF \A i \in ins : objects[i].domain = MyDomain
                        THEN foreignObject ELSE foreignObject \cup {t}
    /\ lockedUsed'   = IF \A i \in ins : ~ objects[i].locked
                       THEN lockedUsed ELSE lockedUsed \cup {t}
    /\ classMixed'   = IF \A i, j \in ins : objects[i].asset = objects[j].asset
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
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = destroyed
    /\ doubleSpent'  = doubleSpent
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = issuerActs
    /\ badTrust'     = IF Trusted(sid, sdev) THEN badTrust ELSE badTrust \cup {t}
    /\ unauthorized' = IF sid = principal THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = foreignObject
    /\ lockedUsed'   = lockedUsed
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* RevokeMandate - the principal withdraws a transfer authority. Mirrors                *)
(* apply_revoke_mandate.                                                                *)
(***************************************************************************************)

RevokeMandate(principal, delegate, t, sid, sdev, txDomain) ==
    /\ principal \in Identities
    /\ delegate \in Identities
    /\ <<principal, delegate>> \in mandates   \* the mandate must exist
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain                    \* INV-10 guard: same domain
    /\ t \notin applied
    /\ sid = principal                        \* only the principal may revoke
    /\ Trusted(sid, sdev)
    /\ objects'      = objects
    /\ identities'   = identities
    /\ mandates'     = mandates \ { <<principal, delegate>> }
    /\ applied'      = applied \cup {t}
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = destroyed
    /\ doubleSpent'  = doubleSpent
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = issuerActs
    /\ badTrust'     = IF Trusted(sid, sdev) THEN badTrust ELSE badTrust \cup {t}
    /\ unauthorized' = IF sid = principal THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = foreignObject
    /\ lockedUsed'   = lockedUsed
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
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = destroyed
    /\ doubleSpent'  = doubleSpent
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = issuerActs
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF ( ( viaRecovery  => (sid = identity /\ sdev \in newDevices) )
                                                 /\ ( ~ viaRecovery => (sid = identity /\ sdev \in identities[sid].devices) ) )
                                             THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = foreignObject
    /\ lockedUsed'   = lockedUsed
    /\ classMixed'   = classMixed
    /\ rootChanged'  = IF newRoot = identities[identity].root
                       THEN rootChanged ELSE rootChanged \cup {t}

(***************************************************************************************)
(* Lock / Unlock - raise or clear an encumbrance on an owned object. Mirrors            *)
(* apply_lock / apply_unlock. A locked object may not be consumed or re-encumbered      *)
(* (INV-13).                                                                            *)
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
    /\ ~ objects[slot].locked                 \* INV-13 guard (Lock): not already encumbered
    /\ Authorised(owner, sid, sdev)
    /\ objects'      = [ objects EXCEPT ![slot] = [ objects[slot] EXCEPT !.locked = TRUE ] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = destroyed
    /\ doubleSpent'  = doubleSpent
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = issuerActs
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF Authorised(owner, sid, sdev) THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = foreignObject
    /\ lockedUsed'   = IF ~ objects[slot].locked THEN lockedUsed ELSE lockedUsed \cup {t}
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
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = destroyed
    /\ doubleSpent'  = doubleSpent
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = issuerActs
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF Authorised(owner, sid, sdev) THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = foreignObject
    /\ lockedUsed'   = lockedUsed
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* Burn - destroy objects of one asset class, reducing its total supply. Mirrors        *)
(* apply_burn. Authorised by the class's issuer -- the mirror of Issue (INV-04); the    *)
(* destroyed amounts are added to `destroyed` so INV-01 keeps holding.                  *)
(***************************************************************************************)

Burn(objectsIn, t, sid, sdev, txDomain) ==
    /\ objectsIn \subseteq ObjectIds
    /\ objectsIn # {}
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain                                     \* INV-10 guard
    /\ t \notin applied                                        \* INV-12 guard
    /\ \A i \in objectsIn : objects[i].used /\ ~ objects[i].spent   \* INV-02 guard
        /\ ~ objects[i].locked                                 \* INV-13 guard
        /\ objects[i].domain = MyDomain                        \* INV-20 guard
    /\ \A i, j \in objectsIn : objects[i].asset = objects[j].asset  \* INV-14 guard: one class
    /\ IsIssuer(CommonAsset(objectsIn), sid)                   \* INV-04 guard: issuer only
    /\ Trusted(sid, sdev)                                      \* INV-08 guard
    /\ objects'      = [ i \in ObjectIds |->
                            IF i \in objectsIn
                            THEN [ objects[i] EXCEPT !.spent = TRUE ]
                            ELSE objects[i] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = [ c \in Assets |-> destroyed[c] + InputTotalOf(c, Live(objectsIn)) ]
    /\ doubleSpent'  = IF \A i \in objectsIn : ~ objects[i].spent
                       THEN doubleSpent ELSE doubleSpent \cup {t}
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = IF IsIssuer(CommonAsset(objectsIn), sid)
                       THEN issuerActs ELSE issuerActs \cup {<<CommonAsset(objectsIn), sid>>}
    /\ badTrust'     = IF Trusted(sid, sdev) THEN badTrust ELSE badTrust \cup {t}
    /\ unauthorized' = unauthorized
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = IF \A i \in objectsIn : objects[i].domain = MyDomain
                        THEN foreignObject ELSE foreignObject \cup {t}
    /\ lockedUsed'   = IF \A i \in objectsIn : ~ objects[i].locked
                       THEN lockedUsed ELSE lockedUsed \cup {t}
    /\ classMixed'   = IF \A i, j \in objectsIn : objects[i].asset = objects[j].asset
                       THEN classMixed ELSE classMixed \cup {t}
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* Consume - extinguish owned objects by exercising the consume right over each.        *)
(* Mirrors apply_consume. Authorised by the common owner (INV-03).                      *)
(***************************************************************************************)

Consume(objectsIn, t, sid, sdev, txDomain) ==
    /\ objectsIn \subseteq ObjectIds
    /\ objectsIn # {}
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain                                     \* INV-10 guard
    /\ t \notin applied                                        \* INV-12 guard
    /\ \A i \in objectsIn : objects[i].used /\ ~ objects[i].spent   \* INV-02 guard
        /\ ~ objects[i].locked                                 \* INV-13 guard
        /\ objects[i].domain = MyDomain                        \* INV-20 guard
    /\ \A i, j \in objectsIn : objects[i].owner = objects[j].owner  \* one common owner
    /\ Authorised(CommonOwner(objectsIn), sid, sdev)           \* INV-03 guard: owner only
    /\ objects'      = [ i \in ObjectIds |->
                            IF i \in objectsIn
                            THEN [ objects[i] EXCEPT !.spent = TRUE ]
                            ELSE objects[i] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = [ c \in Assets |-> destroyed[c] + InputTotalOf(c, Live(objectsIn)) ]
    /\ doubleSpent'  = IF \A i \in objectsIn : ~ objects[i].spent
                       THEN doubleSpent ELSE doubleSpent \cup {t}
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = issuerActs
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF Authorised(CommonOwner(objectsIn), sid, sdev)
                       THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = IF \A i \in objectsIn : objects[i].domain = MyDomain
                        THEN foreignObject ELSE foreignObject \cup {t}
    /\ lockedUsed'   = IF \A i \in objectsIn : ~ objects[i].locked
                       THEN lockedUsed ELSE lockedUsed \cup {t}
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* Redeem - honour a claim by returning its objects to the class's issuer. Mirrors      *)
(* apply_redeem. The one operation authorised by BOTH the common owner (INV-03) AND     *)
(* the class's issuer (INV-04).                                                         *)
(***************************************************************************************)

Redeem(objectsIn, t, sid, sdev, txDomain) ==
    /\ objectsIn \subseteq ObjectIds
    /\ objectsIn # {}
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain                                     \* INV-10 guard
    /\ t \notin applied                                        \* INV-12 guard
    /\ \A i \in objectsIn : objects[i].used /\ ~ objects[i].spent   \* INV-02 guard
        /\ ~ objects[i].locked                                 \* INV-13 guard
        /\ objects[i].domain = MyDomain                        \* INV-20 guard
    /\ \A i, j \in objectsIn : objects[i].asset = objects[j].asset  \* INV-14 guard: one class
    /\ \A i, j \in objectsIn : objects[i].owner = objects[j].owner  \* one common owner
    /\ Authorised(CommonOwner(objectsIn), sid, sdev)           \* INV-03 guard: holder surrenders
    /\ IsIssuer(CommonAsset(objectsIn), sid)                   \* INV-04 guard: issuer honours
    /\ Trusted(sid, sdev)                                      \* INV-08 guard
    /\ objects'      = [ i \in ObjectIds |->
                            IF i \in objectsIn
                            THEN [ objects[i] EXCEPT !.spent = TRUE ]
                            ELSE objects[i] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = [ c \in Assets |-> destroyed[c] + InputTotalOf(c, Live(objectsIn)) ]
    /\ doubleSpent'  = IF \A i \in objectsIn : ~ objects[i].spent
                       THEN doubleSpent ELSE doubleSpent \cup {t}
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = IF IsIssuer(CommonAsset(objectsIn), sid)
                       THEN issuerActs ELSE issuerActs \cup {<<CommonAsset(objectsIn), sid>>}
    /\ badTrust'     = IF Trusted(sid, sdev) THEN badTrust ELSE badTrust \cup {t}
    /\ unauthorized' = IF Authorised(CommonOwner(objectsIn), sid, sdev)
                       THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = IF \A i \in objectsIn : objects[i].domain = MyDomain
                        THEN foreignObject ELSE foreignObject \cup {t}
    /\ lockedUsed'   = IF \A i \in objectsIn : ~ objects[i].locked
                       THEN lockedUsed ELSE lockedUsed \cup {t}
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* Exchange - an atomic two-sided swap. Mirrors apply_exchange. Each leg is modelled as *)
(* 1 input -> 1 output of the SAME asset class (per-leg conservation, INV-01); every    *)
(* input of both legs must be authorised (INV-03).                                      *)
(***************************************************************************************)

Exchange(inA, inB, outA, outB, outSlotA, outSlotB, t, sid, sdev, txDomain) ==
    /\ inA \in ObjectIds
    /\ inB \in ObjectIds
    /\ inA # inB
    /\ outA \in OutputRec
    /\ outB \in OutputRec
    /\ outSlotA \in ObjectIds
    /\ outSlotB \in ObjectIds
    /\ outSlotA # outSlotB
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain                                     \* INV-10 guard
    /\ t \notin applied                                        \* INV-12 guard
    /\ \A i \in {inA, inB} : objects[i].used /\ ~ objects[i].spent  \* INV-02 guard
        /\ ~ objects[i].locked                                 \* INV-13 guard
        /\ objects[i].domain = MyDomain                        \* INV-20 guard
    /\ ( outSlotA \in {inA, inB} \/ ~ objects[outSlotA].used )
    /\ ( outSlotB \in {inA, inB} \/ ~ objects[outSlotB].used )
    /\ outA.asset = objects[inA].asset /\ outA.amount = LiveAmountOf(inA)   \* INV-01 guard: leg A conserves the live amount
    /\ outB.asset = objects[inB].asset /\ outB.amount = LiveAmountOf(inB)   \* INV-01 guard: leg B conserves the live amount
    /\ Authorised(objects[inA].owner, sid, sdev)               \* INV-03 guard: leg A owner
    /\ Authorised(objects[inB].owner, sid, sdev)               \* INV-03 guard: leg B owner
    /\ objects'      = [ i \in ObjectIds |->
                            IF i = outSlotA
                            THEN [ used |-> TRUE, asset |-> outA.asset, amount |-> outA.amount,
                                   owner |-> outA.owner, spent |-> FALSE, locked |-> FALSE,
                                   domain |-> MyDomain ]
                            ELSE IF i = outSlotB
                            THEN [ used |-> TRUE, asset |-> outB.asset, amount |-> outB.amount,
                                   owner |-> outB.owner, spent |-> FALSE, locked |-> FALSE,
                                   domain |-> MyDomain ]
                            ELSE IF i \in {inA, inB}
                            THEN [ objects[i] EXCEPT !.spent = TRUE ]
                            ELSE objects[i] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = destroyed
    /\ doubleSpent'  = IF \A i \in {inA, inB} : ~ objects[i].spent
                       THEN doubleSpent ELSE doubleSpent \cup {t}
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = issuerActs
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF Authorised(objects[inA].owner, sid, sdev)
                            /\ Authorised(objects[inB].owner, sid, sdev)
                       THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = IF \A i \in {inA, inB} : objects[i].domain = MyDomain
                        THEN foreignObject ELSE foreignObject \cup {t}
    /\ lockedUsed'   = IF \A i \in {inA, inB} : ~ objects[i].locked
                       THEN lockedUsed ELSE lockedUsed \cup {t}
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* Lease / Pledge - encumber one object in favour of a counterparty. Mirrors            *)
(* apply_lease / apply_pledge. A term's clock is abstracted away: an encumbered object  *)
(* may not be encumbered again (INV-13).                                                *)
(***************************************************************************************)

Lease(owner, slot, lessee, t, sid, sdev, txDomain) ==
    /\ owner \in Identities
    /\ slot \in ObjectIds
    /\ lessee \in Identities
    /\ lessee # owner
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain
    /\ t \notin applied
    /\ objects[slot].used /\ ~ objects[slot].spent
    /\ objects[slot].owner = owner
    /\ objects[slot].domain = MyDomain
    /\ ~ objects[slot].locked                 \* INV-13 guard (Lease): not already encumbered
    /\ Authorised(owner, sid, sdev)           \* INV-03 guard
    /\ objects'      = [ objects EXCEPT ![slot] = [ objects[slot] EXCEPT !.locked = TRUE ] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = destroyed
    /\ doubleSpent'  = doubleSpent
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = issuerActs
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF Authorised(owner, sid, sdev) THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = IF objects[slot].domain = MyDomain THEN foreignObject ELSE foreignObject \cup {t}
    /\ lockedUsed'   = IF ~ objects[slot].locked THEN lockedUsed ELSE lockedUsed \cup {t}
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

Pledge(owner, slot, pledgee, t, sid, sdev, txDomain) ==
    /\ owner \in Identities
    /\ slot \in ObjectIds
    /\ pledgee \in Identities
    /\ pledgee # owner
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain
    /\ t \notin applied
    /\ objects[slot].used /\ ~ objects[slot].spent
    /\ objects[slot].owner = owner
    /\ objects[slot].domain = MyDomain
    /\ ~ objects[slot].locked                 \* INV-13 guard (Pledge): not already encumbered
    /\ Authorised(owner, sid, sdev)           \* INV-03 guard
    /\ objects'      = [ objects EXCEPT ![slot] = [ objects[slot] EXCEPT !.locked = TRUE ] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ attests'      = attests
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = destroyed
    /\ doubleSpent'  = doubleSpent
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = issuerActs
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF Authorised(owner, sid, sdev) THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = IF objects[slot].domain = MyDomain THEN foreignObject ELSE foreignObject \cup {t}
    /\ lockedUsed'   = IF ~ objects[slot].locked THEN lockedUsed ELSE lockedUsed \cup {t}
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* Lend - hand possession of one object to a borrower, recording the debt. Mirrors      *)
(* apply_lend. The borrower becomes the owner and may spend it; the obligation is kept  *)
(* (onLoan), so an object already on loan cannot be lent again (INV-13).                *)
(***************************************************************************************)

Lend(owner, slot, borrower, t, sid, sdev, txDomain) ==
    /\ owner \in Identities
    /\ slot \in ObjectIds
    /\ borrower \in Identities
    /\ borrower # owner
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain
    /\ t \notin applied
    /\ objects[slot].used /\ ~ objects[slot].spent
    /\ objects[slot].owner = owner
    /\ objects[slot].domain = MyDomain
    /\ ~ objects[slot].locked                 \* INV-13 guard: not encumbered
    /\ slot \notin onLoan                     \* INV-13 guard: not already on loan
    /\ Authorised(owner, sid, sdev)           \* INV-03 guard
    /\ objects'      = [ objects EXCEPT ![slot] = [ objects[slot] EXCEPT !.owner = borrower ] ]
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ attests'      = attests
    /\ onLoan'       = onLoan \cup {slot}
    /\ issued'       = issued
    /\ destroyed'    = destroyed
    /\ doubleSpent'  = doubleSpent
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = issuerActs
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF Authorised(owner, sid, sdev) THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = IF objects[slot].domain = MyDomain THEN foreignObject ELSE foreignObject \cup {t}
    /\ lockedUsed'   = IF (~ objects[slot].locked) /\ (slot \notin onLoan)
                       THEN lockedUsed ELSE lockedUsed \cup {t}
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* Attest - record a signed statement one identity publishes about another. Mirrors     *)
(* apply_attest. The attester MUST be a signer (INV-03); the digest is opaque and is    *)
(* erased in the model (the registry is a set of (attester, subject) statements).       *)
(***************************************************************************************)

Attest(attester, subject, t, sid, sdev, txDomain) ==
    /\ attester \in Identities
    /\ subject \in Identities
    /\ <<attester, subject>> \notin attests   \* no duplicate statement
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain
    /\ t \notin applied
    /\ Authorised(attester, sid, sdev)        \* INV-03 guard: only the attester may attest
    /\ objects'      = objects
    /\ identities'   = identities
    /\ mandates'     = mandates
    /\ applied'      = applied \cup {t}
    /\ attests'      = attests \cup { <<attester, subject>> }
    /\ onLoan'       = onLoan
    /\ issued'       = issued
    /\ destroyed'    = destroyed
    /\ doubleSpent'  = doubleSpent
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ issuerActs'   = issuerActs
    /\ badTrust'     = badTrust
    /\ unauthorized' = IF Authorised(attester, sid, sdev) THEN unauthorized ELSE unauthorized \cup {t}
    /\ mandateSpent' = mandateSpent
    /\ overLimit'    = overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ foreignObject' = foreignObject
    /\ lockedUsed'   = lockedUsed
    /\ classMixed'   = classMixed
    /\ rootChanged'  = rootChanged

(***************************************************************************************)
(* Prove - present a recorded attestation. Mirrors apply_prove. Two gates: the record   *)
(* must exist, and a signer must be its attester (read from the record, INV-03).        *)
(***************************************************************************************)

Prove(attester, subject, t, sid, sdev, txDomain) ==
    /\ attester \in Identities
    /\ subject \in Identities
    /\ <<attester, subject>> \in attests      \* the attestation is recorded
    /\ t \in TxIds
    /\ sid \in Identities
    /\ sdev \in Devices
    /\ txDomain \in Domains
    /\ txDomain = MyDomain
    /\ t \notin applied
    /\ Authorised(attester, sid, sdev)        \* INV-03 guard: only the attester may prove
    /\ UNCHANGED objects
    /\ UNCHANGED identities
    /\ UNCHANGED mandates
    /\ applied'      = applied \cup {t}
    /\ UNCHANGED attests
    /\ UNCHANGED onLoan
    /\ UNCHANGED issued
    /\ UNCHANGED destroyed
    /\ UNCHANGED doubleSpent
    /\ appliedCount' = [ appliedCount EXCEPT ![t] = @ + 1 ]
    /\ UNCHANGED issuerActs
    /\ UNCHANGED badTrust
    /\ unauthorized' = IF Authorised(attester, sid, sdev) THEN unauthorized ELSE unauthorized \cup {t}
    /\ UNCHANGED mandateSpent
    /\ UNCHANGED overLimit
    /\ foreignTx'    = IF txDomain = MyDomain THEN foreignTx ELSE foreignTx \cup {t}
    /\ UNCHANGED foreignObject
    /\ UNCHANGED lockedUsed
    /\ UNCHANGED classMixed
    /\ UNCHANGED rootChanged

(***************************************************************************************)
(* The transition relation and the specification.                                       *)
(***************************************************************************************)

Next ==
    \/ ( \E a \in Assets, to \in Identities, amt \in Amounts, t \in TxIds,
        sid \in Identities, sdev \in Devices, slot \in ObjectIds,
        txDomain \in Domains, objDomain \in Domains :
       Issue(a, to, amt, t, sid, sdev, slot, txDomain, objDomain) )
    \/ ( \E owner \in Identities, ins \in SUBSET ObjectIds, k \in 1 .. MaxOut :
            \E outs \in [ 1 .. k -> OutputRec ], outSlots \in [ 1 .. k -> ObjectIds ],
                t \in TxIds, sid \in Identities, sdev \in Devices, txDomain \in Domains :
            Transfer(owner, ins, k, outs, outSlots, t, sid, sdev, txDomain) )
    \/ ( \E principal \in Identities, delegate \in Identities, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Delegate(principal, delegate, t, sid, sdev, txDomain) )
    \/ ( \E principal \in Identities, delegate \in Identities, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       RevokeMandate(principal, delegate, t, sid, sdev, txDomain) )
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
    \/ ( \E objectsIn \in SUBSET ObjectIds, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Burn(objectsIn, t, sid, sdev, txDomain) )
    \/ ( \E objectsIn \in SUBSET ObjectIds, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Consume(objectsIn, t, sid, sdev, txDomain) )
    \/ ( \E objectsIn \in SUBSET ObjectIds, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Redeem(objectsIn, t, sid, sdev, txDomain) )
    \/ ( \E inA \in ObjectIds, inB \in ObjectIds, outA \in OutputRec, outB \in OutputRec,
            outSlotA \in ObjectIds, outSlotB \in ObjectIds, t \in TxIds,
            sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Exchange(inA, inB, outA, outB, outSlotA, outSlotB, t, sid, sdev, txDomain) )
    \/ ( \E owner \in Identities, slot \in ObjectIds, lessee \in Identities, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Lease(owner, slot, lessee, t, sid, sdev, txDomain) )
    \/ ( \E owner \in Identities, slot \in ObjectIds, pledgee \in Identities, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Pledge(owner, slot, pledgee, t, sid, sdev, txDomain) )
    \/ ( \E owner \in Identities, slot \in ObjectIds, borrower \in Identities, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Lend(owner, slot, borrower, t, sid, sdev, txDomain) )
    \/ ( \E attester \in Identities, subject \in Identities, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Attest(attester, subject, t, sid, sdev, txDomain) )
    \/ ( \E attester \in Identities, subject \in Identities, t \in TxIds,
        sid \in Identities, sdev \in Devices, txDomain \in Domains :
       Prove(attester, subject, t, sid, sdev, txDomain) )

Spec == Init /\ [][Next]_vars

(***************************************************************************************)
(* Invariants.                                                                          *)
(***************************************************************************************)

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

\* INV-01: the unspent supply plus what was destroyed of every asset class equals what
\* was issued of it. Destruction (burn/consume/redeem) is why the total is not simply
\* `UnspentOf(a) = issued[a]`.
Inv01Conservation == \A a \in Assets : UnspentOf(a) + destroyed[a] = issued[a]

\* INV-02: no operation ever consumed an object that was already spent.
Inv02NoDoubleSpend == doubleSpent = {}

\* INV-03: no operation was ever executed by an unauthorised signer.
Inv03Authorised == unauthorized = {}

\* INV-04: only the declared issuer of an asset class performs an issuer-only act
\* (issue, burn, redeem).
Inv04IssuerOnly == \A p \in issuerActs : p[2] = IssuerOf[p[1]]

\* INV-08: no action was ever signed by an untrusted device.
Inv08TrustedDevice == badTrust = {}

\* INV-12: no transaction id is ever applied twice.
Inv12NoReplay == \A t \in TxIds : appliedCount[t] <= 1

\* INV-09: cumulative delegated spend never exceeds the mandate's limit, and no delegate
\* transfer was ever executed while over it.
Inv09Delegation ==
    /\ ( \A k \in (Identities \X Identities) : mandateSpent[k] <= MandateLimit )
    /\ overLimit = {}

\* INV-13: no locked, or on-loan, object is ever consumed or re-encumbered.
Inv13Locks == lockedUsed = {}

\* INV-14: every input of an accepted transfer shares one asset class.
Inv14AssetDistinct == classMixed = {}

\* INV-10: a state of one economic domain accepts only transactions of that domain.
Inv10DomainSeparation == foreignTx = {}

\* INV-18: identity continuity across recovery - a bind never changes the root, and every
\* identity keeps its genesis root.
Inv18IdentityContinuity ==
    /\ rootChanged = {}
    /\ ( \A e \in Identities : identities[e].root = GenesisRoot[e] )

\* INV-20: objects are created and consumed only within the current economic domain.
Inv20CrossDomain == foreignObject = {}

=======================================================================================
