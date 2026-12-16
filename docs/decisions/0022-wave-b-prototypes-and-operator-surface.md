# GD-0022 - Wave B's prototypes and operator surface: what exists, and the claims each one does not carry

- **ID:** GD-0022 (see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-16
- **Status:** accepted
- **Decided by:** recorded by the agent from the 2026-12-15 audit's ideas 6, 10, 13 and 15 -
  the four wave-B features whose code is real but whose claims must not drift upward
- **Affects:** `../../governance/DECISIONS.md`, `../../crates/uvo-hide/src/keystore.rs`,
  `../../crates/uvo-net/src/cross_domain.rs`, `../../apps/uvo-cli/src/escrow.rs`,
  `../../apps/uvo-cli/src/audit.rs`, `../../crates/uvo-storage/src/audit_log.rs`,
  `../../docs/limitations.md` and its site mirror, and the four status notes
  `../../docs/status/2026-12-16-{keystore-device-signer,cross-domain-finality-prototype,uvo-escrow-command,audit-log-and-safe-mode}.md`

## Decision

Four features landed in wave B whose risk is not their code but a reader upgrading "prototype"
or "plug" into "built". In the spirit of GD-0012 (which recorded that the network prototype
deploys nothing), this record states, for each one, what exists and what it does not claim.

1. **The keystore plug (`crates/uvo-hide/src/keystore.rs`).** `KeystoreSigner` implements the
   existing `DeviceSigner` seam, and the seed is sealed **at rest** by the operating system's own
   store (DPAPI on Windows, bound to the calling user; an owner-only file on Unix, which is
   access control, not encryption). This is **not non-extractability and not hardware**: the seed
   is unsealed into the signing process, and any process running as the same user can obtain it.
   **GD-0017 and condition (2) of `docs/audit-scope.md` stay open, exactly as they were.** What
   is real is the code half: no public item returns the key, and the absence is pinned
   executably by `compile_fail` doctests; a behavioural test scans the on-disk bytes for the
   seed and finds none.
2. **The cross-domain finality prototype (`crates/uvo-net/src/cross_domain.rs`).** UVO-0015's
   proof shape, every refusal row of its section 3 reachable without a network, and a
   duplication guard keyed by source object id exist as an **in-process, single-machine**
   prototype; the section-4 worked example is reproduced byte-for-byte. There is no transport,
   no signature (the spec's shape carries none, deliberately), and the verifier reads the
   source's committed state and log in-process. **`spec/registry.json` stays at `not built` for
   UVO-0015 - this record does not, and must not, move it.** The networked version is WP-7,
   owner-funded.
3. **The escrow command (`uvo escrow`).** The GD-0013 protocol is now demonstrable from the CLI:
   four resolutions (`release`, `refund`, `claim`, `expire`) and five refusal cases, driven
   through the real protocol (`Plan::apply` re-verifies every leg with `uvo_execution::apply`),
   with byte-exact frozen digests pinned by tests. The refusal command exits 0 only when the
   protocol actually refuses. Nothing is networked, operated or issued; the corpus is untouched.
4. **The operator surface: audit log and safe-mode (`uvo-storage::audit_log`, `uvo audit
   verify`, `--unsafe-admin`).** An append-only hash chain over applied transactions, written by
   `uvo genesis --audit-log`, verified by `uvo audit verify` (first break named with its
   position and reason: malformed, hash mismatch, missing entry, reorder, broken prev link).
   The chain is **unanchored and unauthenticated**: a rewriter who recomputes every hash from a
   tampered entry onward yields a log that still verifies unless the head is pinned outside the
   log (an operated log and a witness are OWN-6, not built); entries carry no signature and no
   clock. The safe-mode gate - default: `genesis --audit-log` and `net` refuse until
   `--unsafe-admin` - is a **guardrail against accidental administrative action, not a
   sandbox**.

## Rationale

Each feature arrived with its own measured evidence and its own "what is not done" list (the four
status notes carry them, with observed transcripts). One row keeps the four claims honest in one
place, and follows the GD-0012 precedent. **Nothing in these four changes an instruction, an
error code, a state field or a specification document** - which is why one row covers all four
and why items 1 and 4 of the audit's wave-B list that DO change normative surface have their own
records (GD-0020 for the clock rules, GD-0021 for compaction's named difference).

## Verification

Each feature's status note carries the exact commands and observed outputs. The wave's joint
verification is `node scripts/verify.mjs --with-site` (17/17 steps, including the site-number
gate), the four pre-push guards, and the wave's single mutation re-measurement, all recorded in
the push that landed this record.
