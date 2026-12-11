# GD-0014 — The security programme: its conditions, and what it does not claim

- **ID:** GD-0014 (see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-11
- **Status:** accepted
- **Decided by:** owner (2026-12-11), recorded by the agent
- **Affects:** `../../docs/status/2026-12-11-uvo-final-build/formal-coverage.md`,
  `../../docs/status/2026-12-11-uvo-final-build/B-gaps-final.md`,
  `../../formal/tla/UvoTransition.tla` (and `.cfg`), `../../formal/tla/README.md`,
  `../../docs/invariants-status.md`, `../../docs/limitations.md` and
  `../../governance/LEVELS.md`

## Decision

The security programme has **three conditions, each of them outside this
repository**; none is met, and meeting them is not an engineering change here.

1. **A third-party cryptographic audit**, with the scope named: the hybrid
   Ed25519 + ML-DSA-65 signature **combiner**, the canonical **CBOR codec**, the
   **mandate evaluator**, and the **store**. The audit is **not commissioned** —
   the row is **owner-gated**.
2. **Hardware key protection** — a key held by a device / HIDE rather than a
   software seed.
3. **An operated key-transparency log**, with a co-signing **witness**.

What **did** close in-repo on 2026-12-11 is the **durability half**: `uvo-storage`
replaces the state pair atomically, opens a store only when the commitment
verifies, takes an **exclusive single-writer claim**, and exposes an explicit
`break_lock` that **refuses a live holder**.

**No invariant is marked *proven*.** The TLA+ model now checks **twelve of the
twenty** invariants (INV-01, INV-02, INV-03, INV-04, INV-08, INV-09, INV-10,
INV-12, INV-13, INV-14, INV-18 and INV-20) over a bounded abstraction — a
**model**, not a refinement proof of the Rust. Two facts are recorded here rather
than smoothed over:

- The model's `Transfer` action was found **dead**: its bounds forced two outputs
  where the encoding allowed one, so INV-01 and INV-02 were **vacuous** there. It
  was fixed (the output count became a bound), and removing a guard now produces a
  real counterexample through a transfer.
- **INV-14's independent falsification is not isolated.** Removing its guard trips
  INV-01 first — the two are coupled in this encoding — so INV-14 does not fail on
  its own. This is recorded in
  `docs/status/2026-12-11-uvo-final-build/formal-coverage.md`.

## Why this shape

**The alternative considered and rejected was marking the level met on the
strength of the model.** A model that checks a bounded abstraction is **not an
audit**: it is a regression guard on the model, not a proof that the Rust refines
it, and it says nothing about the cryptographic combiner, the codec as deployed,
or the store's behaviour under a hostile operator. Claiming Security Ready on it
would invert the level's own exit criteria (`governance/LEVELS.md` §7: the
cryptography third-party audited, keys held in hardware, the invariants
machine-checked). The level therefore stays **not met**, and each of the three
conditions is a named, owner-held engagement rather than a defect.

## What this decision does NOT claim

- It claims **no** audit, **no** hardware-backed key and **no** operated
  transparency log. The durability half is a code property, not a security
  guarantee.
- It marks **no** invariant *proven*; `docs/invariants-status.md` still says
  `tested`, and that is correct.
- It does **not** move Security Ready: the level needs all three conditions, and
  the audit is owner-gated.

## Evidence

- `crates/uvo-storage/src/lib.rs` — atomic `save_state`, `open_checked`
  (commitment-verified), the exclusive `open` claim and `break_lock`.
- `formal/tla/UvoTransition.tla`, `formal/tla/UvoTransition.cfg` and
  `scripts/check-formal.mjs` (the blocking `formal` CI job).
- `docs/status/2026-12-11-uvo-final-build/formal-coverage.md` — the per-invariant
  coverage, the mutation evidence for the gate, and the two facts above.
