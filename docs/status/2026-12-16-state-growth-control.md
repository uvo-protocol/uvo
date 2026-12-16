# 2026-12-16 — State-growth control: commitment-preserving compaction (audit idea 9)

- **Status:** implemented and verified (`cargo test -p uvo-state -p uvo-storage` green: 34 + 30 tests).
- **Scope of the change:** additive and opt-in. New module `crates/uvo-state/src/compaction.rs`
  (+ re-exports in `src/lib.rs`), new segment in `crates/uvo-storage/src/lib.rs`, two new
  integration test files, one dev-dependency block. **No existing signature, refusal or
  commitment changed**; nothing calls the new API by default.
- **Audit entry:** `docs/status/2026-12-15-protocol-audit-and-gaps.md` §8 idea 9 ("State-growth
  control … CODEABLE-NOW"), §3 item 10 (unbounded tombstones + applied set).

## 1. The design, in ten lines

1. A **`CompactedState`** is a state whose spent tombstones are reduced to the only facts every
   query `uvo_execution::apply` still reads about them, and whose applied set keeps every id the
   plan does not drop.
2. A **`SpentFacts { domain, owner }`** per spent object: `domain: None` means "the state's own
   domain" (true for every engine-written object; `Some(d)` preserves a foreign-domain object,
   whose consumption the engine refuses `DomainMismatch` *before* `DoubleSpend`); `owner` is read
   by `apply_lock`, which does not consult spentness.
3. The **live part** (unspent objects, assets, identities, mandates, `mandate_spent`,
   `revoked_mandates`, locks, loans, attestations, `seq`, `domain`) is carried **verbatim** —
   locks and loans may name spent object ids, so reducing them would change refusals.
4. A **`CompactPlan`** carries the applied ids the caller has *proven droppable*: spend-like
   transactions whose replay the tombstone mechanism refuses. This crate cannot prove it (it holds
   no transaction bodies); the storage layer's `plan_from_log` does, from the store's own log, and
   is fail-closed: anything it cannot prove is kept.
5. A **`SnapshotAnchor`** pins the pair: `source` (SHA-256 of the pre-compaction state), `compacted`
   (SHA-256 of the compacted encoding), `applied_root` (a domain-separated digest over the *full*
   applied set), `domain` and `seq` as recorded metadata, and three counts (`spent_count`,
   `applied_total`, `applied_kept`) — every one of them is re-derived and checked by
   `verify_source`.
6. **`materialise()`** rebuilds a `State` the engine can run on: tombstones get faithful `id`,
   `domain`, `owner`, `state = Spent`; `asset`, `amount`, `created_by` are the canonical zero and
   `index` is `0`, because **no engine path reads them for a spent object** (the census below).
7. The materialised state is **decision-equivalent, not byte-equal**: its commitment is not
   `source`, and it must not be re-committed as if it were the original state. `verify_source`
   is the check that binds a snapshot to the state it was taken from, given that state and the plan.
8. **`Store::save_snapshot`** writes `snapshot.cbor` + `snapshot.anchor`, each atomically, refusing
   to store a pair that does not already verify; **`Store::load_snapshot`** re-verifies the pair
   against the anchor and refuses a mismatch with the two commitments named.
9. No threads, no timers, no I/O in `uvo-state`; no new library dependency (`uvo-execution`,
   `uvo-transaction`, `uvo-value` are dev-dependencies, all already in `Cargo.lock` and the
   workspace).
10. Anything that cannot be done within the frozen semantics is listed as a **PROPOSAL** in §8,
    not implemented.

## 2. The query census (why these fields and no others)

Every read site in `crates/uvo-execution/src/lib.rs` that touches a possibly-spent object:

| Site | Facts read, in guard order |
|---|---|
| `apply_transfer`, `resolve_leg` (exchange), `encumbrance_prelude` (lease/pledge), `apply_lend`, `resolve_destroyable` (burn/consume/redeem) | presence → `domain` → `state` (`ObjectNotFound` → `DomainMismatch` → `DoubleSpend`) |
| `apply_lock` | presence → **`owner`** (no spentness check: a spent object can be locked) |
| `apply_unlock` | presence → the object's `lock` field, only to clear it; a materialised tombstone (`lock = None`) converges with the original |
| `balance_of`, `total_supply` | `owner`, `asset`, `state` — but only `Unspent` objects contribute |
| `discharge_repaid_loans` | only inputs of the transaction under application, validated `Unspent` before this point |
| `asset`, `amount`, `created_by`, `index` of a **spent** object | **read by no path** (the guard order returns at `DoubleSpend` before any of them matters) |

## 3. The mechanisms that preserve each invariant after compaction

| Invariant / property | Mechanism after compaction | Test |
|---|---|---|
| **INV-02** — a spent object cannot be spent again | the per-object tombstone fact in `spent` (presence, domain, owner) → `DoubleSpend` | `inv02_a_respend_of_a_spent_object_is_refused_by_the_tombstone_after_compaction` |
| **INV-12** — a replayed transaction is refused | kept id → `Replay`; a *dropped spend-like* id → the tombstone refuses the replay (`DoubleSpend` on the first input, before any mutation) | `inv12_a_replay_is_refused_as_replay_after_compaction`, `a_dropped_spend_like_id_is_still_refused_by_the_tombstone` |
| INV-10 / INV-20 — domain gates | the `domain` stored per tombstone (foreign-domain tombstones keep `Some(d)`) | battery: `spend_the_foreign_domain_tombstone` |
| INV-13 — locks respected | locks verbatim; `apply_lock`'s owner read; unlock convergence | battery: `lock_the_tombstone`, `unlock_over_the_tombstone`, `unlocking_a_lock_over_a_tombstone_answers_identically` |
| INV-06 — atomicity | untouched: `apply` still builds on a clone | `inv12_…` asserts the refused replay left the state byte-identical |
| INV-05 / INV-15 — determinism + canonical encoding | `from_state` is pure; the encoding is canonical CBOR with `State`'s key numbers + `spent` at 13 | `compaction_is_a_pure_function_of_the_state_and_plan`, `the_compacted_state_round_trips_every_field` |
| the pre-compaction commitment remains verifiable | `SnapshotAnchor::source` pins it; `verify_source(state, plan)` recomputes the whole anchor from the state and refuses any disagreement with `SourceMismatch` / `DomainMismatch` / `CompactedMismatch` / `AppliedRootMismatch` / `CountMismatch` (domain, seq, both digests, the applied root and all three counts are checked, so no field of the anchor is decorative) | `the_anchor_verifies_before_and_after_compaction`, `anchor_verification_names_a_root_mismatch_and_a_count_mismatch`, storage: `a_snapshot_round_trips_and_verifies_before_and_after_storage` |
| tamper-evidence of the stored form | `load_snapshot` re-derives `compacted` and refuses a mismatch | `a_tampered_compacted_form_is_refused_naming_the_commitments` (raw byte flip) |
| a lying pair is never stored | `save_snapshot` verifies before writing | `a_lying_pair_is_refused_at_write_time` |
| the equivalence is exact, not approximate | the acceptance battery (all 16 instruction families, accepted and refused spellings): identical verdicts, codes and detail strings; on acceptance, byte-identical compacted next states | `the_compacted_state_answers_every_battery_query_identically` (40 transactions), `the_delegation_path_answers_identically` |

**The one deliberate difference, stated precisely:** on the original state a replay of a *dropped*
spend-like id is refused as `Replay`; on the compacted state it is refused as `DoubleSpend`, because
the condition `Replay` describes (`T.id() ∈ applied`) no longer holds there. The property INV-12
states — the transaction is refused and can never be applied twice — holds under both mechanisms,
and the test asserts both spellings side by side. The refusal *code* for a **kept** id is unchanged.

## 4. Files

| Path | What |
|---|---|
| `crates/uvo-state/src/compaction.rs` | **NEW** (mutation scope: add to `.cargo/mutants.toml`) — `SpentFacts`, `CompactPlan`, `CompactedState`, `SnapshotAnchor`, `AnchorError`, `Snapshot` + 16 unit tests |
| `crates/uvo-state/src/lib.rs` | `pub mod compaction;` + re-exports (file already in the mutation scope) |
| `crates/uvo-state/Cargo.toml` | dev-dependencies `uvo-execution`, `uvo-transaction` (both already in `Cargo.lock`) |
| `crates/uvo-state/tests/compaction.rs` | **NEW** — the engine-level bath: round trip, the two negative tests, determinism, sizes, anchors |
| `crates/uvo-storage/src/lib.rs` | `save_snapshot` / `load_snapshot` / `compact_plan`, `plan_from_log`, `spends_objects`, `StorageError::Snapshot` (file already in the mutation scope) |
| `crates/uvo-storage/Cargo.toml` | dev-dependency `uvo-value` (already in `Cargo.lock`) |
| `crates/uvo-storage/tests/snapshot.rs` | **NEW** — store round trip, anchor re-verification, tamper, incomplete pair, lying pair |

## 5. Measurements (MEASURED on this machine, deterministic integers)

Per-tombstone cost of states that differ only in the number of spent tombstones
(`the_compacted_tombstone_size_is_measured_and_fixed`):

| Form | bytes per spent tombstone |
|---|---|
| full `ValueObject` + map key (today) | 222 |
| compacted `SpentFacts` + map key | **72** (3.1× smaller) |

Engine-built transfer chain, each step spending the previous object (`the_growth_chain_is_bounded_by_compaction`;
the fixture seeds one object by an `Issue` transaction, then runs N transfers — the exact numbers are asserted):

| Chain | raw state | compacted, applied kept | compacted, transfer ids dropped | tombstones |
|---|---|---|---|---|
| N = 100 | 26 281 B | 11 283 B | 7 882 B | 100 |
| N = 1 000 | 256 684 B | 106 686 B | 72 684 B | 1 000 |

| Per transfer | raw | compacted keep | compacted drop |
|---|---|---|---|
| bytes | 256 | 106 | **72** (3.6× less growth) |

The raw row agrees with `benchmarks/baseline.json` (`state_growth.bytes.N1000 = 256 754 B`; the
~70 B delta is the fixture difference — the benchmark seeds its first object directly, this test
via an accepted `Issue` — and no benchmark file was touched). `benchmarks/` is read-only to this
change; the size rows there stay true, because the default path is untouched (compaction is
opt-in), and this note records what the opt-in path buys.

## 6. Commands and observed output

```
> cargo test -p uvo-state -p uvo-storage
   ... uvo_state unittests:        test result: ok. 16 passed; 0 failed; 0 ignored
   ... tests\compaction.rs:        test result: ok. 12 passed; 0 failed; 0 ignored
   ... tests\mutation_coverage.rs: test result: ok. 6 passed; 0 failed; 0 ignored
   ... uvo_storage unittests:      test result: ok. 13 passed; 0 failed; 0 ignored
   ... tests\durability.rs:        test result: ok. 5 passed; 0 failed; 0 ignored
   ... tests\mutation_coverage.rs: test result: ok. 6 passed; 0 failed; 0 ignored
   ... tests\snapshot.rs:          test result: ok. 6 passed; 0 failed; 0 ignored
   EXIT=0   (full transcript: .copilot-tmp/act6-compaction/detached-run.txt)
```

New test names (all green):

- `uvo-state` unit: `compaction_partitions_objects_and_keeps_domain_and_owner_facts`,
  `the_plan_drops_exactly_the_ids_it_names`, `the_compacted_state_round_trips_every_field`,
  `materialise_restores_facts_and_zeroes_only_unread_fields`,
  `a_full_object_wins_over_a_conflicting_tombstone_fact`,
  `materialise_resolves_the_domain_shorthand_to_the_state_domain`,
  `the_anchor_records_the_two_commitments_and_the_counts`,
  `snapshot_and_anchor_round_trip_canonically`,
  `the_anchor_verifies_the_compacted_form_and_the_source_state`,
  `anchor_verification_names_a_root_mismatch_and_a_count_mismatch`,
  `every_anchor_error_renders_its_values`, `a_compacted_state_missing_a_field_is_refused`,
  `compaction_is_deterministic` (+ 3 pre-existing).
- `uvo-state/tests/compaction.rs`: `the_compacted_state_answers_every_battery_query_identically`,
  `the_delegation_path_answers_identically`,
  `inv02_a_respend_of_a_spent_object_is_refused_by_the_tombstone_after_compaction`,
  `inv12_a_replay_is_refused_as_replay_after_compaction`,
  `a_dropped_spend_like_id_is_still_refused_by_the_tombstone`,
  `an_unsound_plan_that_drops_a_creation_id_would_resurrect_the_object`,
  `compaction_is_a_pure_function_of_the_state_and_plan`,
  `unlocking_a_lock_over_a_tombstone_answers_identically`,
  `the_anchor_verifies_before_and_after_compaction`,
  `a_snapshot_does_not_verify_against_a_later_state`,
  `the_compacted_tombstone_size_is_measured_and_fixed`,
  `the_growth_chain_is_bounded_by_compaction`.
- `uvo-storage` unit: `only_spend_like_bodies_with_inputs_are_spend_like`,
  `the_plan_drops_only_applied_spend_like_ids` (+ 11 pre-existing).
- `uvo-storage/tests/snapshot.rs`: `a_snapshot_round_trips_and_verifies_before_and_after_storage`,
  `the_stored_anchor_re_verifies_the_compacted_form`,
  `a_tampered_compacted_form_is_refused_naming_the_commitments`,
  `an_incomplete_pair_is_refused`, `a_lying_pair_is_refused_at_write_time`,
  `an_applied_id_without_its_transaction_is_kept`.

## 7. The bounded probe (each test fails when its mechanism is disabled)

One-line edits, run, restored byte-exact from a copy (sha256 compared), re-run green.
Transcript: `.copilot-tmp/act6-compaction/probe-log.txt`; raw per-run outputs:
`probe-A-disabled-raw.txt`, `probe-A-restored-raw.txt`, `probe-B-disabled-raw.txt`,
`probe-B-restored-raw.txt`.

```
sha256 before any probe: 0368447D3C8A6CCB72F15595B0F6F431115D8774847D6E26AC91B64983E4FA29

=== PROBE A: the tombstone mechanism disabled ===
    (edit: in CompactedState::from_state, `spent.insert(` -> `let _ = BTreeMap::new().insert(`,
     so the compacted form carries no tombstone fact at all)
test inv02_a_respend_of_a_spent_object_is_refused_by_the_tombstone_after_compaction ... FAILED
thread '…' panicked at crates\uvo-state\tests\compaction.rs:896:5:
the tombstone is in the representation
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 11 filtered out; finished in 0.00s
restored: sha256 0368447D3C8A6CCB72F15595B0F6F431115D8774847D6E26AC91B64983E4FA29 (matches before: True)
--- mechanism restored, same test rerun: ---
   Compiling uvo-state v0.1.0 (E:\gh\uvo\crates\uvo-state)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 0.00s

=== PROBE B: the applied-set mechanism disabled ===
    (edit: `filter(|id| !plan.is_droppable(id))` -> `filter(|_| false)`, so no applied id is kept)
test inv12_a_replay_is_refused_as_replay_after_compaction ... FAILED
thread '…' panicked at crates\uvo-state\tests\compaction.rs:945:5:
creation-like ids are kept
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 11 filtered out; finished in 0.00s
restored: sha256 0368447D3C8A6CCB72F15595B0F6F431115D8774847D6E26AC91B64983E4FA29 (matches before: True)
--- mechanism restored, same test rerun: ---
   Compiling uvo-state v0.1.0 (E:\gh\uvo\crates\uvo-state)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 0.00s

sha256 at end: 0368447D3C8A6CCB72F15595B0F6F431115D8774847D6E26AC91B64983E4FA29
```

Both failures are at the mechanism-presence assertion (the tombstone fact is gone; the kept
applied id is gone) — the tests fail exactly when the mechanism they are named for is removed.
The sha256 before any probe, after each restore, and at the end are the same value, so the
source file is byte-identical to the state the full suite verified. (An earlier probe round
mis-reported the post-restore rerun because `Copy-Item` preserves the backup's `LastWriteTime`
and cargo then kept the probe binary — the script now touches the restored file; the
`Compiling uvo-state` line above is the proof the rerun used the restored source.)

## 8. PROPOSAL — the bounded applied set for creation-like ids (needs a new rule)

Implemented today, provably: a spend-like applied id may be dropped, because INV-02's tombstone
refuses its replay. **Not** implemented, because it requires changing what the engine consults:

- **The gap.** Creation-like ids (`Issue`, `Lend`, `Lease`, `Pledge`, `Delegate`, `Attest`,
  `Unlock`, `BindIdentity`) must stay in `applied` forever: a replayed `Issue` on a compacted state
  whose id was dropped is **accepted** and *resurrects* the object it created — the test
  `an_unsound_plan_that_drops_a_creation_id_would_resurrect_the_object` exhibits exactly that
  failure. So the applied set currently grows one entry per creation-like transaction, forever.
- **Proposed rule (for the lead; not code).** Give `SnapshotAnchor::applied_root` a *membership*
  structure (a Merkle tree over the applied ids, root recorded in the anchor), and add an explicit,
  opt-in engine entry point — `apply_at_snapshot(state, anchor, proof, tx, auth)` — whose FIRST
  guard is: refuse with a new code `SnapshotReplay` when `T.id()` is not in `state.applied` but
  *is* proven a member of `anchor.applied_root`. Preconditions: (1) the caller holds an anchor
  whose `source` the state has not moved past un-provenly (i.e. the state is the compacted form
  derived from that anchor, a fact the anchor check already establishes); (2) the proof is a
  canonical-encoded Merkle path verified against the root. Cost: a new `RejectionCode` in the
  normative refusal table (UVO-0001b §2.1/§3), a spec change, conformance vectors and a second
  implementation update; new crypto is *not* needed (SHA-256 trees are the repo's own building
  block), but the guard-order table is frozen semantics, which is exactly why this is a proposal
  and not a patch.
- **Second, smaller proposal.** With the membership proof in place, tombstone *facts* could
  eventually be pruned to id-only on the same guard (`owner` is 34 B of the 72 B); not worth it
  before the first proposal lands, and it would change `apply_lock`'s observable answer for a
  pruned tombstone unless the guard answers it too.

## 9. Scope — what is claimed and what is not

- The equivalence claim is scoped to **`uvo_execution::apply`**, the frozen transition function.
  Other consumers of `state.objects` were read, not certified: `uvo-net::cross_domain` reads a
  tombstone's `domain` and `state` (both preserved) but also uses `state.applied.len()` in its
  log-consistency check, which a dropped-id plan changes — do not feed a dropped-id compacted
  state to the cross-domain prover without `CompactPlan::keep_all()`.
- `materialise()` must not be committed as the state: its tombstones are decision-equivalent
  stubs, not the original bodies. The persisted artefact is the `Snapshot` pair, whose anchor
  pins the true pre-compaction commitment.
- No property of this work is a proof: like every invariant in this repository, it is **tested**,
  not proven, per `docs/invariants-status.md`. The mutation re-measurement for the new module is
  scheduled with the wave-B re-run; `crates/uvo-state/src/compaction.rs` must be added to
  `.cargo/mutants.toml`'s `examine_globs` for that round.
   **Later the same day:** the module IS in `examine_globs` and the wave's one
   re-measurement ran over it. Its three survivors are closed: `keep_all` as
   `Default::default()` is provably equivalent (excluded with that reason), and
   the missing negative half of `is_spent` plus `Snapshot::verify` on a tampered
   pair are now pinned by tests in `crates/uvo-state/tests/compaction.rs`. The
   recorded run is transcribed in `docs/mutation-testing.md`.
