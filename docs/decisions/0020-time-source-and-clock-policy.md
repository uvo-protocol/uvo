# GD-0020 - The clock is supplied through an explicit seam, and the policy names who supplies it per profile

- **ID:** GD-0020 (see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-16
- **Status:** accepted
- **Decided by:** recorded by the agent from the 2026-12-15 audit's idea 8; the *choice* of
  clock authority per profile remains OWNER (unchanged by this record)
- **Affects:** `../../governance/DECISIONS.md`,
  `../../spec/execution/determinism.md` (new section 3.1),
  `../../crates/uvo-transaction/src/lib.rs`, `../../crates/uvo-execution/` (tests only),
  `../../docs/trust-model.md` and its site mirror,
  `../../docs/status/2026-12-16-time-source-and-clock-policy.md`

## Decision

The audit (2026-12-15, section 3 item 6 and section 8 idea 8) named the caller-supplied
`timestamp: u64` as the largest permanent trust assumption in the engine: the engine cannot tell
a true stamp from a false one, and nothing in the code said who is expected to supply it. This
record fixes the interface and the policy, in four parts:

1. **The normative rules**, written into `spec/execution/determinism.md` section 3.1:
   - the engine (`uvo_execution::apply`) MUST NOT read a clock and is never handed a
     `TimeSource` on any path - `F(S, T)` depends only on the transaction's own bytes;
   - the stamp is taken **once**, by the adapter that builds the transaction, **before** hashing
     and signing; re-timing after signing changes `tx.id()` and invalidates signatures
     (INV-10, INV-12);
   - **no protocol-fixed epoch is imposed**: profiles MUST be internally consistent (validity
     windows compare stamps against other stamps), and no profile may claim a stamp is *true*.
2. **The seam**, in `uvo-transaction` and on the SUPPLY side only: `TimeSource { fn now(&self)
   -> u64 }`, `FixedClock` (deterministic, frozen at one instant), `SystemClock` (the machine's
   wall clock, through one pure conversion `epoch_seconds(Result<Duration, _>) -> u64` that
   reports `0` for a pre-epoch clock), and the additive constructor
   `Transaction::stamped_with(source, domain, chain, nonce, body, signers)`. Every existing
   caller keeps working: the fields stay public, literal construction is unchanged.
3. **The policy**, in `docs/trust-model.md` ("Who supplies time, per profile", mirrored
   byte-identically into the site): one row per profile that document already carries - the
   built local single-writer registry, and the unbuilt bank/closed, federated and public
   decentralised profiles - naming the source, the residual risk, and what remains OWNER.
4. **The boundary no code enforces**, stated in the spec section and the policy in the same
   words: what is cryptographically enforced is that the stamp is **immutable once signed**;
   what is never enforced is that it is **true**.

No wire change: `timestamp` stays a `u64` field inside the hashed body; the canonical encoding
and the frozen vectors are untouched. No new rejection code, no new state field.

## What this decides, and what stays OWNER

**Decided:** the interface, the MUST-NOT rules, and that the supply decision happens once per
transaction, outside the engine. **Not decided (OWNER, unchanged):** which clock an operator's
adapter trusts and the acceptable skew; whether the institution in the bank/closed profile has an
audit obligation over its clock; whether any profile imposes a bounded network-wide validity
window; whether a public profile adopts a time oracle or median-time rule. The seam makes each of
those a decision **with a place to live**, which is what the audit asked for, and they are tracked
as **OWN-7** in `governance/DECISIONS.md`.

## Verification

Observed; the full transcript is `docs/status/2026-12-16-time-source-and-clock-policy.md`:

- `cargo test -p uvo-transaction -p uvo-execution` green: four seam tests, one unit test on the
  pure `epoch_seconds` conversion (including the pre-epoch branch, reported as `0`), and three
  engine-level tests showing identical verdicts and byte-identical re-derived commitments for a
  seam-stamped transaction, its literal twin, and its re-decoded bytes.
- Purity is pinned by construction and by test: the engine receives no `TimeSource` on any path;
  `stamped_with` is the only place a source is consulted.
