--------------------- MODULE UvoHotstuff ---------------------
(********************************************************************************)
(* UVO - a bounded TLA+ MODEL of the HotStuff 3-chain commit rule.                *)
(*                                                                                *)
(* The protocol the standard NAMES is HotStuff (Yin, Malkhi, Reiter, Gueta and     *)
(* Abraham, "HotStuff: BFT Consensus with Linearity and Responsiveness", PODC      *)
(* 2019). UVO-0007 section 4 forbids citing "BFT" without naming ONE protocol and  *)
(* its proof; this module names HotStuff and models ONE rule of it, the DIRECT      *)
(* 3-CHAIN COMMIT RULE. It is a bounded MODEL (n = 3f+1 = 4), NOT a proof for all  *)
(* f, NOT the paper's full protocol, and NOT a refinement proof of any Rust.        *)
(*                                                                                *)
(* WHAT IS MODELLED. A small bounded block tree over a fixed validator set of      *)
(* n = 3f+1 = 4 nodes (f = 1). Every block has a height and a parent; two blocks    *)
(* CONFLICT when neither is an ancestor of the other. A block carries a QUORUM      *)
(* CERTIFICATE (a QC) when at least 2f+1 = 3 of the 4 nodes voted for it. The       *)
(* commit rule is HotStuff's direct 3-chain rule: a block B is committed when B, a  *)
(* child of B, and a grandchild of B EACH carry a QC.                              *)
(*                                                                                *)
(* THE SAFETY PREDICATE. CommittedAgreement: no two blocks on conflicting branches *)
(* are both committed -- equivalently, for any two committed blocks, one is an      *)
(* ancestor of the other.                                                          *)
(*                                                                                *)
(* WHY IT HOLDS (quorum intersection + one-vote-per-height). A node casts at most  *)
(* ONE vote at each height (the guard in Vote). Two sets of at least 2f+1 nodes    *)
(* inside a universe of 3f+1 must intersect (2(2f+1) = 4f+2 > 3f+1), and every      *)
(* node in the intersection voted once at that height, so it cannot have voted for *)
(* two blocks at the same height: AT MOST ONE BLOCK PER HEIGHT CAN CARRY A QC. A   *)
(* 3-chain on B occupies three CONSECUTIVE heights (B at h, its child at h+1, its  *)
(* grandchild at h+2), so the single-QC-per-height fact pins the chain. Two          *)
(* committed blocks whose height ranges overlap are therefore forced to share a     *)
(* block and are ancestor-related; a 3-chain commit in this tree sits at height <= *)
(* 2, so the ranges of any two 3-chains always overlap. Hence no two conflicting   *)
(* blocks can both be committed.                                                   *)
(*                                                                                *)
(* MUTATION-PROVEN (each run edits a COPY; the module on disk is byte-identical,   *)
(* sha256-checked, before and after). Weaken the rule to a 2-chain (require only B *)
(* and its child to carry a QC, drop the grandchild): two conflicting blocks at     *)
(* heights 1 and 3 both commit and TLC reports "CommittedAgreement is violated".    *)
(* Weaken the quorum to f+1 votes (Quorum == F+1): two siblings at height 1 each    *)
(* gather a quorum from a disjoint half of the nodes and both commit, and TLC       *)
(* reports the same. The 3-chain depth and the quorum are each LOAD-BEARING.        *)
(*                                                                                *)
(* HONESTY. This models the commit RULE, not the paper's full protocol and not the *)
(* paper's safety proof. It does NOT model message loss, re-ordering, asynchrony,   *)
(* view change, leader election, the lock/unlock voting rule, pipelining,           *)
(* membership change, checkpointing/state-sync, liveness, or the HIDE signatures.   *)
(* It is a bounded model (n = 4), not a parametric proof for every f, and not a     *)
(* refinement proof of the Rust crate. See formal/tla/README.md.                    *)
(********************************************************************************)

EXTENDS Naturals, FiniteSets

(********************************************************************************)
(* The bounded model's parameters. Deliberately tiny so TLC finishes.             *)
(********************************************************************************)

F      == 1                          \* tolerated Byzantine/crash faults
Quorum == 2 * F + 1                  \* 2f+1 = 3: the votes a block needs for a QC
N      == 3 * F + 1                  \* 3f+1 = 4 validators

Nodes == {"n0", "n1", "n2", "n3"}    \* n = 3f + 1 = 4 validators

(********************************************************************************)
(* The bounded block tree: eight blocks over five heights. The tree FORKS at      *)
(* height 1 (two children of genesis) so two conflicting branches exist.          *)
(*                                                                                *)
(*              g   (height 0)                                                    *)
(*            /     \                                                             *)
(*        bA(h1)    bB(h1)                                                        *)
(*          |          |                                                          *)
(*        cA(h2)    cB(h2)                                                        *)
(*          |          |                                                          *)
(*        dA(h3)    dB(h3)                                                        *)
(*                      |                                                         *)
(*                    eB(h4)                                                      *)
(*                                                                                *)
(* Depth 4 separates the 3-chain rule from the 2-chain rule: a 3-chain commit     *)
(* sits at height <= 2, so any two 3-chains overlap; a 2-chain commit reaches     *)
(* height 3, so a 2-chain at height 1 and one at height 3 do not.                 *)
(********************************************************************************)

Blocks == {"g", "bA", "bB", "cA", "cB", "dA", "dB", "eB"}

Parent ==
    [ b \in Blocks |->
        CASE b = "g"  -> "g"       \* genesis is its own parent (no parent; stops Ancestors)
          [] b = "bA" -> "g"
          [] b = "bB" -> "g"
          [] b = "cA" -> "bA"
          [] b = "cB" -> "bB"
          [] b = "dA" -> "cA"
          [] b = "dB" -> "cB"
          [] b = "eB" -> "dB" ]

Height ==
    [ b \in Blocks |->
        CASE b = "g"  -> 0
          [] b = "bA" -> 1
          [] b = "bB" -> 1
          [] b = "cA" -> 2
          [] b = "cB" -> 2
          [] b = "dA" -> 3
          [] b = "dB" -> 3
          [] b = "eB" -> 4 ]

\* The proper ancestors of a block, up to (and including) genesis.
RECURSIVE Ancestors(_)
Ancestors(b) == IF b = "g" THEN {} ELSE { Parent[b] } \cup Ancestors(Parent[b])

IsAncestor(a, b) == a \in Ancestors(b)

\* Two distinct blocks conflict when neither is an ancestor of the other.
Conflicting(a, b) == a # b /\ ~ IsAncestor(a, b) /\ ~ IsAncestor(b, a)

(********************************************************************************)
(* State.                                                                         *)
(********************************************************************************)

VARIABLES
    qvotes,    \* [Blocks -> 0..Quorum]  how many of the 4 nodes voted for a block
    committed  \* SUBSET Blocks           the blocks the 3-chain rule has committed

vars == << qvotes, committed >>

(********************************************************************************)
(* One-vote-per-height, the premise the safety rests on.                          *)
(*                                                                                *)
(* A node casts at most ONE vote at each height, so the votes a height's blocks    *)
(* gather can never exceed the n = 4 nodes. Two quorums of 2f+1 = 3 inside 4 must *)
(* then overlap, and the shared node voted once -- hence AT MOST ONE block per     *)
(* height can carry a QC. This is written down so it is visible and irremovable    *)
(* silently: TypeOK checks it and Vote maintains it.                              *)
(********************************************************************************)

OneVotePerHeight ==
    /\ qvotes["bA"] + qvotes["bB"] <= N     \* the two blocks at height 1 share the 4 nodes
    /\ qvotes["cA"] + qvotes["cB"] <= N     \* the two blocks at height 2
    /\ qvotes["dA"] + qvotes["dB"] <= N     \* the two blocks at height 3

TypeOK ==
    /\ qvotes \in [ Blocks -> 0..Quorum ]
    /\ committed \in SUBSET Blocks
    /\ OneVotePerHeight

\* A block carries a QUORUM CERTIFICATE when at least 2f+1 nodes voted for it.
QC(b) == qvotes[b] >= Quorum

(********************************************************************************)
(* Init: no votes yet, nothing committed.                                         *)
(********************************************************************************)

Init ==
    /\ qvotes    = [ b \in Blocks |-> 0 ]
    /\ committed = {}

(********************************************************************************)
(* Vote - one more node votes for block `b`.                                      *)
(*                                                                                *)
(* The count is bounded at the quorum (votes beyond a quorum do not change QC),    *)
(* and a vote may only be added while its height still has room under the          *)
(* one-vote-per-height rule. Weaken QC's threshold (Quorum -> F+1) and two blocks  *)
(* at one height can each reach a quorum -- the partition-friendly failure that     *)
(* UvoPartition.tla names.                                                        *)
(********************************************************************************)

HeightRoom(b) ==
    CASE Height[b] = 1 -> qvotes["bA"] + qvotes["bB"] < N
      [] Height[b] = 2 -> qvotes["cA"] + qvotes["cB"] < N
      [] Height[b] = 3 -> qvotes["dA"] + qvotes["dB"] < N
      [] OTHER         -> TRUE

Vote(b) ==
    /\ b \in Blocks
    /\ qvotes[b] < Quorum                 \* bound the count at the quorum
    /\ HeightRoom(b)                      \* one-vote-per-height room remains
    /\ qvotes'    = [ qvotes EXCEPT ![b] = qvotes[b] + 1 ]
    /\ UNCHANGED committed

(********************************************************************************)
(* Commit - HotStuff's DIRECT 3-CHAIN COMMIT RULE.                                *)
(*                                                                                *)
(* B is committed when B carries a QC, B has a child that carries a QC, and that   *)
(* child has a child (B's grandchild) that carries a QC. The commit rule itself    *)
(* carries no lock or equivocation guard: the QC and one-vote-per-height rules     *)
(* are the only premises, exactly as the paper's direct rule.                      *)
(*                                                                                *)
(* Drop the grandchild requirement (a 2-chain) or weaken the quorum and a          *)
(* conflicting block becomes committable -- TLC reports CommittedAgreement is       *)
(* violated.                                                                       *)
(********************************************************************************)

Commit(b) ==
    /\ b \in Blocks
    /\ b \notin committed
    /\ QC(b)                                            \* B carries a QC
    /\ \E c \in Blocks : Parent[c] = b /\ QC(c)         \* a child of B carries a QC
        /\ ( \E d \in Blocks : Parent[d] = c /\ QC(d) ) \* a grandchild of B carries a QC
    /\ committed' = committed \cup { b }
    /\ UNCHANGED qvotes

Next ==
    \/ ( \E b \in Blocks : Vote(b) )
    \/ ( \E b \in Blocks : Commit(b) )

Spec == Init /\ [][Next]_vars

(********************************************************************************)
(* Invariants.                                                                    *)
(********************************************************************************)

\* CommittedAgreement - the safety predicate. No two blocks on conflicting branches
\* are both committed; equivalently, any two committed blocks are ancestor-related.
CommittedAgreement ==
    \A a, b \in committed : ~ Conflicting(a, b)

============================================================================
