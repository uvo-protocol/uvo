# `uvo escrow`: the escrow protocol drivable from the CLI, digest frozen (2026-12-16)

**What this records.** Idea 13 of `docs/status/2026-12-15-protocol-audit-and-gaps.md`
§8 — "a `uvo escrow` CLI command with a frozen digest ... so the escrow protocol is
demonstrable from the CLI and pinnable byte-exact" — and codeable-gap inventory row
A5. The command now exists: `uvo escrow` drives the real `uvo-escrow` protocol end
to end on one fixed logical scenario and prints a deterministic digest, pinned
byte-exact by tests. The frozen conformance corpus is untouched; nothing is
networked, operated or issued.

## 1. What the command does

| Invocation | What it runs (through the real protocol) |
|---|---|
| `uvo escrow` (same as `uvo escrow simulate --resolve release`) | open the escrow, then the arbiter releases to the payee before the deadline |
| `uvo escrow simulate --resolve refund` | open, then the arbiter refunds the payer before the deadline |
| `uvo escrow simulate --resolve claim` | open, then the payee claims at the deadline |
| `uvo escrow simulate --resolve expire` | open, then the hold is removed after the deadline (unclaimed) |
| `uvo escrow refuse --case not-arbiter\|early-claim\|after-deadline\|closed\|unknown-object` | attempts a transition the protocol MUST refuse; exits 0 only when the refusal actually happens |

The fixed world (all constants in `apps/uvo-cli/src/escrow.rs`): domain byte 9,
chain 1, identities `[n; 32]` for n = 1..4 (issuer, payer, payee, arbiter) each
trusting device `[100 + n; 32]`, one `TEST` class (decimals 0, issuer 1) with 1000
issued to the payer, escrow nonce 1, `opens_at` 0, `deadline` 100, and ticks 50
(before), 100 (at) and 150 (after) for the transitions.

The command drives the REAL protocol and reimplements nothing: `Escrow::open`
validates the parameters and derives the escrow identity, lock and mandate; each
plan is applied through `Plan::apply`, which re-verifies every leg with
`uvo_execution::apply` before accepting it. The digest is the `uvo-net`
construction — SHA-256 over the canonical CBOR encoding of the run's trace lines
(`uvo_format::to_canonical` → `uvo_crypto::sha256`).

The refusal command is a live check, not a print-out: it attempts the forbidden
transition and exits zero ONLY when the protocol actually refuses (with the named
`EscrowError` variant); a protocol that accepted the transition reports the
failure and exits non-zero.

## 2. The frozen values (MEASURED, byte-exact)

The default scenario, run twice, byte-identical:

```text
escrow-prototype: resolve=release
escrow_id = 79eb08da9f9e305d74f1b3b84c35347736444bdbbc0d9a66ee94e9eab66fe39b
identity = 11de2acff0f67ec9b2bc402e0decedefaf7dd722614debe873199ece35329549
lock = 196a591e69a8c33f7ec0ff457b7f91df11c05f10797c47e85b042f5e20749f1b
mandate = cda9151314eee7953625c08da2d9220beaa890ddaca1e9267fa4b609b9be0c28
object = 5a465dd65862bc796a6617bc77cf3a18dfe6afe92541e6f96b0b8a0a83e10294
final_commitment = 937ee6ffb612422a5ec013ec27cf2e4cb3acd3be73d83ea179bbaa9b636f0f03
escrow_digest = b4db2a488d14706e3368fb54c4caab9ed49295b85d60acdf1731bcfd2cde859e
```

| Resolution | `final_commitment` | `escrow_digest` |
|---|---|---|
| `release` | `937ee6ff…636f0f03` | `b4db2a488d14706e3368fb54c4caab9ed49295b85d60acdf1731bcfd2cde859e` |
| `refund` | `19770d68…4fc55ecf` | `aa4e9843ccbbc4e1117c7d9deafec81032b8308146cf7ddbb71b04ab33bdafe8` |
| `claim` | `7fec2010…92b4639b` | `d2b0c7795c684dfdb9336492e715fb3fb823fe748dee16eb776875d78b68c2ad` |
| `expire` | `e91c5b77…d67daf98` | `049c67f893ffe20b64e378498b43cdb5f8718c4840c50fa495dcc41ae6a18fea` |

The default refusal (`not-arbiter`: the payer, not the arbiter, attempts a
release before the deadline), exit 0 because the refusal happened:

```text
escrow-prototype: refuse=not-arbiter
escrow_id = 79eb08da9f9e305d74f1b3b84c35347736444bdbbc0d9a66ee94e9eab66fe39b
refused = NotArbiter: 0202020202020202020202020202020202020202020202020202020202020202 is not the arbiter of this escrow
escrow_digest = df88a6c4129a1b49dc7f427bc90fd2d87208374afd348fb4320e1643075cad7b
```

| Refusal case | Refused with | `escrow_digest` |
|---|---|---|
| `not-arbiter` | `NotArbiter` (the payer acting) | `df88a6c4129a1b49dc7f427bc90fd2d87208374afd348fb4320e1643075cad7b` |
| `early-claim` | `NotYetExpired` (claim at 99, deadline 100) | `31dff4eab6f555ef9d5c6c609ade78c7252a1c4ca2f0ccfaaf2ccce34eb62f74` |
| `after-deadline` | `EscrowExpired` (arbiter release at 100) | `507cb0a8683df57f0b977a594f86c1034e893541f91b7f85d5b26d958bfae7e3` |
| `closed` | `EscrowClosed` (a second transition after a real release) | `51fd70f36e7cb19fe06758b59e4c2887e1264a2f84d3318b88c96376da46b17a` |
| `unknown-object` | `ObjectNotFound` (open over `0xEE…EE`) | `f5311fdfa48bdd13042b7b6b1ecbe11f12a4d43c03b533218e12e14cd655d2c2` |

An unknown resolution or case is a typed error (`escrow failed: unknown
resolution …`, exit 1), never a run.

## 3. The tests that pin it (MEASURED)

`cargo test -p uvo-cli` — measured on 2026-12-16, exit 0:

* 34 unit tests, 10 of them new in `apps/uvo-cli/src/escrow.rs`:
  `the_frozen_release_report_is_byte_exact`, `the_frozen_not_arbiter_report_is_byte_exact`,
  `every_resolution_digest_is_frozen`, `every_refusal_digest_is_frozen`,
  `every_resolution_is_deterministic_and_distinct`, `the_bare_command_equals_the_default_resolution`,
  `every_refusal_case_is_refused_with_its_expected_error`, `an_unknown_resolution_or_case_is_refused`,
  `every_error_variant_has_its_stable_name`, `the_defensive_branches_are_typed_errors`.
* 4 new process-contract tests in `apps/uvo-cli/tests/escrow.rs`:
  `the_escrow_command_prints_the_frozen_demo_digest`, `the_escrow_command_refuses_a_forbidden_transition`,
  `escrow_resolution_modes_are_selectable`, `escrow_refuses_unknown_resolutions_and_cases`.
* The pre-existing 8 tests in `apps/uvo-cli/tests/cli.rs` and the other unit tests pass unchanged.

Every frozen value in the tests was produced by running the code first and pinned
afterwards; the full reports and all nine digests above are asserted byte-exact,
and the default scenario is executed twice per run to show the bytes do not move.

## 4. What this does NOT cover

* **Not corpus coverage.** No scenario file, no second implementation: the
  frozen corpus still does not reproduce the escrow plan.
  `conformance/README.md` says exactly that now, plus the CLI capability:
  "…and no scenario in this corpus drives the crate's plan. The CLI can now
  drive the escrow protocol end to end (`uvo escrow`), with a deterministic
  digest frozen byte-exact by a test in `apps/uvo-cli/src/escrow.rs`, but that is
  a CLI-level demonstration, not corpus coverage."
* **Not a network and not money.** Everything is in-process; there are no
  settlement rails, no dispute flow, no cross-domain escrow (that needs the
  SR-11 finality proof, still absent).
* **Signatures are modelled**, as everywhere outside the HIDE path: the engine
  takes an `AuthReport` and the caller decides that each declared signer was
  verified. The CLI is not a signature verifier.
* **`docs/limitations.md` and its site mirror are now stale** where they say the
  escrow crate "has no `escrow` CLI command … no frozen demonstration digest the
  way `uvo net-prototype` does". Those files are outside this change's file
  scope; the lead/owner must update them.

## 5. Files

* `apps/uvo-cli/src/escrow.rs` (new — **add it to `.cargo/mutants.toml`
  `examine_globs` in the wave-B re-measurement**)
* `apps/uvo-cli/tests/escrow.rs` (new — the process contract)
* `apps/uvo-cli/src/main.rs` (minimal wiring: module, `Escrow` subcommand, arm)
* `apps/uvo-cli/Cargo.toml` + root `Cargo.toml` (the `uvo-escrow` dependency
  edge; it was in `Cargo.lock` as a member but depended on by nothing)

**Later the same day:** `apps/uvo-cli/src/escrow.rs` IS in `examine_globs`
(the scope stands at 32 files), and the CLI slice — the documented pre-push
check — was re-measured over the grown CLI: **154 mutants**, up from 106 before
the wave. The numbers are transcribed in `docs/mutation-testing.md`.
* `conformance/README.md` (the escrow sentence, corrected + extended as quoted above)
