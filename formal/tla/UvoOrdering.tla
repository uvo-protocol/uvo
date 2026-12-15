----------------------- MODULE UvoOrdering -----------------------
(***************************************************************************************)
(* UVO - a bounded TLA+ MODEL of ONE agreement round (crates/uvo-net).                  *)
(*                                                                                     *)
(* This module models the *shape* of a single ordering round over a fixed validator set  *)
(* of n = 3f+1 nodes, the piece the loopback prototype in crates/uvo-net implements. It  *)
(* models BOTH checks the prototype performs, as two layers over the reachable states:   *)
(*                                                                                     *)
(*   LAYER 1 - the QUORUM (the fundamental safety). A vote phase: every node votes for   *)
(*   exactly one value (its commitment for the round), and a value is COMMITTED when a   *)
(*   set of at least 2f+1 nodes voted for THAT value. The safety is QuorumAgreement: no  *)
(*   two DISTINCT values are both committed. It follows from QUORUM INTERSECTION -- two  *)
(*   sets of size >= 2f+1 inside a universe of 3f+1 must intersect (2(2f+1) = 4f+2 >     *)
(*   3f+1), and a node votes at most once, so the node in the intersection cannot have   *)
(*   voted for both values; hence the two cannot both reach a quorum. This is the        *)
(*   property a full BFT proof needs and the earlier revision of this model omitted.     *)
(*                                                                                     *)
(*   LAYER 2 - the EQUIVOCATION REFUSAL (the prototype's extra check). The prototype     *)
(*   refuses a round whose leader sent two CONFLICTING commitments before it ever looks  *)
(*   at the quorum. `Conclude` models that: it records the round's decision, and it is   *)
(*   enabled only while every node was sent the same commitment. Its guard implies        *)
(*   Agreement (no two nodes that decided decided conflicting values) and NoSplitView    *)
(*   (an equivocating round lets no node decide).                                        *)
(*                                                                                     *)
(* The two layers are checked separately because they are SEPARABLE: removing the        *)
(* equivocation guard from `Conclude` still trips Agreement / NoSplitView, while         *)
(* weakening the quorum threshold on `Commit` trips QuorumAgreement -- evidence that it  *)
(* is the quorum rule, not the refusal, that makes a split decision impossible.          *)
(*                                                                                     *)
(* HONESTY. This is a MODEL, not a proof, and not a network. It does NOT model message   *)
(* loss, re-ordering, asynchrony, partition, DDoS, membership change, checkpointing,     *)
(* view change or the HIDE signatures of the real prototype. `crates/uvo-net/src/sim.rs` *)
(* implements both checks; that crate's README states exactly what it does and does not  *)
(* guarantee.                                                                            *)
(***************************************************************************************)

EXTENDS Naturals, FiniteSets

(***************************************************************************************)
(* The bounded model's constants. Deliberately tiny so TLC finishes.                    *)
(*                                                                                     *)
(* n = 3f+1 = 4 nodes, f = 1, and a quorum of 2f+1 = 3 of 4 -- the smallest validator   *)
(* set the prototype accepts (crates/uvo-net refuses fewer than 4). Two quorums of 3 in  *)
(* a universe of 4 must intersect, which is the property QuorumAgreement rests on.       *)
(***************************************************************************************)

F      == 1                          \* tolerated Byzantine/crash faults
Quorum == 2 * F + 1                  \* 2f+1 = 3: the votes a value needs to commit

Nodes  == {"n0", "n1", "n2", "n3"}   \* n = 3f + 1 = 4 validators
Values == {"v1", "v2"}               \* the two candidate commitments of the round
None   == "none"    \* the "no vote / not yet decided" marker; deliberately not in Values

(***************************************************************************************)
(* State.                                                                               *)
(***************************************************************************************)

VARIABLES
    sent,      \* [Nodes -> Values]                the commitment the leader sent each node
    voted,     \* [Nodes -> Values \cup {None}]    the value each node voted for (once)
    decided,   \* [Nodes -> Values \cup {None}]    the decision Conclude records (once)
    committed, \* SUBSET Values                    the values that reached a quorum
    splitSeen  \* BOOLEAN                          the round saw conflicting commitments

vars == << sent, voted, decided, committed, splitSeen >>

TypeOK ==
    /\ sent      \in [ Nodes -> Values ]
    /\ voted     \in [ Nodes -> (Values \cup {None}) ]
    /\ decided   \in [ Nodes -> (Values \cup {None}) ]
    /\ committed \in SUBSET Values
    /\ splitSeen \in BOOLEAN

\* The set of the commitments the leader sent, in this round.
SentValues == { sent[n] : n \in Nodes }

\* True when the leader sent every node the same commitment (it did NOT equivocate).
NoEquivocation == \A a, b \in Nodes : sent[a] = sent[b]

\* The nodes that voted for value `v` -- the voters a quorum for `v` is counted from.
VotersFor(v) == { n \in Nodes : voted[n] = v }

(***************************************************************************************)
(* Init: no node has decided, and the leader's pending proposal is a single value.      *)
(***************************************************************************************)

Init ==
    /\ sent      = [ n \in Nodes |-> "v1" ]
    /\ voted     = [ n \in Nodes |-> None ]
    /\ decided   = [ n \in Nodes |-> None ]
    /\ committed = {}
    /\ splitSeen = FALSE

(***************************************************************************************)
(* Propose - the leader chooses the commitment it sends to each node.                   *)
(*                                                                                     *)
(* This is where EQUIVOCATION lives: the leader may hand one subset of the nodes `vA`   *)
(* and the rest `vB`, and it is free to pick `vA # vB`. It is not the proposal that is  *)
(* guarded -- it is the DECISION below, which refuses a round that equivocated.         *)
(***************************************************************************************)

Propose(vA, vB, subset) ==
    /\ \A n \in Nodes : voted[n] = None      \* the round proposes before it votes
    /\ \A n \in Nodes : decided[n] = None    \* ... and before it decides
    /\ vA \in Values
    /\ vB \in Values
    /\ subset \subseteq Nodes
    /\ sent'      = [ n \in Nodes |-> IF n \in subset THEN vA ELSE vB ]
    /\ UNCHANGED << voted, decided, committed, splitSeen >>

(***************************************************************************************)
(* Vote - node `n` casts its ONE vote, for the commitment the leader sent it.            *)
(*                                                                                     *)
(* `voted[n] = None` is the VOTE-AT-MOST-ONCE guard, the second premise of the quorum    *)
(* intersection argument: the node in the intersection of two quorums cannot have voted  *)
(* for both values. (A node casts a single vote by construction, but the premise the     *)
(* safety rests on is written down as a guard so it is visible and irremovable silently.)*)
(***************************************************************************************)

Vote(n) ==
    /\ voted[n] = None                                  \* vote at most once
    /\ voted' = [ voted EXCEPT ![n] = sent[n] ]
    /\ UNCHANGED << sent, decided, committed, splitSeen >>

(***************************************************************************************)
(* Commit - a value reaches a quorum: at least 2f+1 nodes voted for THAT value.          *)
(*                                                                                     *)
(* This is LAYER 1, the fundamental safety, and it carries NO equivocation guard: the    *)
(* quorum and vote-once rules alone must stop two distinct values committing. Weaken     *)
(* `>= Quorum` (to `f+1`, or to `>= 1`) and TLC reports QuorumAgreement is violated.     *)
(***************************************************************************************)

Commit(v) ==
    /\ v \in Values
    /\ v \notin committed                               \* commit each value once
    /\ Cardinality(VotersFor(v)) >= Quorum              \* the quorum guard (the crux)
    /\ committed' = committed \cup { v }
    /\ UNCHANGED << sent, voted, decided, splitSeen >>

(***************************************************************************************)
(* Conclude - LAYER 2: the prototype's direct decision, refused on equivocation.         *)
(*                                                                                     *)
(* The equivocation guard: this action is enabled ONLY while the leader sent every node *)
(* the same commitment. That is the check `crates/uvo-net/src/sim.rs` performs (a round *)
(* with two distinct commitments is refused and no agreement is reported). Remove the    *)
(* guard and a round whose leader equivocated records two conflicting decisions.          *)
(***************************************************************************************)

Conclude ==
    /\ NoEquivocation                                   \* the equivocation guard
    /\ \A n \in Nodes : decided[n] = None               \* decide at most once
    /\ decided'      = [ n \in Nodes |-> sent[n] ]
    /\ UNCHANGED << sent, voted, committed, splitSeen >>

(***************************************************************************************)
(* DetectEquivocation - a leader that sent conflicting commitments is DETECTED: the      *)
(* round is refused, no node decides, and the split is recorded.                        *)
(***************************************************************************************)

DetectEquivocation ==
    /\ ~ NoEquivocation
    /\ splitSeen' = TRUE
    /\ UNCHANGED << sent, voted, decided, committed >>

Next ==
    \/ ( \E vA \in Values, vB \in Values, subset \in SUBSET Nodes :
        Propose(vA, vB, subset) )
    \/ ( \E n \in Nodes : Vote(n) )
    \/ ( \E v \in Values : Commit(v) )
    \/ Conclude
    \/ DetectEquivocation

Spec == Init /\ [][Next]_vars

(***************************************************************************************)
(* Invariants.                                                                          *)
(***************************************************************************************)

\* Agreement: no two nodes that DECIDED decided conflicting values. `Conclude` is the only
\* action that records a decision, and it runs only under the equivocation guard, so every
\* recorded decision is the same commitment.
Agreement ==
    \A a, b \in Nodes :
        ( decided[a] # None /\ decided[b] # None ) => decided[a] = decided[b]

\* NoSplitView: a round with an equivocating leader never lets any node decide (the
\* prototype refuses it). Equivalently: either the leader sent one commitment, or nothing
\* was decided.
NoSplitView ==
    NoEquivocation \/ ( \A n \in Nodes : decided[n] = None )

\* QuorumAgreement (LAYER 1, the crux): no two DISTINCT values are both committed.
\*
\* Justified by QUORUM INTERSECTION. A commit for a value needs a set of at least 2f+1
\* voters (Commit), and a node votes at most once (Vote). Two sets of size >= 2f+1 inside
\* a universe of 3f+1 nodes cannot be disjoint: 2(2f+1) = 4f+2 > 3f+1, so they share at
\* least (4f+2) - (3f+1) = f+1 >= 1 node. That shared node cannot have voted for both
\* values (it voted once), so the second value cannot also reach a quorum. Hence at most
\* one value is ever in `committed`. This is the property the previous revision of the
\* model did not state; weaken the quorum threshold and it fails.
QuorumAgreement ==
    \A v, w \in committed : v = w

=======================================================================================
