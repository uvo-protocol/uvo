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

`scripts/verify.mjs` runs fifteen steps **without** `--with-site` (the count grew
by one on 2026-12-16, when the crate-count prose gate was added), so neither of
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

## 7. The two new crates WERE not in the mutation scope: what measuring them cost, and the guard

`.cargo/mutants.toml` is a **curated** list: "only crates whose survivors have been
killed are listed here". Neither new crate was in it, so the repository-wide 100 %
score did **not** cover them, and no gate said so - a curated scope silently omits
new code. They are IN the scope now, and the full-scope record moved from
**1150 mutants over 18 files** to **1462 over 26** (1150 + 73 `uvo-hotstuff` + 239
`uvo-transport`, with the two crates' exclusions applied). `check-mutant-scope.mjs`
refuses a crate that is neither examined nor explicitly excused, and its negative
arm was proved on the real config: 0 findings on the scope as it now stands, and
exactly one naming `uvo-hotstuff` when that crate's line is removed from the text.
Measured before the widening with `cargo mutants --no-config --timeout 120 -j 4`
inside each crate:

| crate | mutants measured | in the gate's scope then | now |
|---|---|---|---|
| `crates/uvo-hotstuff` | 75 | no | yes (73) |
| `crates/uvo-transport` | 264 (all modules) | no | yes (239, library only) |

The first sweep over `crates/uvo-hotstuff` (four tests then) reported **42 caught,
20 survivors, 13 unviable**, and nine of the survivors sat inside
`ChainStore::deepest_chain_root` - the function that decides which 3-chain
commits. Six tests were added for exactly those behaviours (the certificate size
and the quorum boundary, the index-to-voter mapping, the store's accessors, the
rule that an uncertified block is not committed by certified descendants, the
digest tie-break between two 3-chains at the same heights, and height beating
digest across three 3-chains). Re-measured inside the gate: **60 caught, 13
unviable over the 73 mutants the scope generates**, and the other two are
excluded with an argument written in the config: `>` weakened to `>=` in
`ChainStore::deepest_chain_root` is provably equivalent, because a candidate the
`>=` accepts at the SAME height is already decided by the `||` tie-break, and the
map is a `BTreeMap` walked in ascending digest order, so the fold ends on the
greatest digest among the greatest height either way. The `>` mutants that DO
change the winner (`==`, `<`) are caught by
`the_commit_rule_prefers_the_greater_height`.

`crates/uvo-transport` measured **243 mutants** over its seven library modules
(with its `src/bin/net-refusals.rs` out of the scope on purpose, as above). The
first sweep reported **73 caught, 131 survivors, 36 unviable** - most of them in
the canonical-frame scanner and in the wire types' encoders, which the refusal
tests never read back. `crates/uvo-transport/tests/surface.rs` (23 tests) closes
them: every wire type's round trip through the canonical codec, the hex/Display/
Debug forms, every directory and peer accessor, `Refusal::row` and its message
for all eleven rows, `Bound::name`, the peer surface before and after a handshake,
`agrees_on`, and - the part that found the defect below - every scanner bound
measured AT the bound. The crate now reports **203 caught, 0 survivors, 36
unviable over the 239 mutants the scope generates** from its seven library
modules, with four of the config's `exclude_re` entries applying to them; each
exclusion carries its equivalence argument in `.cargo/mutants.toml`, and the two
that had been written for the bignum READ offset were REMOVED once the new test
was shown to observe that offset: the argument had been "the byte bound refuses
the bignum before any payload offset could be observed", which is true of the
PAYLOAD offset and false of the READ offset, and `a_bignum_head_is_read_in_every_
length_width` asserts `R4NotCanonical { offset: 2 }` for the truncated `c2 58`.
A hand-applied mutation of both forms made exactly that test fail.

### The measurement found a real defect, not only missing tests

Writing the boundary tests found a defect in the frame scanner: `scan_item`
bounded an ARRAY's item count by `MAX_FRAME_ITEMS` but a **MAP's pair count was
not bounded at all**, although the comment beside it said "bounded by MAX_ITEMS".
A frame declaring more pairs than the bound was therefore refused as **R-4**
once the codec rejected it, not as the **R-6** (resource bound) that NR-11
requires. The bound is now enforced where the comment always claimed it was, and
`crates/uvo-transport/tests/surface.rs` measures the bound AT the bound: a map
declaring exactly `MAX_ITEMS` pairs is merely truncated, one more is R-6 naming
`Bound::Items`.
