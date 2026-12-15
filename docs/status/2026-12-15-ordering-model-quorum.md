# The ordering model states quorum-intersection safety (2026-12-15)

**What this records.** The previous round left the ordering model
(`formal/tla/UvoOrdering.tla`) stating only the *equivocation refusal*: an
equivocating leader lets no node decide. Its own README said so and named the
gap -- it did **not** model **quorum intersection**, the property that makes the
refusal a *safety* result rather than a detection. This round closes that gap and
makes the prototype's own guard permanently checkable.

It is a **step inside WP-7** (`docs/status/2026-12-11-uvo-final-build/WP-programmes.md`),
which stays **open and owner-gated**: WP-7's condition is a *named consensus
protocol with its proof*, plus authenticated transport, discovery, synchronisation
and partition protection, and the owner funds it (`GD-0012` commits to no
programme). Nothing here names a protocol, builds a transport or deploys anything.

## 1. The model now has two layers, checked separately

`formal/tla/UvoOrdering.tla` over `n = 3f + 1 = 4` nodes, `f = 1`, quorum
`2f + 1 = 3`:

- **Layer 1 -- the quorum (the fundamental safety).** A vote phase: each node
  votes for exactly one value (its commitment), and a value is **committed** when
  a set of at least `2f + 1` nodes voted for *that* value. The predicate is
  **`QuorumAgreement`**: no two **distinct** values are both committed. It holds
  because of **quorum intersection** -- two sets of size `>= 2f + 1` inside a
  universe of `3f + 1` cannot be disjoint (`2(2f + 1) = 4f + 2 > 3f + 1`), and a
  node votes at most once, so the shared node cannot have voted for both.
- **Layer 2 -- the equivocation refusal (the prototype's extra check).** `Conclude`
  records the round's decision and is enabled only while every node was sent the
  same commitment, implying `Agreement` and `NoSplitView`.

The layers are separable, and that is the point: removing the equivocation guard
still trips `Agreement`, while weakening the quorum threshold trips
`QuorumAgreement` -- evidence that it is the **quorum rule**, not the refusal,
that makes a split decision impossible.

## 2. The gate run (MEASURED)

```
node scripts/check-formal.mjs
check-formal: UvoTransition: config lists all 13 expected invariants.
  16519 states generated, 1620 distinct states found, 0 states left on queue.   depth 4
check-formal: UvoOrdering: config lists all 4 expected invariants.
   3885 states generated,  648 distinct states found, 0 states left on queue.   depth 10
check-formal: PASS - 2 model(s) checked cleanly.
```

`UvoOrdering` grew from 2 predicates / 36 distinct states to **4 predicates
(`TypeOK`, `Agreement`, `NoSplitView`, `QuorumAgreement`) / 648 distinct states**.

## 3. Mutation evidence (each guard is load-bearing)

| Mutation | Guard removed / weakened | TLC reports |
|---|---|---|
| `Commit.quorum->1` | `Cardinality(VotersFor(v)) >= Quorum` -> `>= 1` | `Invariant QuorumAgreement is violated.` |
| `Commit.quorum->f+1` | the same guard -> `>= F + 1` | `Invariant QuorumAgreement is violated.` |
| `Ordering.equivocation` | `NoEquivocation` in `Conclude` -> `TRUE` | `Invariant Agreement is violated.` |

The durable record is `formal/invariants/invariants.md`; the runs used a scratch
harness that edits temp copies, so no repository module was ever mutated (the
model's sha256 was unchanged before and after).

## 4. The prototype's guard is now proved load-bearing, permanently

`scripts/check-net-guard.mjs` closes the other half of WP-7's Done-means: "a peer
that refuses a split view and an equivocating leader, **with a test that fails when
the equivocation guard is removed**".

The gate reads `crates/uvo-net/src/sim.rs`, asserts the split-view guard
(`if votes.len() > 1 {` in `run_view`) occurs **exactly once**, mutates it to
`if false {`, runs
`cargo test -p uvo-net --test ordering an_equivocating_leader_is_detected_as_a_split_view`,
**requires that run to FAIL**, restores the file byte-for-byte and verifies the
restore by sha256, then requires the restored run to PASS. It has a `--self-test`
with eight fixtures (guard-absent, guard-twice, survivor, corrupt-restore,
restored-run-fails, command-did-not-start, ...) and a population floor, so the gate
cannot be vacuous. Observed: mutated run **FAILED (exit 101)**, restore sha256
matched, restored run **PASSED**.

It is a step of `scripts/verify.mjs` (`net-guard`), so the local Definition of Done
covers it. **It is deliberately not a CI job of its own**: the CI `mutation` job
already runs `cargo mutants` over the whole workspace, which includes
`crates/uvo-net`, so the same guard removal is caught there; this gate is the fast,
targeted, re-runnable form of the same claim.

## 5. What this round does NOT do

Stated plainly, because the opposite is the usual overclaim:

- **WP-7 stays open.** No consensus protocol is named, no proof of one is carried,
  and there is no transport, discovery, peer authentication, synchronisation or
  partition protection. The model and the gate strengthen the *evidence for the
  shape*; they do not build the network. WP-7 remains owner-funded.
- **The model is bounded, not parametric.** TLC checks the reachable states of the
  **4-node** abstraction; there is no induction or refinement proof for all `f`, and
  none that the Rust refines the model.
- **Unchanged omissions** (as the prototype's own docs state): message loss,
  re-ordering, asynchrony, partition, DDoS, membership change,
  checkpointing/state-sync, and the HIDE envelope signatures. Equivocation is
  over-approximated, which is conservative for safety.
- **No level moves.** `governance/LEVELS.md` level 7 still needs a third-party
  audit and hardware keys; a bounded model is not a proof.

## 6. Files

| File | Change |
|---|---|
| `formal/tla/UvoOrdering.tla`, `UvoOrdering.cfg` | the vote/quorum layer and `QuorumAgreement` |
| `scripts/check-formal.mjs` | `UvoOrdering` now requires the four invariants |
| `scripts/check-net-guard.mjs` | the new mutate-run-restore gate (self-testing) |
| `scripts/verify.mjs` | the `net-guard` step |
| `formal/tla/README.md`, `formal/invariants/invariants.md`, `docs/status/2026-12-11-uvo-final-build/formal-coverage.md` | the model's coverage, predicates and mutation evidence |
| `docs/limitations.md`, `spec/consensus/network.md`, `spec/consensus/finality.md` | the honest statement that the ordering shape is model-checked, and what that is not |
