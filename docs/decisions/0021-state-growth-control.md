# GD-0021 - State growth is controlled by commitment-preserving compaction, and the one refusal code that moves is named

- **ID:** GD-0021 (see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-16
- **Status:** accepted
- **Decided by:** recorded by the agent from the 2026-12-15 audit's idea 9; the PROPOSAL in
  section 4 below is explicitly **not** decided
- **Affects:** `../../governance/DECISIONS.md`, `../../crates/uvo-state/src/compaction.rs`,
  `../../crates/uvo-state/src/lib.rs`, `../../crates/uvo-storage/src/lib.rs`,
  `../../docs/status/2026-12-16-state-growth-control.md`, `../../docs/limitations.md` and its
  site mirror

## Decision

The audit (2026-12-15, section 3 item 10) named unbounded growth - the spent tombstone and the
applied set, neither ever pruned - as a deployment blocker in waiting. This record approves the
compaction design that closes the tombstone half, with its scope, its boundary conditions and its
one observable difference stated on the record:

1. **A `CompactedState` is an opt-in, DERIVED materialisation.** It reduces spent tombstones to
   the only facts every engine read-site consults about them (presence, `domain`, `owner`), keeps
   the live part verbatim (unspent objects, assets, identities, mandates, revoked mandates, locks,
   loans, attestations, `seq`, `domain`), and keeps every applied id the plan does not drop.
   `materialise()` rebuilds a state the engine can run on. It is **decision-equivalent, not
   byte-equal**: its commitment is not the source's, and it MUST NOT be re-committed as the
   original state. The persisted artefact is the **`Snapshot` pair** (`snapshot.cbor` +
   `snapshot.anchor`): `save_snapshot` verifies before writing, `load_snapshot` re-verifies on
   reading and refuses a mismatch naming the two commitments. The anchor binds the source's
   commitment, the compacted form's commitment, a domain-separated `applied_root` over the full
   applied set, the domain, the `seq` and three counts - every field re-derived by
   `verify_source`, none decorative.
2. **The equivalence claim is scoped to `uvo_execution::apply`,** and it is tested over all
   sixteen instruction families in both accepted and refused spellings with identical verdicts,
   codes and detail strings - with **ONE difference, named here because it is exactly the kind of
   fact this log exists for: on a compacted state, a replay of a DROPPED spend-like id is refused
   as `DoubleSpend` (the tombstone mechanism) instead of `Replay` (the applied-set mechanism).**
   INV-12's property - the transaction is refused and can never be applied twice - holds under
   both mechanisms, and the test asserts both spellings side by side. For a KEPT id the refusal
   code is unchanged.
3. **Planning is fail-closed.** `plan_from_log` drops an applied id only when it can prove from
   the store's own log that the transaction is a spend-like body with inputs; anything it cannot
   prove is kept. Dropping a creation-like id would resurrect the object it created, and the test
   `an_unsound_plan_that_drops_a_creation_id_would_resurrect_the_object` exhibits exactly that
   failure. The applied set therefore still grows one entry per creation-like transaction.
4. **NOT decided - a PROPOSAL, needing a new rule.** Bounding the applied set for creation-like
   ids would give `applied_root` a Merkle membership structure and add an opt-in engine entry
   point (`apply_at_snapshot`) whose first guard refuses with a **new code `SnapshotReplay`** when
   the id is absent from `applied` but proven a member of the anchor's root. That is a change to
   the frozen guard-order semantics, so it needs a `RejectionCode`, a spec change, conformance
   vectors and a second implementation - documented in section 8 of the status note, deliberately
   not implemented here. Until it lands, creation-like ids stay in the applied set forever, and
   `docs/limitations.md` says so.

The canonical `State`, its encoding, the frozen vectors, every existing signature and every
refusal outside the compacted path are unchanged. Compaction is opt-in; the default path does not
call it.

## Boundary conditions recorded with the decision

- **Do not feed a dropped-id compacted state to the cross-domain prover.** `uvo-net::cross_domain`
  reads a tombstone's `domain` and `state` (both preserved) but also uses `state.applied.len()` in
  its log-consistency check, which a dropped-id plan changes; use `CompactPlan::keep_all()` for
  that path. (The status note's section 9 records this.)
- **`materialise()` output must not be committed as the state.** Its tombstones are
  decision-equivalent stubs; the anchor is the binding to the true pre-compaction commitment.
- No property of this work is a proof; it is tested, per `docs/invariants-status.md`.

## Measurements (integers, asserted by the tests)

- One spent tombstone: **222 B** in the full form, **72 B** compacted (3.1x smaller).
- A 1000-transfer chain (each step spending the previous object): **256 684 B** raw, **106 686 B**
  compacted with applied ids kept, **72 684 B** with spend-like ids dropped - **72 B per
  transfer**, 3.6x less growth than the raw 256 B.

## Verification

Observed; full transcript in `docs/status/2026-12-16-state-growth-control.md`:

- `cargo test -p uvo-state -p uvo-storage` green (34 + 30 tests), including the battery that
  answers every query identically and the named INV-02/INV-12 tests.
- Two bounded probes: disabling the tombstone mechanism and the applied-set mechanism each makes
  its NAMED test fail; the file is restored byte-exact (sha256 identical before, after each
  restore, and at the end) and re-runs green.
