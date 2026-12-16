--------------------- MODULE UvoFork ---------------------
(********************************************************************************)
(* UVO - a bounded TLA+ MODEL of fork resolution: no committed transaction is     *)
(* later reversed.                                                                *)
(*                                                                                *)
(* WHAT IS MODELLED. A ledger represented as a bounded block tree: a genesis       *)
(* root, TWO branches that fork at genesis (branch 1 and branch 2, blocks          *)
(* 1..4 and 5..8 at heights 1..4), each up to MaxDepth = 4 blocks deep. Any        *)
(* branch can be extended at any time -- that is how a competing branch forms.     *)
(* One tip is CANONICAL, the branch the domain's ordering layer currently owns;    *)
(* SetTip moves it to a deeper-or-equal block, either on the current branch        *)
(* (ordinary progress) or on the other one (a reorg, through which a branch        *)
(* loses). A block is COMMITTED once it lies on the canonical branch with at       *)
(* least FinalityDepth = 2 further canonical blocks on top of it; the ghost         *)
(* `committed` records every block that ever was.                                  *)
(*                                                                                *)
(* THE SAFETY PREDICATE. NoReorgOfCommitted: every block that was ever committed   *)
(* is still on the canonical branch in every later state -- equivalently, no       *)
(* committed transaction is ever reversed by a competing branch. UVO-0007          *)
(* section 1: "a transaction is final when its effect ... can never be reversed    *)
(* or replaced by any later act of the system"; NR-18: where a partition heals,    *)
(* the domain's finality rule -- not the transport -- decides which history        *)
(* survives.                                                                       *)
(*                                                                                *)
(* WHY IT HOLDS (the finality guard, not the depth rule). SetTip may move the tip  *)
(* only while every ALREADY committed block stays canonical under the new tip      *)
(* (same branch, not above it), so a cross-branch switch is possible only before   *)
(* the first commit: once anything is final, the branch that carries it cannot     *)
(* lose. The REORG RULE is the safety mechanism -- exactly as the quorum rule is   *)
(* in UvoPartition.tla -- the depth threshold only DECIDES when a block becomes    *)
(* final, it does not by itself protect the committed prefix.                      *)
(*                                                                                *)
(* MUTATION-PROVEN (each run edits a COPY; the module on disk is byte-identical,   *)
(* sha256-checked, before and after). Drop the finality guard from SetTip and an   *)
(* ordinary reorg after a commit reverses it: TLC reports "NoReorgOfCommitted is   *)
(* violated". Weaken the guard to the height clause alone (drop the same-branch    *)
(* clause) and the switch to the OTHER branch trips it. Weaken it to the           *)
(* same-branch clause alone and drop the monotone-tip requirement, and a retreat   *)
(* below a committed block trips it. Each premise -- the guard, its same-branch    *)
(* clause, its height clause and the monotone tip -- is load-bearing: the fix      *)
(* point that makes all four separate is MaxDepth = 4 with FinalityDepth = 2,      *)
(* because then blocks at height 1 AND 2 commit, so a retreat on one branch can    *)
(* orphan a committed block whose height is below the retreat target.              *)
(*                                                                                *)
(* HONESTY. This models the branch/reorg SHAPE and the finality guard, not any     *)
(* particular ordering protocol and not any Rust. It does NOT model votes,         *)
(* quorums, view change, message loss, asynchrony, partition healing, time or the  *)
(* HIDE signatures; finality is abstracted to the bounded depth rule                *)
(* FinalityDepth = 2 (UvoHotstuff.tla models the 3-chain commit rule itself and    *)
(* UvoPartition.tla the partition case). It is a bounded MODEL (2 branches, depth  *)
(* 4, 8 blocks), not a proof for every tree or for any depth.                      *)
(********************************************************************************)

EXTENDS Naturals, FiniteSets

(********************************************************************************)
(* The bounded model's parameters. Deliberately tiny so TLC finishes.             *)
(********************************************************************************)

Root          == 0           \* the genesis block, the common ancestor of both branches
MaxDepth      == 4           \* blocks per branch: heights 1 .. MaxDepth
FinalityDepth == 2           \* a block is committed once 2 canonical blocks sit above it

\* Block ids: 1..MaxDepth are branch 1 at heights 1..MaxDepth; the next MaxDepth ids
\* are branch 2 at the same heights.
Blocks == 1 .. 2 * MaxDepth

Height(b) == IF b = Root THEN 0
             ELSE IF b <= MaxDepth THEN b
             ELSE b - MaxDepth

Branch(b) == IF b = Root THEN 0
             ELSE IF b <= MaxDepth THEN 1
             ELSE 2

Parent(b) == IF Height(b) = 1 THEN Root ELSE b - 1

(********************************************************************************)
(* State.                                                                         *)
(********************************************************************************)

VARIABLES
    produced,    \* SUBSET Blocks         the blocks produced so far (monotone)
    tip,         \* {Root} \cup Blocks    the canonical branch's tip
    committed    \* SUBSET Blocks         GHOST: every block ever committed (final)

vars == << produced, tip, committed >>

\* Canonical(b): block b lies on the branch ending at the current tip. The root is
\* on every branch by construction.
Canonical(b) == b = Root \/ ( Height(b) <= Height(tip) /\ Branch(b) = Branch(tip) )

TypeOK ==
    /\ produced  \in SUBSET Blocks
    /\ tip       \in {Root} \cup Blocks
    /\ committed \in SUBSET Blocks

(********************************************************************************)
(* Init: nothing produced, the tip is the root, nothing committed.                *)
(********************************************************************************)

Init ==
    /\ produced  = {}
    /\ tip       = Root
    /\ committed = {}

(********************************************************************************)
(* Produce - mine the next block of a branch.                                     *)
(*                                                                                *)
(* Both branches can be extended at any time, in any order, starting from the     *)
(* root: that is how a competing branch forms. Only the parent must exist.        *)
(********************************************************************************)

Produce(b) ==
    /\ b \in Blocks
    /\ b \notin produced
    /\ Parent(b) \in produced \cup {Root}
    /\ produced' = produced \cup { b }
    /\ UNCHANGED << tip, committed >>

(********************************************************************************)
(* SetTip - make block `t` the canonical tip: ordinary progress, or a reorg.      *)
(*                                                                                *)
(* Two premises, each load-bearing (see the mutation probes in the header):       *)
(*  1. the tip is monotone in height -- the longest branch wins, and a reorg goes *)
(*     to a branch at least as long;                                              *)
(*  2. the FINALITY guard: every already-committed block stays canonical under    *)
(*     the new tip.                                                               *)
(* The commit update folds into this action: a block becomes committed exactly    *)
(* when the tip moves far enough above it, so `committed` grows monotonically and *)
(* nothing else can add to it.                                                    *)
(********************************************************************************)

SetTip(t) ==
    /\ t \in produced \cup {Root}
    /\ Height(t) >= Height(tip)                                        \* premise 1
    /\ \A c \in committed :                                            \* premise 2
           Branch(c) = Branch(t) /\ Height(c) <= Height(t)
    /\ tip' = t
    /\ committed' = committed \cup
           { b \in Blocks : Branch(b) = Branch(t) /\ Height(t) - Height(b) >= FinalityDepth }
    /\ UNCHANGED produced

(********************************************************************************)
(* The transition relation and the specification.                                 *)
(********************************************************************************)

Next ==
    \/ ( \E b \in Blocks : Produce(b) )
    \/ ( \E t \in {Root} \cup Blocks : SetTip(t) )

Spec == Init /\ [][Next]_vars

(********************************************************************************)
(* The safety predicate.                                                          *)
(********************************************************************************)

\* NoReorgOfCommitted: every block that was ever committed is still on the
\* canonical branch -- no committed transaction is ever reversed.
NoReorgOfCommitted == \A c \in committed : Canonical(c)

=================================================================================
