# The network layer of WP-7: HotStuff named, a conforming-peer foundation, and two models (2026-12-15)

**What this records.** WP-7's condition is "one **named** consensus protocol with its
proof, plus authenticated transport, discovery, synchronisation and partition
protection" (`docs/status/2026-12-11-uvo-final-build/WP-programmes.md`). The owner
named the protocol and ticked the slices. This round delivers the protocol NAME with
a proof surface, and a foundation for the transport half. **WP-7 stays open**: no
network is deployed, nothing is operated and nothing is issued.

## 1. The protocol is named: HotStuff

`GD-0019` (record `docs/decisions/0019-hotstuff.md`) names **HotStuff** for the
network layer: a leader proposes a block, a **quorum certificate** is a `2f + 1` of
`3f + 1` votes for one block, and a block is **committed** by the **direct 3-chain**
rule (the block, its child and its grandchild each carry a QC). The fault threshold
is `f = floor((n - 1) / 3)`, i.e. `n >= 3f + 1`. The protocol's proof is the
**paper's** — Maofan Yin, Dahlia Malkhi, Michael K. Reiter, Guy Golan Gueta, Ittai
Abraham, "HotStuff: BFT Consensus with Linearity and Responsiveness", PODC 2019,
doi:10.1145/3293611.3331591 — and what is machine-checked **here** is a **bounded
model** of the commit rule, not that proof and not a refinement of the Rust. The name
is not the proof.

This is the first time UVO names a protocol, which UVO-0007 §4 requires before any
consensus claim ("name one protocol and its proof, never 'BFT' generically").

## 2. What was built

| Artefact | What it is | Verified by |
|---|---|---|
| `crates/uvo-transport` | a **conforming-peer foundation**: peer authentication (NR-1..NR-8), canonical framing (NR-9..NR-12), synchronisation (NR-13..NR-16), a **static** peer list, and the typed refusals **R-1..R-11** — one test named for each row | `cargo test -p uvo-transport`; `node conformance/harness/run.mjs` |
| `crates/uvo-hotstuff` | a deterministic, in-process model of HotStuff's **direct 3-chain commit rule** over a fixed validator set `n = 3f + 1` | `cargo test -p uvo-hotstuff` |
| `formal/tla/UvoHotstuff.tla` | a bounded TLA+ model of the 3-chain commit rule; `CommittedAgreement` (no two conflicting blocks committed) | `node scripts/check-formal.mjs` |
| `formal/tla/UvoPartition.tla` | a bounded model of NR-17..NR-19; `NoTwoConflictingFinal` (two conflicting successors of one parent cannot both be final — closed by the quorum rule, not the transport) | `node scripts/check-formal.mjs` |
| `scripts/check-net-guard.mjs` | (previous round) proves the prototype's equivocation guard is load-bearing | `node scripts/verify.mjs` step `net-guard` |

The refusal taxonomy is the WP-7 Done-means: every row of UVO-0008 §3 is refused
with a typed refusal and pinned by a test named for the row — R-1 (unauthenticated
peer), R-2 (one half of the hybrid suite), R-3 (replayed challenge), R-4 (not
canonical), R-5 (a codec refusal), R-6 (a resource bound), R-7 (a multi-value
frame), R-8 (a replayed transaction), R-9 (a snapshot commitment mismatch), R-10
(a foreign domain), R-11 (an identity root mismatch).

## 3. The gate runs (MEASURED)

`node scripts/check-formal.mjs` checks **four** models:

```
check-formal: UvoTransition: PASS - TLC found no error; 1620 distinct states.
check-formal: UvoOrdering:   PASS - TLC found no error;  648 distinct states.
check-formal: UvoHotstuff:   PASS - TLC found no error; 44560 distinct states.
check-formal: UvoPartition:  PASS - TLC found no error;  1236 distinct states.
check-formal: PASS - 4 model(s) checked cleanly.
```

Every new guard is mutation-proven: dropping the 3-chain requirement, or weakening
the quorum to `f + 1`, makes TLC report `CommittedAgreement` (HotStuff) or
`NoTwoConflictingFinal` (partition) violated; the repo `.tla` files are unchanged
(the harness edits temp copies only).

## 4. What this round does NOT do

Stated plainly, because WP-7's whole point is that nothing is deployed:

- **No network, no deployment, no operated validator set.** `crates/uvo-transport`
  binds **no socket outside its tests**; the HotStuff model is in-process.
- **Not the paper's full protocol.** Only the direct 3-chain **commit rule** is
  modelled: no pipelining, no view change/leader election, no responsiveness, no
  liveness argument, no message loss or asynchrony.
- **Not a proof for all `f`, and not a refinement of the Rust.** Both new models are
  bounded (`n = 4`), and nothing shows the Rust refines them.
- **Discovery is a static peer list only.** DHT and open discovery are not built
  (their Sybil/eclipse surface is a reason, not an oversight).
- **Partition protection is a model, not a mechanism on the wire.**
- **The registry is unchanged**: `spec/registry.json` keeps UVO-0008 at `not built`
  and UVO-0007 at `partial` (local single-writer finality IS built, GD-0012/GD-0013;
  lowering it would understate what exists). No token claims more than the code.

## 5. Files

See the round's commits. The decision is `docs/decisions/0019-hotstuff.md` +
`GD-0019` in `governance/DECISIONS.md`; the models are `formal/tla/Uvo*.tla`; the
peer is `crates/uvo-transport/**`; the protocol model is `crates/uvo-hotstuff/**`;
the honest statements are `docs/limitations.md` (and its site mirror),
`spec/consensus/{network.md,finality.md}` and `WP-programmes.md`.

## 6. Two CI-only gates this slice had to satisfy, and one of them was already red

`scripts/verify.mjs` runs fourteen steps **without** `--with-site`, so neither of
the two gates below can fail locally on the default command. Both fail on CI, and
the second one was caused by this slice:

1. **`check-site-numbers.mjs` - pre-existing red, not caused here.** The guard
  requires the RENDERED limitations page to carry the measurement date in
  `docs/mutation-latest.json`. The record was re-dated **2026-12-15** by
  `ef4157a`, and neither `docs/limitations.md` nor its site mirror carried that
  date, so `CI` was red on `19eac16` and `5f67abb` **before** this round. Fixed
  by stating the date in the mutation bullet of both files; re-proved by running
  `node scripts/verify.mjs --with-site`'s two steps (site build exit 0, then
  `check-site-numbers: PASS - ... (measured 2026-12-15)`).
2. **`Generated site pages are current` - caused by this slice, and correctly.**
  `site/scripts/gen-status.mjs` regenerates `invariants-status.mdx` and
  `conformance-results.mdx`, and CI diffs the regenerated pages against the
  committed ones. Registering the conforming peer as an eighth implementation
  changed that page for real (`| Implementations | 7 |` to `8`, plus a
  `uvo-transport` row). Regenerated with
  `UVO_CLI_BIN=target/debug/uvo.exe node site/scripts/gen-status.mjs`.

The lesson is the shape of the miss, not the two fixes: a gate that CI runs and
the default verifier does not is a gate nobody runs until a push. The fix is to
run `node scripts/verify.mjs --with-site` (and `--with-mutation` when the scope
moved) before pushing a slice that touches the site mirror or the conformance
roster.

## 7. The two new crates are NOT in the mutation scope, and what measuring that cost

`.cargo/mutants.toml` is a **curated** list: "only crates whose survivors have been
killed are listed here". Neither new crate is in it, so the repository-wide 100 %
score does **not** cover them, and no gate said so. Measured directly with
`cargo mutants --no-config --timeout 120 -j 4` inside each crate:

| crate | mutants | in the gate's scope |
|---|---|---|
| `crates/uvo-hotstuff` | 75 | no |
| `crates/uvo-transport` | 264 | no |

The first sweep over `crates/uvo-hotstuff` (four tests then) reported **42 caught,
20 survivors, 13 unviable**, and nine of the survivors sat inside
`ChainStore::deepest_chain_root` - the function that decides which 3-chain
commits. Six tests were added for exactly those behaviours (the certificate size
and the quorum boundary, the index-to-voter mapping, the store's accessors, the
rule that an uncertified block is not committed by certified descendants, the
digest tie-break between two 3-chains at the same heights, and height beating
digest across three 3-chains). Re-measured: **60 caught, 2 survivors, 13
unviable**, and both survivors are `>` weakened to `>=`, which are provably
equivalent here (the compared digests are always distinct, and equal heights are
already decided by the `||` tie-break over a `BTreeMap` walked in ascending order).

`crates/uvo-transport`'s 264 mutants are **not measured yet** - that is the
remaining measurement, and it is the honest state of the coverage claim: the
repository's mutation gate is green over its own scope and says nothing about
these two crates until they are added to it.
