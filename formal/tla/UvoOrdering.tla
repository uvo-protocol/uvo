----------------------- MODULE UvoOrdering -----------------------
(***************************************************************************************)
(* UVO - a bounded TLA+ MODEL of ONE agreement round (crates/uvo-net).                  *)
(*                                                                                     *)
(* This module models the *shape* of a single ordering round over a fixed validator set, *)
(* the piece the loopback prototype in crates/uvo-net implements: a leader sends each    *)
(* node a commitment for the round, every node decides the commitment it was sent, and   *)
(* a round whose leader sent two CONFLICTING commitments is refused (no node decides).   *)
(* It states two safety predicates over the reachable states of that abstraction:        *)
(*                                                                                     *)
(*   Agreement    no two nodes that decided in the round decided CONFLICTING values      *)
(*   NoSplitView  a round whose leader equivocated lets no node decide                   *)
(*                                                                                     *)
(* The mechanism under check is the EQUIVOCATION GUARD: `Conclude` (the action that      *)
(* makes the round's decision) is enabled only while every node was sent the same        *)
(* commitment. Remove that one guard and TLC reports both predicates violated -- a       *)
(* counterexample trace that makes the round decide two conflicting values.              *)
(*                                                                                     *)
(* HONESTY. This is a MODEL, not a proof, and not a network. It does NOT model message   *)
(* loss, re-ordering, asynchrony, partition, DDoS, membership change, checkpointing,     *)
(* view change, the HIDE signatures of the real prototype, or quorum INTERSECTION: the   *)
(* safety here is the equivocation check the prototype performs (it refuses a round with *)
(* two distinct commitments), not the 2f+1-of-3f+1 intersection that a full BFT proof    *)
(* would need. `crates/uvo-net/src/sim.rs` implements the check; that crate's README     *)
(* states exactly what it does and does not guarantee.                                   *)
(***************************************************************************************)

EXTENDS Naturals, FiniteSets

(***************************************************************************************)
(* The bounded model's constants. Deliberately tiny so TLC finishes.                    *)
(***************************************************************************************)

Nodes  == {"n0", "n1", "n2", "n3"}
Values == {"v1", "v2"}
None   == "none"    \* the "not yet decided" marker; deliberately not in Values

(***************************************************************************************)
(* State.                                                                               *)
(***************************************************************************************)

VARIABLES
    sent,     \* [Nodes -> Values]          the commitment the leader sent each node
    decided,  \* [Nodes -> Values \cup {None}]  the commitment each node decided (once)
    splitSeen \* BOOLEAN                    the round saw conflicting commitments

vars == << sent, decided, splitSeen >>

TypeOK ==
    /\ sent     \in [ Nodes -> Values ]
    /\ decided  \in [ Nodes -> (Values \cup {None}) ]
    /\ splitSeen \in BOOLEAN

\* The set of the commitments the leader sent, in this round.
SentValues == { sent[n] : n \in Nodes }

\* True when the leader sent every node the same commitment (it did NOT equivocate).
NoEquivocation == \A a, b \in Nodes : sent[a] = sent[b]

(***************************************************************************************)
(* Init: no node has decided, and the leader's pending proposal is a single value.      *)
(***************************************************************************************)

Init ==
    /\ sent      = [ n \in Nodes |-> "v1" ]
    /\ decided   = [ n \in Nodes |-> None ]
    /\ splitSeen = FALSE

(***************************************************************************************)
(* Propose - the leader chooses the commitment it sends to each node.                   *)
(*                                                                                     *)
(* This is where EQUIVOCATION lives: the leader may hand one subset of the nodes `vA`   *)
(* and the rest `vB`, and it is free to pick `vA # vB`. It is not the proposal that is  *)
(* guarded -- it is the DECISION below, which refuses a round that equivocated.         *)
(***************************************************************************************)

Propose(vA, vB, subset) ==
    /\ \A n \in Nodes : decided[n] = None    \* the round proposes before it decides
    /\ vA \in Values
    /\ vB \in Values
    /\ subset \subseteq Nodes
    /\ sent'      = [ n \in Nodes |-> IF n \in subset THEN vA ELSE vB ]
    /\ UNCHANGED decided
    /\ UNCHANGED splitSeen

(***************************************************************************************)
(* Conclude - every node decides the commitment it was sent.                            *)
(*                                                                                     *)
(* The equivocation guard: this action is enabled ONLY while the leader sent every node *)
(* the same commitment. That is the check `crates/uvo-net/src/sim.rs` performs (a round *)
(* with two distinct commitments is refused and no agreement is reported). Remove the    *)
(* guard and a round whose leader equivocated decides two conflicting values.            *)
(***************************************************************************************)

Conclude ==
    /\ NoEquivocation                                   \* the equivocation guard
    /\ \A n \in Nodes : decided[n] = None               \* decide at most once
    /\ decided'      = [ n \in Nodes |-> sent[n] ]
    /\ UNCHANGED sent
    /\ UNCHANGED splitSeen

(***************************************************************************************)
(* DetectEquivocation - a leader that sent conflicting commitments is DETECTED: the      *)
(* round is refused, no node decides, and the split is recorded.                        *)
(***************************************************************************************)

DetectEquivocation ==
    /\ ~ NoEquivocation
    /\ splitSeen' = TRUE
    /\ UNCHANGED sent
    /\ UNCHANGED decided

Next ==
    \/ ( \E vA \in Values, vB \in Values, subset \in SUBSET Nodes :
        Propose(vA, vB, subset) )
    \/ Conclude
    \/ DetectEquivocation

Spec == Init /\ [][Next]_vars

(***************************************************************************************)
(* Invariants.                                                                          *)
(***************************************************************************************)

\* Agreement: no two quorum-agreed values conflict. Every node's decision stands for a
\* quorum's decision for the round, so two nodes that decided must have decided the same
\* value -- two conflicting quorum-agreed values would be exactly two nodes deciding
\* different commitments.
Agreement ==
    \A a, b \in Nodes :
        ( decided[a] # None /\ decided[b] # None ) => decided[a] = decided[b]

\* NoSplitView: a round with an equivocating leader never lets any node decide (it is
\* refused). Equivalently: either the leader sent one commitment, or nothing decided.
NoSplitView ==
    NoEquivocation \/ ( \A n \in Nodes : decided[n] = None )

=======================================================================================
