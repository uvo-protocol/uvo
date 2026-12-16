# The operator-grade audit log and safe-mode gate (2026-12-16)

**What this records.** Idea 15 of `docs/status/2026-12-15-protocol-audit-and-gaps.md`
§8 — "an operator-grade audit log and safe-mode ... an append-only, hash-chained
log over applied transactions and a safe-mode gate for administrative actions ...
a prerequisite for any operated or bank profile". The log exists
(`crates/uvo-storage/src/audit_log.rs`), the CLI writes and verifies it
(`uvo genesis --audit-log`, `uvo audit verify`), and the safe-mode gate refuses
the commands that write on-disk state or run the network prototype. Nothing is
networked, operated or issued; the frozen conformance corpus is untouched.

## 1. What was built

**The log (`crates/uvo-storage/src/audit_log.rs`, new).** An append-only,
hash-chained record of applied transactions. `append` is the **only** write —
there is deliberately no API (public or private) to edit, remove, reorder or
truncate an entry, and `AuditLog::create` uses `create_new` so an existing file
is refused rather than overwritten. Each entry carries `seq`, `prev` (the
previous entry's hash), `kind`, the payload hash, a caller-supplied label, and
the entry's own hash over all of those. The hashes are the workspace's own:
`uvo_crypto::tagged_hash` (domain `UVO/1.0 audit entry`, length-prefixed parts)
for the entry, `uvo_crypto::sha256` for the payload — so appending a
transaction's canonical bytes records exactly its transaction id. No clock, no
randomness, no new primitive. The encoding is canonical CBOR framed the way the
store's `transactions.log` frames its records (big-endian `u32` length + body).

**Verification (`verify_bytes`).** Walks the frames and reports the FIRST break
with the sequence number it occupies and the reason: `Malformed` (a truncated
frame or bytes the canonical decoder refuses), `HashMismatch` (a flipped byte
anywhere in an entry), `MissingEntry` (an entry removed), `Reorder` (a sequence
that steps backwards), `BrokenPrevLink` (a `prev` that does not name the
predecessor — including a first entry that does not start from the zero root).
An intact chain reports the entry count and the head hash, which is what an
operator pins outside the log.

**The CLI.** `uvo audit verify <file>` prints `audit verify: ok` with
`entries = N` and `head = <hex>`, or `audit verify: broken` with `entry = N`
and `reason = …`, exiting non-zero on a break. `uvo genesis --audit-log <path>`
writes the log through the real Genesis scenario: one entry per **applied**
transaction, in order, payload = the transaction's canonical bytes (so its
payload hash is the transaction id). A refused transaction (the scenario's
untrusted-device attempt and double-spend replay) leaves no entry; a failed
append aborts the run rather than continue with an incomplete record.

**The safe-mode gate.** The CLI is in safe mode by default. The global
`--unsafe-admin` flag lifts it. The subcommand inventory, classified:

| Command | Writes on-disk state? | Network prototype? | Compaction? | Verdict |
|---|---|---|---|---|
| `genesis` (plain) | no (prints only) | no | no | read-only — unaffected |
| `genesis --audit-log <p>` | **yes** (creates `<p>`) | no | no | **GATED** |
| `conformance run/verify` | no (reads corpus) | no | no | read-only — unaffected |
| `state commitment` | no (reads a file) | no | no | read-only — unaffected |
| `simulate` | no (in-memory) | no | no | read-only — unaffected |
| `escrow` | no (in-memory; verified by inspection) | no | no | read-only — unaffected |
| `net` | no (in-process, nothing deployed) | **yes** | no | **GATED** |
| `audit verify` | no (reads a log) | no | no | read-only — unaffected |

No command compacts storage today, so nothing is gated for that criterion and no
command was invented to fill it. The gated set is the honest one: `net` is the
network prototype the audit names, and `genesis --audit-log` is the closest real
state-writing command (nothing else in the CLI writes to disk at all). A gated
invocation refuses with exit 1 before doing anything:

```text
safe mode: writing an audit log (target\audit-e2e\blocked.audit) to disk is gated; rerun with --unsafe-admin to unlock it
safe mode: running the network prototype (`net`) is gated; rerun with --unsafe-admin to unlock it
```

## 2. The measured evidence (this workstation, 2026-12-16)

Genesis through the CLI, log written, then verified end to end:

```text
CONSERVATION: 660 + 300 + 40 = 1000  (supply 1000)
GENESIS OK
audit log: 11 entries, head 29a22690143849f305f3f93138f67219ebd91487a96d8fd6fbbecf20f1ba1c65

audit verify: ok
entries = 11
head = 29a22690143849f305f3f93138f67219ebd91487a96d8fd6fbbecf20f1ba1c65
```

The head is **not a frozen constant**: Genesis creates real HIDE identities, so
each run's device keys (and therefore transaction ids, and therefore the head)
differ — the demo was already non-reproducible by design. The log is
deterministic as a function of its inputs.

One byte flipped with `node` (byte 138 of 1644 — the last byte of entry 0's
stored hash):

```text
tampered: flipped byte 138 of 1644 (entry 0's stored hash)
audit verify: broken
entry = 0
reason = hash mismatch: stored a7d2722b…bbbf20, recomputed a7d2722b…bbbf21
```

exit code 1 (measured), and exit 0 for the untampered log.

The revert probe: the per-entry hash check in `verify_bytes` was commented out,
run, restored. With it commented out exactly one test failed —
`flipping_one_byte_in_an_entry_is_reported_as_a_hash_mismatch_at_that_entry` —
and the file was restored byte-exact (sha256
`e3f04dcaa434974d647a97a3406ba45e0bc712c9e515dbf954d600e610f3ad5e` before and
after), re-running green.

## 3. The tests that pin it (MEASURED)

* `cargo test -p uvo-storage` — 13 new tests in
  `crates/uvo-storage/tests/audit_log.rs`, each named for the property it pins:
  `appended_entries_form_one_chain_from_the_zero_root`,
  `the_entry_hash_covers_sequence_previous_payload_and_label`,
  `an_empty_log_verifies_as_zero_entries`,
  `a_file_backed_log_writes_the_same_bytes_it_chains`,
  `creating_a_log_refuses_to_overwrite_an_existing_file`,
  `flipping_one_byte_in_an_entry_is_reported_as_a_hash_mismatch_at_that_entry`,
  `swapping_two_serialized_entries_is_reported_at_the_first_swapped_position`,
  `removing_an_entry_is_reported_as_a_missing_entry_at_the_hole`,
  `a_prev_link_that_names_the_wrong_entry_is_reported_as_a_broken_link`,
  `a_chain_that_does_not_start_at_the_root_is_reported_at_the_first_entry`,
  `a_sequence_that_goes_backwards_is_reported_as_a_reorder`,
  `a_truncated_frame_is_reported_as_malformed_at_that_entry`,
  `an_unknown_audit_kind_is_refused`.
* `cargo test -p uvo-cli` — 35 unit tests (including the new
  `genesis::tests::world_submit_records_one_audit_entry_per_applied_transaction`)
  and 11 process-contract tests in `apps/uvo-cli/tests/cli.rs`, three new:
  `safe_mode_refuses_gated_commands_and_names_the_flag`,
  `genesis_writes_an_audit_log_that_verifies_through_the_cli`,
  `audit_verify_reports_the_first_break_and_exits_non_zero`; the two `net`
  tests now pass `--unsafe-admin`, and the frozen net bytes are unchanged.

## 4. What this does NOT cover

* **No anchor and no authentication.** The chain is unkeyed: a rewriter who
  recomputes every hash from a tampered entry onward yields a log that still
  verifies unless the head hash is pinned outside it. An operated log and a
  witness are OWN-6, not built. Recorded in `docs/limitations.md` and its site
  mirror (both updated by this change).
* **No corpus coverage.** The log is a local operator artifact, not a wire
  object; no conformance vector feeds on it and no protocol rule depends on it.
* **Safe mode is a CLI guardrail, not a boundary** — it stops accidental
  administrative action, not someone with shell access (stated in
  `docs/limitations.md`).
* **Two documented invocations are now stale** (they must carry
  `--unsafe-admin`): `crates/uvo-net/README.md` ("Run it") and
  `docs/decisions/0012-network-prototype.md` (Evidence). The README is inside
  `crates/uvo-net/**`, which this change was told not to touch, and the
  decision record is a governance artifact with a site mirror — both are left
  for the lead/owner.
* The new files land under the mutation scope's examine globs; `.cargo/mutants.toml`
  was NOT touched, and the wave-B re-measurement covers them as it covers the
  other wave-B additions.

## 5. Files

* `crates/uvo-storage/src/audit_log.rs` (new)
* `crates/uvo-storage/tests/audit_log.rs` (new)
* `crates/uvo-storage/src/lib.rs` (+ the module declaration and a crate-doc line)
* `crates/uvo-storage/Cargo.toml` (+ the `uvo-crypto` dependency edge)
* `apps/uvo-cli/src/audit.rs` (new — `uvo audit verify`)
* `apps/uvo-cli/src/main.rs` (module, `Genesis` args, `Audit` command, the
  global `--unsafe-admin` flag, the two gate refusals)
* `apps/uvo-cli/src/genesis.rs` (audit-log wiring: one entry per applied
  transaction on acceptance)
* `apps/uvo-cli/tests/cli.rs` (three new tests; two `net` tests now pass the flag)
* `docs/limitations.md` + `site/src/content/docs/limitations.mdx` (the audit-log
  limits, hand-mirrored as the two files require)
