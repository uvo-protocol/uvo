--------------------- MODULE UvoPartition ---------------------
(********************************************************************************)
(* UVO - a bounded TLA+ MODEL of partition protection (UVO-0008 NR-17..NR-19).     *)
(*                                                                                *)
(* spec/consensus/network.md section 2.5 states the partition requirement: a        *)
(* domain with more than one writer MUST run an ordering layer whose safety holds   *)
(* under partition -- no two conflicting successors of one parent MAY both be       *)
(* final. The safety hazard of a partition is exactly that: two subsets of nodes    *)
(* cannot communicate, and each subset finalises a DIFFERENT successor of one       *)
(* parent, so the domain forks.                                                    *)
(*                                                                                *)
(* WHAT IS MODELLED. One parent block P with two DIFFERENT successors s1 and s2.    *)
(* The n = 3f+1 = 4 nodes are split into two partitions (each node belongs to one; *)
(* nodes in different partitions cannot exchange votes, so a successor is only      *)
(* ever voted for by the nodes of its own partition). Each partition proposes one   *)
(* successor; a node casts its ONE vote for its own partition's proposal. A          *)
(* successor is FINAL when at least 2f+1 = 3 of the 4 nodes voted for it.           *)
(*                                                                                *)
(* THE SAFETY PREDICATE. NoTwoConflictingFinal: at most one successor of the parent *)
(* is final -- s1 and s2, being different successors of the same parent, conflict. *)
(*                                                                                *)
(* WHY IT HOLDS (BY THE QUORUM RULE, NOT BY THE TRANSPORT). A quorum for s1 needs   *)
(* 2f+1 = 3 nodes; likewise for s2. Two quorums of 3 inside the 4 nodes must        *)
(* intersect (2(2f+1) = 4f+2 > 3f+1), and a node votes ONCE, so the shared node    *)
(* cannot have voted for both s1 and s2 -- the two successors cannot both gather a *)
(* quorum. Equivalently a partition cannot hold two disjoint quorums: 3 + 3 = 6 >  *)
(* 4 = n. The partition HAZARD (two subsets each reaching a quorum for a different  *)
(* successor) is therefore CLOSED BY THE QUORUM RULE ALONE; the transport is not    *)
(* what makes it safe, and no transport can make a too-small quorum safe.          *)
(*                                                                                *)
(* MUTATION-PROVEN (the run edits a COPY; the module on disk is byte-identical,    *)
(* sha256-checked, before and after). Weaken the quorum to f+1 votes (Quorum ==     *)
(* F+1): two partitions of two nodes each gather a quorum for a different          *)
(* successor, and TLC reports "NoTwoConflictingFinal is violated". The quorum is    *)
(* LOAD-BEARING.                                                                   *)
(*                                                                                *)
(* HONESTY. This models the finality RULE under a total partition, not a transport *)
(* and not a synchronisation protocol. It does NOT model message loss within a      *)
(* partition, re-ordering, asynchrony, view change, leader election, partition      *)
(* healing / merging, membership change, time (NR-19's wall-clock prohibition), the *)
(* HIDE signatures or the commitment comparison of NR-14/NR-16. It is a bounded     *)
(* model (n = 4), not a parametric proof for every f. See formal/tla/README.md.     *)
(********************************************************************************)

EXTENDS Naturals, FiniteSets

(********************************************************************************)
(* The bounded model's parameters. Deliberately tiny so TLC finishes.             *)
(********************************************************************************)

F      == 1                          \* tolerated Byzantine/crash faults
Quorum == 2 * F + 1                  \* 2f+1 = 3: the votes a successor needs to be final
N      == 3 * F + 1                  \* 3f+1 = 4 validators

Nodes      == {"n0", "n1", "n2", "n3"}   \* n = 3f + 1 = 4 validators
Partitions == {1, 2}                     \* two subsets that cannot communicate
Parent     == "P"                        \* the one parent block
Successors == {"s1", "s2"}               \* two DIFFERENT successors of Parent

(********************************************************************************)
(* State.                                                                         *)
(********************************************************************************)

VARIABLES
    partOf,   \* [Nodes -> Partitions]      which partition each node is in
    prop,     \* [Partitions -> Successors] the successor each partition proposes
    voted,    \* SUBSET Nodes               the nodes that cast their one vote
    final     \* SUBSET Successors          the successors that reached a quorum

vars == << partOf, prop, voted, final >>

TypeOK ==
    /\ partOf \in [ Nodes -> Partitions ]
    /\ prop   \in [ Partitions -> Successors ]
    /\ voted  \in SUBSET Nodes
    /\ final  \in SUBSET Successors

(********************************************************************************)
(* A node votes for its own partition's proposal, so a successor is only ever     *)
(* voted for by the nodes of the partition that proposes it -- the nodes of the    *)
(* other partition cannot contribute, because they cannot communicate with it.     *)
(********************************************************************************)

VoteOf(n)    == prop[partOf[n]]
VotersFor(s) == { n \in voted : VoteOf(n) = s }

(********************************************************************************)
(* Init: any partition and any pair of proposals may be chosen; nothing has        *)
(* voted and nothing is final yet. TLC explores every partition and proposal.      *)
(********************************************************************************)

Init ==
    /\ partOf \in [ Nodes -> Partitions ]
    /\ prop   \in [ Partitions -> Successors ]
    /\ voted  = {}
    /\ final  = {}

(********************************************************************************)
(* CastVote - node `n` casts its ONE vote for its partition's proposal.           *)
(********************************************************************************)

CastVote(n) ==
    /\ n \in Nodes
    /\ n \notin voted
    /\ voted' = voted \cup { n }
    /\ UNCHANGED << partOf, prop, final >>

(********************************************************************************)
(* Finalize - a successor s is FINAL once at least 2f+1 nodes voted for it.        *)
(********************************************************************************)

Finalize(s) ==
    /\ s \in Successors
    /\ s \notin final
    /\ Cardinality(VotersFor(s)) >= Quorum      \* the quorum guard (the crux)
    /\ final' = final \cup { s }
    /\ UNCHANGED << partOf, prop, voted >>

Next ==
    \/ ( \E n \in Nodes : CastVote(n) )
    \/ ( \E s \in Successors : Finalize(s) )

Spec == Init /\ [][Next]_vars

(********************************************************************************)
(* Invariants.                                                                    *)
(********************************************************************************)

\* s1 and s2 are different successors of the same parent, so they conflict.
Conflicting(a, b) == a # b

\* NoTwoConflictingFinal: at most one successor of the parent is final. Two
\* conflicting successors cannot both reach a 2f+1 quorum, because two quorums of
\* 2f+1 inside 3f+1 nodes must intersect and a node votes once.
NoTwoConflictingFinal ==
    \A a, b \in final : ~ Conflicting(a, b)

============================================================================
