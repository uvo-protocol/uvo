# Audit idea 8: the `TimeSource` seam and the clock policy (2026-12-16)

**What this records.** `docs/status/2026-12-15-protocol-audit-and-gaps.md` §8
("What should be done about it", idea 8) asks for "a `TimeSource` seam and a
documented clock policy: replace the raw `timestamp: u64` trust boundary with an
explicit, testable interface and a written policy for who supplies time per
profile". This round implements the seam in `crates/uvo-transaction`, writes the
per-profile policy into `docs/trust-model.md` (and its site mirror,
byte-identically), records the normative rules in
`spec/execution/determinism.md` §3.1, and pins both halves with tests.

**What it is not.** No wire change: `Transaction.timestamp` stays a `u64` field,
inside the hashed body; the canonical encoding and the frozen vectors are
untouched. No GD row and no decision record — the lead writes those (GD-0020)
from this report. The *choice* of clock authority per profile remains OWNER,
exactly as the audit says.

## 1. The design

| Artefact | What it is |
|---|---|
| `uvo_transaction::TimeSource` | the supply seam: `pub trait TimeSource { fn now(&self) -> u64; }`, for adapters only |
| `uvo_transaction::FixedClock` | a deterministic clock frozen at one instant (`FixedClock::new(instant)`); the source for tests and scenarios |
| `uvo_transaction::SystemClock` | the machine's wall clock in UNIX seconds, for an adapter that trusts the host |
| `Transaction::stamped_with(source, domain, chain, nonce, body, signers)` | the stamped constructor: takes `timestamp` from a `&dyn TimeSource` and decides nothing else |

The engine stays pure because the seam sits on the **supply** side:
`uvo-execution::apply` takes `(state, tx, auth)` and can reach no clock — it is
never handed a `TimeSource` — so `F(S,T)` depends only on the transaction's own
bytes, and the stamp is already one of them (inside the hashed body, §4.1 of
`spec/execution/determinism.md`). The supply decision is made once, by the
adapter that builds the transaction, before hashing and signing; a transaction
cannot be re-timed after signing without changing `tx.id()` and invalidating its
signatures (INV-10, INV-12).

`SystemClock` reads the OS clock through one line whose decision half is pure —
`epoch_seconds(Result<Duration, SystemTimeError>) -> u64`, reporting `0` for a
clock that reads before the epoch (the conservative stamp: every `valid_from`
not yet opened stays closed) — so the boundary is testable and no mutant of it
needs an `exclude_re` entry: the wall-clock read is pinned by a lower bound, and
the conversion by exact values including the pre-epoch error branch. (The
`cargo mutants` re-measurement for this wave runs separately, after all wave-B
work.)

Every existing caller keeps working: the struct fields stay public, so literal
`Transaction { .. }` construction is unchanged, and the seam is additive
(`stamped_with`). The CLI's existing logical counter is a legal `TimeSource`
choice under the policy (an adapter that happens to advance a counter per
operation); the CLI is owned by another agent this wave and was not edited.

## 2. The policy

`docs/trust-model.md` — and its committed byte-identical site mirror
`site/src/content/docs/trust-model.mdx` — gains the section **"Who supplies
time, per profile"**: one row per profile already in that document — the
**source**, the **residual risk**, and what remains **OWNER**. In summary:

| Profile | Who supplies the stamp | Remains OWNER |
|---|---|---|
| Local single-writer registry (**built**) | the caller's adapter (a test's `FixedClock`, the CLI's logical counter, a deployment's `SystemClock`) | which clock the operator's adapter trusts, and the acceptable skew |
| Bank / closed (specified, **not built**) | the institution's node — it already supplies ordering and registration | whether the institution's clock is an audit obligation, and branch skew |
| Federated (**not built**) | each operator's node; nothing supplies a network-wide time | whether consensus imposes a bounded validity window, and node-clock accountability |
| Public decentralised (**not built**) | nobody can be named — any submitter stamps from any clock | whether a public profile needs a time oracle / median-time rule |

Across all profiles: what is cryptographically enforced is that the stamp is
**immutable once signed**; what is never enforced is that it is **true**. The
choice of clock authority per profile is the owner's; the code provides the
seam, not the policy. The normative rules (engine MUST NOT call `TimeSource`;
stamp before hashing; no protocol-fixed epoch, internal consistency required)
live in `spec/execution/determinism.md` §3.1.

## 3. Tests, and the commands that ran

New tests (`cargo test -p uvo-transaction -p uvo-execution`, all observed green):

- `crates/uvo-transaction/tests/time_source.rs` (4):
  - `the_fixed_clock_is_deterministic_and_reports_the_instant_it_was_fixed_at`
  - `the_seam_stamps_exactly_the_source_value_and_changes_nothing_else`
  - `two_fake_times_give_two_different_transactions_and_one_fake_time_is_byte_stable`
  - `the_system_clock_reports_a_time_after_2023_and_stamps_through_the_same_seam`
- `crates/uvo-transaction/src/lib.rs` unit test (1):
  - `tests::epoch_seconds_truncates_to_seconds_and_reports_a_pre_epoch_clock_as_zero`
- `crates/uvo-execution/tests/time_source.rs` (3):
  - `the_same_stamped_bytes_give_the_same_verdict_on_every_application`
  - `a_seam_stamped_transaction_applies_exactly_as_the_same_bytes_applied_directly`
  - `two_fake_times_give_two_transactions_each_with_its_own_verdict`

How the required properties map onto them:

1. **The same transaction bytes give the same verdict whatever the wall clock
   says.** The engine test decodes one stamped transaction's canonical bytes and
   applies them twice to identical fresh states (equal commitments), then
   re-applies the same bytes to the state they already advanced — the same
   replay refusal both times, detail included (INV-12). Nothing in the test
   sleeps or reads a clock.
2. **The fixed source is deterministic.** `FixedClock` is asserted at `0`, `42`,
   `1_700_000_000` and `u64::MAX`, twice, and two different instants differ.
3. **A seam stamp in the past/future behaves exactly as the same bytes applied
   directly.** For `0`, `1`, `1_700_000_000` and `u64::MAX`: seam-built equals
   literal-built (value and canonical bytes), and applying the seam-built
   transaction, the literal, and the re-decoded bytes to fresh states gives one
   identical commitment. Purity is pinned by construction: the engine receives
   no `TimeSource` on any path, the constructor is the only place a source is
   consulted (pinned by the equality above), and the spec (§1.1, §3, §3.1)
   states `apply` MUST NOT read a clock.

Observed results:

```
     Running tests\time_source.rs (target\debug\deps\time_source-e7400e322ffdffb0.exe)
running 4 tests
test the_fixed_clock_is_deterministic_and_reports_the_instant_it_was_fixed_at ... ok
test the_system_clock_reports_a_time_after_2023_and_stamps_through_the_same_seam ... ok
test two_fake_times_give_two_different_transactions_and_one_fake_time_is_byte_stable ... ok
test the_seam_stamps_exactly_the_source_value_and_changes_nothing_else ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src\lib.rs (target\debug\deps\uvo_transaction-ddcd79b7e5e0ef1f.exe)
running 4 tests
test tests::epoch_seconds_truncates_to_seconds_and_reports_a_pre_epoch_clock_as_zero ... ok
(... the three pre-existing transaction unit tests ...)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests\time_source.rs (target\debug\deps\time_source-5a2ece9e7a6a0f69.exe)
running 3 tests
test two_fake_times_give_two_transactions_each_with_its_own_verdict ... ok
test the_same_stamped_bytes_give_the_same_verdict_on_every_application ... ok
test a_seam_stamped_transaction_applies_exactly_as_the_same_bytes_applied_directly ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The conformance harness (the wire format and the frozen vectors must not move).
It spawns one process per implementation per vector file, and a `cargo run`
spawn contests the shared target directory with every sibling agent, so it ran
on the documented fast path for the Rust reference — `UVO_CLI_BIN` set to the
`target\debug\uvo.exe` built from this tree at 17:52 — with the `uvo-transport`
implementation on its recorded `cargo run` command (see the finding below on why
its fast path could not be used):

```
UVO differential conformance: 15 vector file(s), 8 implementation(s)
  rust-reference: 15/15 vector files passed
  independent-js: 15/15 vector files passed
  independent-go: 15/15 vector files passed
  independent-python: 15/15 vector files passed
  sdk-node: 3/3 vector files passed
  sdk-python: 3/3 vector files passed
  sdk-go: 3/3 vector files passed
  uvo-transport: 1/1 vector files passed

CONFORMANCE OK
EXIT=0
```

**Finding for the lead (not fixed here — `conformance/**` is outside this
round's files).** The harness's fast path is broken for the `uvo-transport`
entry: its manifest `binArgs` are `["--bin", "net-refusals"]`, correct for that
entry's `cargo run` command but wrong for a direct binary. With
`UVO_TRANSPORT_BIN` set, the harness passes `--bin` and `net-refusals` to the
binary as *file* arguments and the run fails with `no JSON verdict (exit 2):
read --bin: The system cannot find the file specified` (measured twice, runs
`20261216-155535-6eaa` and `20261216-160237-7055`). Measured both ways:
`net-refusals.exe <vector>` directly passes all 16 checks (R-1..R-11, exit 0),
while the fast-path invocation exits 2. The `rust-reference` entry's `binArgs`
(`conformance run --file`) are correct, so only this entry is affected; the
cargo path above passes. One-line fix for whoever owns the manifest: drop
`binArgs` for `uvo-transport` — the binary takes only the file, the `--bin`
selector belongs to `command`.

The mirror check (`docs/trust-model.md` vs `site/src/content/docs/trust-model.mdx`,
compared from the shared anchor "This document states", so the site page's
existing frontmatter and banner are excluded — they are the only permitted
difference):

```
body byte-identical: True
```

## 4. Files

- `crates/uvo-transaction/src/lib.rs` — the seam: `TimeSource`, `FixedClock`,
  `SystemClock`, `epoch_seconds`, `Transaction::stamped_with`, crate docs, unit
  test (no new `src/*.rs` file, so the mutation scope already covers it).
- `crates/uvo-transaction/tests/time_source.rs` — new.
- `crates/uvo-execution/tests/time_source.rs` — new (the engine-side pins; the
  only change outside `crates/uvo-transaction`, additive test-only).
- `spec/execution/determinism.md` — new §3.1.
- `docs/trust-model.md` + `site/src/content/docs/trust-model.mdx` — the new
  "Who supplies time, per profile" section, byte-identical.
- this note.

Not done by design: the CLI is not switched onto the seam this wave (another
agent owns `apps/uvo-cli` right now; its counter is a legal adapter clock), and
no GD row / decision record is written (the lead writes GD-0020 from this
report).
