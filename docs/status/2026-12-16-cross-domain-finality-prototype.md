# UVO-0015's first code: an in-process finality proof and a duplication guard (2026-12-16)

**What this records.** Audit idea 10 of `docs/status/2026-12-15-protocol-audit-and-gaps.md`
§8 — "a cross-domain finality-proof prototype (the differentiator)" — implemented as an
**in-process, single-machine prototype** over `uvo-state::commitment`, in the
network-prototype crate. UVO-0015 (`spec/interoperability/cross-domain-finality.md`) moves
from **"specified, not built — no finality proof, no duplication guard"** (§9) to
**prototyped in-process**: the proof's exact shape is emitted and verified, the guard
refuses the double-claim, and every refusal row of UVO-0015 §3 that is reachable without a
network is implemented and pinned by a test. **Nothing here is a network**; the networked
version is WP-7 and owner-funded. The registry (`spec/registry.json`) stays at
`not built` — this note does not, and must not, move it.

## 1. What was implemented, by spec section

| UVO-0015 rule | Where | How |
|---|---|---|
| §4 proof shape (XR-2) | `FinalityProof` | the exact five-field canonical-CBOR map `{1: source_domain, 2: source_chain, 3: source_object, 4: consuming_tx, 5: seq}`; the §4 worked example is reproduced **byte-for-byte** and its proof id `376e4b2f…e0c434d9` recomputes |
| XR-1 (emit + verify a proof) | `SourceView::prove`, `SourceView::verify` | in-process only; see §4 for what "without trusting the source operator" still lacks |
| XR-3 (machine-checkable rule; recompute the commitment) | `FinalityRule::LocalRegistry` + `verify_local_registry` | the verifier recomputes `State::commitment()` from the committed state and accepts only if it equals the published head |
| XR-4 / R-7 (no rule ⇒ no source) | `FinalityRule` has exactly one variant | a rule-less source is not constructible; R-7 cannot arise |
| XR-5, XR-8 (guard atomically with the credit) | `Destination::import` | verify first, then one `BTreeMap::insert` writes the `Credit` — the credit *is* the guard record, so neither half can exist without the other; a refusal writes nothing |
| XR-6, XR-7 (guard keyed by source object id, once globally) | `GuardScope` | keyed by `ObjectId` (field `3` of the proof), one shared scope per process; a second claim on the **same or another destination** is refused |
| XR-9 (refuse no/invalid proof, not-final object) | `CrossDomainRefusal::{UncommittedConsumption, DoesNotConsume, NotFinal, UnknownObject, HeadMismatch}` | each is a typed refusal; the guard and destination are untouched |
| XR-10 / R-4 (domain and chain inside the bytes) | `CrossDomainRefusal::{WrongDomain, WrongChain}` | a proof minted for another domain or chain is refused |
| XR-11 / R-8 (no assertion in place of a proof) | by construction | the API accepts only `FinalityProof` values; there is no relayer/keeper/assertion type to pass |
| R-1 (no proof presented) | by construction | the proof parameter is not optional |
| R-2 / R-3 (invalid proof / not final) | see XR-9 row | |
| R-5 (second claim on a guarded object) | `CrossDomainRefusal::Duplicate` | names the source object id and the `Credit` that holds the key |
| R-6 (guard without credit / credit without guard) | by construction | one insert is the whole write |
| INV-20 (object belongs to one domain) | `CrossDomainRefusal::ForeignObject` | an object declaring another domain cannot be final on this source |
| §5 frozen vector | `the_spec_worked_example_is_reproduced_byte_for_byte` | hex + proof id + round-trip |

## 2. The exact shapes

**The proof** (`FinalityProof`): five fields, exactly UVO-0015 §4 —
`source_domain: DomainId`, `source_chain: ChainId`, `source_object: ObjectId`,
`consuming_tx: TxId`, `seq: u64`. Canonical bytes are its wire bytes
(`uvo_format::to_canonical`, keys 1..5 ascending, definite lengths); `proof_id` is
SHA-256 over those bytes. The §4 instance (`[0x10;32]`, `[0x11;32]`, `[0xaa;32]`, tx
`211e0b6e…3e80cbbd`, seq 1000) is pinned byte-for-byte:

```
a5015820101010…100258201111…11035820aaaa…aa045820211e0b6e…3e80cbbd051903e8
proof id: 376e4b2f8e5440344f3d250233216f4fccb050540535475db84fafdfe0c434d9
```

**The guard** (`GuardScope`): `BTreeMap<ObjectId, Credit>`, keyed by the source object
id and nothing else, so the key is identical whichever destination claims. **The
record** (`Credit`) holds destination, source domain, source object, consuming tx,
position and proof id. `Destination::import(proof, source_view)` = verify → refuse if
guarded → one insert. The scope is shared by every `Destination` of the process, which
is how the prototype models §8.3's "consumed once, globally".

**The verification** (local-registry rule, UVO-0007 §2): (1) published head recomputes
from the committed state; (2) proof names this domain and chain; (3) the presented log
is the committed head's applied history (counts and ids must agree — the role
`uvo_storage::Store::read_log` plays); (4) the named object is committed, in this
domain, and spent; (5) the named consuming transaction is in that history and consumes
the object; (6) `seq` is that transaction's 1-based position (the engine bumps
`State.seq` once per applied transaction, so the position is well defined).

## 3. Which freedom the spec left open, and the choice taken

- **No signature — deliberately.** The spec's §4 shape is a commitment value with no
  signature field, and XR-3 says a relayer's or keeper's signature MUST NOT be accepted
  as the proof. The prototype therefore takes **no** signing path at all (the task's
  "if the spec's shape is commitment-based without signatures, follow the spec exactly
  and say so"). The existing `uvo-crypto`/`uvo-hide` path is used only where the shape
  itself demands it — it does not.
- **"Another destination" refusal via one shared guard scope.** The spec says a second
  claim is refused "on B, or on any third domain D — finds the key present" (§4) and
  "once, globally, not once per domain" (XR-6), but leaves the reconciliation of guard
  keys across destinations to the (unbuilt) network layer. The prototype models the
  guarantee with one in-process scope; how separate processes reconcile keys is WP-7.
- **The credit is the guard record.** The engine deliberately has no cross-domain
  instruction (`SETTLE` reserved, GD-0006; a transfer cannot leave its domain, INV-20),
  so §5's literal acceptance assertion ("`State::commitment` on B changes by exactly
  the credit") is only reachable once a settlement instruction exists. The prototype
  models the atomic credit+guard as the single `Credit` insert; when the instruction
  exists, the guard becomes its tombstone and the credit a state transition.
- **The verifier reads the source's committed state and log in-process.** XR-1's
  "without trusting the source operator and without reading the whole history" needs an
  inclusion proof (and the finality bulletin of §9); the prototype is honest that it
  does not achieve it — see §4.

## 4. What is deliberately NOT done

- **No real transport** — no sockets, no threads; both domains live in one process
  (WP-7, owner-funded).
- **No cross-process verification and no PKI** — no independent verifier, no hardware
  key, no validator set, no consensus.
- **No inclusion proof against the head commitment** — the verifier reads the source's
  committed state and applied log directly; a networked verifier needs Merkle/accumulator
  proofs plus the published-head channel (the "finality bulletin" of §9, still unbuilt).
- **No cross-domain move instruction and no cross-domain settlement** — the credit
  mechanics are out of scope (GD-0006 reserves `SETTLE`).
- **No guard reconciliation across processes** — one shared in-process scope only.
- **No external-domain finality adapter** — nothing reads a non-UVO chain's finality
  rule.
- **No change to `uvo-state`, `uvo-storage`, `uvo-execution`, the engine's instruction
  set, the conformance corpus, or the registry.** The prototype lives entirely in
  `crates/uvo-net` and adds no dependency.

## 5. Commands and observed results

Everything below ran in `E:\gh\uvo` on the final bytes — `crates/uvo-net/src/cross_domain.rs`
sha256 `FD795B9DCE48C7206D30C481A7B8ADC8A40EBE748711BF34152A92DBD466B601`. The runs
overlapped sibling wave-B work in the same clone (the workspace was transiently unparseable
while another agent's `crates/uvo-hide/Cargo.toml` edit was in flight); the canonical runs
below were taken after that repair landed, and the mutation probe ran through `job-start`
with its own log so nothing depended on the shared terminal. **Nothing was committed** (the
lead commits).

**The suite — `cargo test -p uvo-net`** (job log
`.copilot-tmp/jobs/20261216-160919-ab8a.log`):

```
running 16 tests
test a_foreign_object_in_the_source_state_is_refused ... ok
test a_log_that_is_not_the_committed_history_is_refused ... ok
test a_proof_for_an_unspent_object_is_refused ... ok
test a_proof_for_another_chain_is_refused ... ok
test a_proof_for_another_domain_is_refused ... ok
test a_proof_naming_an_object_the_source_never_committed_is_refused ... ok
test a_proof_over_an_uncommitted_consumption_is_refused ... ok
test a_proof_whose_transaction_does_not_consume_the_object_is_refused ... ok
test a_proof_with_a_wrong_position_is_refused ... ok
test a_second_claim_naming_the_same_source_object_is_refused ... ok
test a_second_destination_is_refused_by_the_shared_guard ... ok
test a_source_that_cannot_name_the_consuming_transaction_refuses_to_prove ... ok
test a_stale_head_is_refused ... ok
test a_valid_import_is_accepted_and_writes_the_guard ... ok
test the_prototype_is_deterministic_for_the_same_inputs ... ok
test the_spec_worked_example_is_reproduced_byte_for_byte ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

plus, unchanged: `ordering.rs` 7 passed, `signer_seam.rs` 1 passed, doc-tests 1 passed.

**The frozen §4 vector** (inside the suite): `the_spec_worked_example_is_reproduced_byte_for_byte`
reproduces the §4 hex byte-for-byte, recomputes the proof id
`376e4b2f8e5440344f3d250233216f4fccb050540535475db84fafdfe0c434d9`, and round-trips
`FinalityProof::from_bytes`.

**The bounded mutation probe** — the duplication-guard block (the five lines in
`Destination::import` that return `CrossDomainRefusal::Duplicate`) removed once, the focused
suite rerun, then the guard restored from a byte copy
(`.copilot-tmp/jobs/20261216-160703-4907.log` and `.copilot-tmp/probe-cross-domain/probe-log.txt`):

```
guard removed: 28434 bytes -> 28175 bytes
=== focused suite with the guard removed (expect named failures) ===
test a_second_claim_naming_the_same_source_object_is_refused ... FAILED
test a_second_destination_is_refused_by_the_shared_guard ... FAILED
test the_prototype_is_deterministic_for_the_same_inputs ... FAILED
(the other 13 tests ... ok)

thread 'a_second_claim_naming_the_same_source_object_is_refused' panicked:
called `Result::unwrap_err()` on an `Ok` value: Credit { destination: DomainId(2020…),
source_domain: DomainId(1010…), source_object: ObjectId(733bb8b339c65416),
consuming_tx: TxId(df052da612df09f7), seq: 3, proof_id: Hash32(6e65b549c2049c0c) }

test result: FAILED. 13 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out
=== restore the guard byte-exact from the backup ===
sha256 after  : FD795B9DCE48C7206D30C481A7B8ADC8A40EBE748711BF34152A92DBD466B601
restore byte-exact: True
```

(`sha256 before` was the same hash.) The three failures are **exactly** the guard-dependent
tests — the two duplicate refusals and the duplicate half of the determinism test — and each
panic shows the second claim being **credited** (`Ok(Credit{…})`) instead of refused; the
other 13 stay green, so nothing fails for an unrelated reason. After the restore only the
file's mtime was refreshed (no byte changed) so that cargo's fingerprint would rebuild from
the restored content instead of reusing the mutated test binary; the follow-up
`cargo test -p uvo-net` recompiled `uvo-net` and passed 16/16 again.

**Formatting and lints** (final bytes): `cargo fmt -p uvo-net -- --check` reports no diff in
either new file (pre-existing files in the crate were already fmt-divergent and were left
untouched); `cargo clippy -p uvo-net --all-targets` produces **no warning for `uvo-net`**
(job log `.copilot-tmp/jobs/20261216-160954-0265.log`; the warnings it prints belong to
pre-existing code in other crates).

## 6. Files

| Path | State |
|---|---|
| `crates/uvo-net/src/cross_domain.rs` | **new** — the prototype (add to the mutation scope) |
| `crates/uvo-net/src/lib.rs` | module declaration + re-exports only (4 lines) |
| `crates/uvo-net/tests/cross_domain.rs` | **new** — the 16 behaviour tests, one per rule |
| `docs/status/2026-12-16-cross-domain-finality-prototype.md` | this note |

## 7. VERIFIED vs EXPECTED

- **VERIFIED** (commands run, output seen — §5): the §4 vector reproduced byte-for-byte
  and its proof id recomputed; `cargo test -p uvo-net` green with all 16 new test names
  listed (cross_domain 16/16, ordering 7/7, signer_seam 1/1, doc-tests 1/1); the
  guard-removed probe failing by exactly the three guard-dependent tests, each panic
  showing the second claim credited; the restore byte-exact under sha256
  `FD795B9D…` before and after, and green again after a forced rebuild; both new files
  fmt-clean and `uvo-net` clippy-clean.
- **EXPECTED** (reasoned, not measured): that a networked verifier can keep the same
  `verify` semantics with an inclusion proof against the published head instead of
  in-process reads of the committed state and log; that a settlement instruction would
  make §5's "`State::commitment` moves by exactly the credit" assertion literal; that
  the engine's five spend sites are the complete set of consumption instructions (read
  from `uvo-execution/src/lib.rs`, not exhaustively fuzzed).
- **NOT verified**: nothing was run against a network, a second process, a durable
  store or the conformance harness, and no repo-wide mutation re-measurement was run
  (one re-measurement happens later, after all wave-B work — add
  `crates/uvo-net/src/cross_domain.rs` to the mutation scope).
  **Later the same day:** the path IS in the scope (32 files) and the wave's one
  re-measurement ran over it. Its survivors — the `consumes` mirror's EXCHANGE
  arm and its `Burn | Consume | Redeem` arm, the `|| -> &&` inside it, four
  accessor negatives and the same-length-log case — are now killed by the tests
  named in this same file (`an_exchange_leg_consumes_its_own_inputs`,
  `a_consume_instruction_consumes_its_objects`,
  `a_same_length_log_naming_a_stranger_transaction_is_refused`, and the extended
  import test), and the recorded run is transcribed in `docs/mutation-testing.md`.
