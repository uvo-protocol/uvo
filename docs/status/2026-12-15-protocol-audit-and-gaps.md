# UVO protocol audit and gap analysis (2026-12-15)

**Question.** The UVO specification and its reference implementation are the
foundation for the private-cash programme (`E:\gh\uvocash`). Audit them at the
highest level of detail and report what is solid, what is thin, and what a
serious external reviewer would attack.

**Deliverable.** This one file, plus the line that lists it in `docs/README.md`.
The repository was read READ-ONLY for the audit itself; nothing outside those two
files was written, and the audit ran none of the heavy commands.

**Method and evidence.** Read-only inspection plus light static checks. Not run
by design: `cargo test --workspace`, the conformance harness, the mutation gate,
TLC, and `node site/scripts/gen-status.mjs`. Every count and quote below is either
read from a file (tagged VERIFIED-by-read, i.e. the file says it) or inferred
(EXPECTED); no command in the heavy set was executed, so a claim that a suite is
green is the repository's own recorded claim, not a re-measurement here.

Read at length: `AGENTS.md`, `README.md`, `docs/00-master-plan.md`,
`docs/limitations.md`, `docs/invariants-status.md`, `docs/threat-model.md`,
`docs/trust-model.md`, `docs/README.md`, `docs/audit-scope.md`,
`docs/mutation-testing.md`, `docs/performance.md`, `spec/registry.json`,
`spec/README.md`, `spec/execution/instructions.md`,
`spec/foundations/02-state-and-invariants.md`, `spec/value/binary.md`,
`spec/identity/mandates.md`, `spec/consensus/network.md`,
`spec/consensus/finality.md`, `spec/interoperability/cross-domain-finality.md`,
`spec/economy/monetary-models.md`, `governance/DECISIONS.md`,
`governance/LEVELS.md`, `GOVERNANCE.md`, `conformance/README.md`,
`conformance/harness/implementations.json`, `formal/invariants/invariants.md`,
`formal/tla/README.md`, `fuzz/README.md`, `Cargo.toml`, `.cargo/mutants.toml`,
`docs/mutation-latest.json`, and the three codeable/status notes of this build.

Static checks run (all read-only, all cheap):

    (Get-ChildItem crates -Directory).Name                  -> 17 crates
    (Get-ChildItem spec -Recurse -File).Count               -> spec documents
    (Get-ChildItem conformance/scenarios -File).Name        -> 10 scenario files
    Select-String ... conformance.rs -Pattern '"unlock"'    -> absent as a scenario op
    Select-String ... invariants.rs -Pattern '^fn inv\d\d_' -> 40 invariant test fns
    Select-String crates -Pattern 'unsafe_code'             -> forbid in every crate
    Select-String crates -Pattern 'f64|f32'                 -> none in crate sources
   grep for unfinished-work macro calls and hard panics in crates/**
      -> only doc-comment examples and inline #[cfg(test)] assertions

Sizes: `crates/**/*.rs` about 853 KB; `spec/**` about 348 KB; `docs/**` 66 files,
about 1.34 MB.

---

## 1. Verdict in one paragraph

UVO Genesis is an unusually well-disciplined small protocol core. The
deterministic engine, the canonical codec, the 20 invariants with paired
tests, the frozen conformance corpus with three independent implementations, the
mutation gate at zero survivors, and four bounded TLA+ models together make a
credible *specification-and-reference-implementation* artefact that is honest
about its own limits to a degree rare in this space. What it is **not** is a
deployable system: it issues nothing, runs no network, holds no key in hardware,
proves no invariant, and has never been audited. The distance is not hidden - the
repository names it in `docs/limitations.md`, `docs/trust-model.md` and
`governance/LEVELS.md` - and that honesty is itself the strongest part of the
case. The weakest part is the gap between the *frozen vectors* and the
*security-critical path*: signatures, identity and crypto are modelled away in the
conformance harness, so the one layer a cash system lives or dies on is the one
layer the differential gate does not touch.

Maturity against `governance/LEVELS.md`: **Met 1, 2, 3, 4, 11; Not met 5, 6, 7, 8,
9, 10.** The chosen finish line is "Genesis-complete + Standard-Ready for the
frozen vector set". Levels 5-7 (Distributed, Interoperability, Security) are the
ones the private-cash programme will need and the ones this repository cannot
reach alone.

---

## 2. What is solid

Verified by read unless marked otherwise.

1. **Deterministic core.** `uvo-execution::apply` is a pure `(State, Tx,
   AuthReport) -> Result<State, Rejection>`. No clock, no I/O, no randomness, no
   float. Sixteen instructions are implemented as sixteen appliers
   (`apply_issue`, `apply_transfer`, `apply_delegate`, `apply_revoke_mandate`,
   `apply_bind_identity`, `apply_lock`, `apply_unlock`, `apply_lease`,
   `apply_pledge`, `apply_lend`, `apply_attest`, `apply_prove`, `apply_burn`,
   `apply_consume`, `apply_redeem`, `apply_exchange`). Only the name `SETTLE`
   stays reserved and unbuilt, deliberately (`GD-0006`).
2. **Exact integer economics.** `Quantity(u128)`, checked arithmetic, no
   floating point anywhere in any crate source (grep clean). Economic amounts
   cannot round.
3. **One canonical encoding, strictly enforced.** `uvo-format` is a
   deterministic-CBOR profile (RFC 8949 4.2.1 plus UVO's own 4.2.2 answers) whose
   decoder refuses non-canonical input: 20 rejection cases in
   `conformance/vectors/rejections.json` (non-shortest integers, indefinite
   lengths, unsorted/duplicate keys, floats, tag-2 bignum misuse, trailing
   bytes, negative bignum). The encoder/decoder agreement is pinned by
   `crates/uvo-format/tests/properties.rs`.
4. **Twenty invariants, each with a positive and a negative half.** All 20 rows
   of `docs/invariants-status.md` name both; 40 `invNN_*` test functions exist in
   `crates/uvo-execution/tests/invariants.rs` in a file of 160 test functions.
   The negative half is validated by the mutation gate (see 6).
5. **A real differential corpus.** `conformance/vectors/` (3 files: encoding,
   encoding-bodies, rejections) plus `conformance/scenarios/` (10 files). Eight
   implementations are registered in
   `conformance/harness/implementations.json`: the Rust reference, three
   independent implementations (`independent-js`, `independent-go`,
   `independent-python`) that import no `uvo-*` crate, three SDK codec bindings
   (`sdk-node`, `sdk-python`, `sdk-go`, restricted to `encoding` and
   `rejections`), and `uvo-transport` for its own `net-refusals` kind. The gate
   `node conformance/harness/run.mjs --require-complete` requires at least two
   implementations.
6. **Mutation testing at zero survivors, wired as a blocking gate.** Recorded in
   `docs/mutation-latest.json` (sha `b6b4c073`, `scopeFiles` 26): 1462 mutants,
   1265 caught, 197 unviable (the "replace body with Default" mutator where the
   return type has no `Default`), 0 missed, 0 timeout. Three out-of-workspace
   surfaces (`benchmarks` 82, `sdk/wasm` 57, `fuzz` 10) likewise report none.
   Exclusions are of two stated kinds (provably equivalent; unreachable on the
   host the gate runs on), each carrying its reason.
7. **Four bounded TLA+ models, TLC-gated and mutation-proven.**
   `UvoTransition` (twelve of the twenty invariants over the reachable states of
   an abstraction covering all sixteen instructions), `UvoOrdering` (one
   agreement round, quorum intersection), `UvoHotstuff` (the direct 3-chain
   commit rule, `GD-0019`), `UvoPartition` (NR-17..NR-19). `scripts/check-formal.mjs`
   runs TLC over all four and fails if a config's invariant list shrinks.
8. **Five fuzz targets with a seeded corpus** (`canonical_decode`,
   `transaction_decode`, `scenario_apply`, `state_commitment`,
   `storage_roundtrip`), each asserting a property rather than merely
   non-panicking.
9. **A durable store with a commitment-verified open.** `uvo-storage` replaces
   the state atomically (temp file, `sync_all`, one `rename`), derives the
   commitment from the bytes that survive, re-verifies on `open_checked`, takes
   an exclusive single-writer claim released on drop, and `break_lock` refuses a
   live holder.
10. **Honesty as a first-class surface.** `docs/limitations.md`,
    `docs/threat-model.md`, `docs/trust-model.md`, `docs/invariants-status.md`
    and `governance/LEVELS.md` are conservative, specific, cross-referenced, and
    correct about the absence of a network, an audit, a proof and a monetary
    policy. Nineteen decision records exist under `docs/decisions/`.

---

## 3. What is thin

1. **No third-party audit** of this code, of HIDE, or of the upstream crypto
   crates. Stated plainly (`docs/limitations.md`; `docs/audit-scope.md` is a
   scope, not an engagement).
2. **No proofs.** No invariant is marked *proven*; the TLA+ models cover twelve
   of twenty invariants as bounded abstractions and do not refine the Rust. They
   deliberately exclude cryptography, money precision, the HIDE identity log,
   lock/lease/loan expiry (no clock), mandate expiry/scope, and multi-owner
   transfers.
3. **No hardware key protection.** Keys are software seeds, exportable through
   the adapter (`Device::seed`, `Device::from_seed`). The `DeviceSigner` trait is
   a substitution seam, explicitly *not* a non-extractability guarantee
   (`docs/limitations.md`; `GD-0017` decides the platform, nothing is built).
4. **No transparency service or witness.** The Merkle/checkpoint/witness
   *verifiers* exist in HIDE; nobody operates a log. "A log without a witness is
   a promise, not a proof."
5. **No consensus, no network, no cross-domain finality.** `crates/uvo-transport`
   is a conforming-peer *foundation*; `crates/uvo-net` is a loopback one-round
   prototype; `crates/uvo-hotstuff` is an in-process model of the commit rule.
   **[Corrected 2026-12-16, fourth pass, GD-0023: the foundation now binds a real
   socket over loopback and the named protocol's driver runs over it, and the
   cross-domain proof crosses a socket too - but nothing is deployed, no discovery
   or synchronisation over a wire exists, no value moves between domains, and the
   section-4 rows and `docs/limitations.md` carry the corrected wording.]**
6. **No clock.** `Transaction.timestamp` is caller-supplied; the engine cannot
   tell good time from bad. Expiry (INV-16) and lock/lease/loan terms are only as
   trustworthy as the field. This is a documented design property, not a defect,
   but it is a permanent trust boundary.
7. **The conformance harness never exercises signatures.** Signatures are
   *modelled* ("a signer is verified unless marked otherwise"), because
   re-implementing ML-DSA-65 is out of scope. The frozen surface therefore
   covers the deterministic arithmetic and the codec, not the hybrid-signature
   path, identity, or any cryptography.
8. **The escrow protocol is built but not in the frozen corpus.** `crates/uvo-escrow`
   (`GD-0013`) composes existing instructions; it has behaviour tests and is in
   the mutation scope, but no scenario file and no second implementation
   reproduces it, and there is no `uvo escrow` CLI digest the way `uvo net-prototype`
   has one.
9. **The choice scenario runner does not exercise `Unlock` or `RevokeMandate`.**
   The op switch in `apps/uvo-cli/src/conformance.rs` has arms for identity,
   issue, transfer, delegate, lock, burn/consume/redeem, exchange, lease, pledge,
   lend, attest, prove - verified absent for `unlock` and `revoke_mandate` - so
   two of the sixteen transitions have no frozen scenario even though the engine
   implements them.
10. **Unbounded state.** The spent tombstone (`ObjectState::Spent` kept in
    `objects`) and the `applied` set grow without bound. The benchmark's
    `state_growth.bytes` rows grow linearly (about 256 KB per 1000 objects) and
    carry tolerance 0; there is no compaction or archive design.
11. **Identity creation is free and self-authorised.** A first `BindIdentity` is
   accepted when one declared device signed it; no attestation, no cost, no
   Sybil resistance, no key-to-person binding. Fine for a local lab; fatal for a
   public profile.
12. **One signature suite, no demonstrated agility.** Suite 1 (hybrid Ed25519 +
   ML-DSA-65) is the only one; the registry can add a suite id but there is no
   second suite to migrate to, and the combiner is UVO/HIDE's own construction,
   not a standardised scheme.

---

## 4. Spec to code to vector coverage

The normative documents live under `spec/<topic>/<file>.md`; there is no
`spec/UVO-*.md` filename convention - the id (`UVO-000N`) is in the registry and
in each document header. Nineteen registry entries; 13 are `build: implemented`,
2 `partial`, 3 `not built`, 1 `n/a`.

| Spec | Subject | Code (crate / symbol) | Frozen vector or test | Coverage verdict |
|---|---|---|---|---|
| UVO-0000 | vision / scope | none (scope document) | n/a | n/a by design |
| UVO-0001 | value model, value object | `uvo-value`, `uvo-types` | `encoding.json`; `uvo-value` tests | code + vector |
| UVO-0001b | state, transition, 20 invariants | `uvo-state`, `uvo-execution::apply` | `scenarios/invariants.json`; `tests/invariants.rs` | code + vector + tests |
| UVO-0002 | canonical CBOR | `uvo-format` | `encoding.json`, `rejections.json`, `properties.rs` | code + vector (strongest) |
| UVO-0006 | objects, rights, owned-vs-shared | `uvo-value`, `uvo-ownership`, lock/lease/pledge/lend appliers | `lock`, `lease`, `pledge`, `lend` scenarios | code + vector |
| UVO-0003 | identity and ownership | `uvo-hide`, `uvo-state` | identity ops in scenarios; `uvo-hide/tests/uvo_signature_vector.rs` | code; **no conformance vector** for the signature |
| UVO-0004 | HIDE integration profile | `uvo-hide` (pinned `hide-* =0.10.0`) | `uvo-hide` tests only | code; **no conformance vector**; cross-repo vector only proposed |
| UVO-0009 | AI mandates | `uvo-authority`, `uvo-execution` | `delegate` ops in scenarios; `uvo-authority` tests | code + vector (single + chained via tests) |
| UVO-0005 | instruction set (sixteen) | `uvo-transaction`, `uvo-execution` | `encoding-bodies.json` + 10 scenarios | code; **`Unlock`/`RevokeMandate` not in the runner**; `SETTLE` reserved |
| UVO-0005b | determinism | `uvo-execution::apply` | `scenario_apply` fuzz; determinism tests | code + test |
| UVO-0010 | economic domains | `uvo-execution` domain gate | domain tests; scenario ops | code + test; cross-domain unbuilt |
| UVO-0007 | finality / conflict | `uvo-storage` (local finality); `uvo-hotstuff`, `uvo-net::wire` (the 3-chain rule, driven) | `uvo-net/tests/ordering.rs`, `tests/wire.rs`, `tests/wire_process.rs`; `UvoOrdering.tla`, `UvoHotstuff.tla` | local + a driver over real loopback sockets (GD-0023); **not deployed**; `build: partial` |
| UVO-0008 | network foundation | `uvo-transport` (foundation + `stream` socket), `uvo-net::wire` | `crates/uvo-transport/vectors/net-refusals.json`; `tests/stream.rs`, `tests/wire.rs`, `tests/wire_process.rs` | foundation + socket + driver; **no discovery, no synchronisation over a wire, no deployment** (GD-0023); `build: partial` |
| UVO-0012 | exchange, escrow, settlement | `uvo-execution::apply_exchange`; `uvo-escrow` | `exchange` scenario; `uvo-escrow/tests/escrow.rs` | exchange vectorised; **escrow not in corpus**; external rail absent |
| UVO-0015 | cross-domain finality | `uvo-net::cross_domain` | `uvo-net/tests/cross_domain.rs`, `tests/wire_cross_domain.rs` | code + tests, and the proof and its log cross a real socket (GD-0023); **no frozen vector, no inclusion proof, no move**; `build: partial` |
| UVO-0011 | monetary models | substrate only (`uvo-value`/`state`/`execution`) | none | policy **unchosen by decision** (`GD-0016`) |
| UVO-0018 | economic simulation | `uvo-sim` | `uvo-sim/tests/simulation.rs` | code + test |
| UVO-0018b | accounting profile | `uvo-accounting` | `uvo-accounting/tests/journal.rs` | code + test |
| UVO-0019 | registry | `scripts/check-spec-status.mjs` | `spec-status` gate | code + gate |

**Spec statements with code but no frozen vector.** The HIDE hybrid signature and
identity (UVO-0003/0004) - code and a Rust KAT exist, but the differential corpus
models signatures away, so no second implementation reproduces them. The mandate
delegation **chain** (UVO-0009): the engine walks the whole chain
(`resolve_delegation_chain`, `verify_delegation_chain_unsigned`) and the authority
crate tests it, but the frozen scenarios do not drive a multi-hop chain through a
second implementation. The escrow protocol (UVO-0012): code plus behaviour tests,
no scenario.

**Spec statements with neither code nor vector.** All of UVO-0015 (per-domain
finality proof, duplication guard keyed by source object id, cross-domain move),
all of UVO-0008's normative peer requirements beyond the in-process foundation,
UVO-0007's consensus, and UVO-0011's monetary policy (deliberate).

**ONE caveat to this table.** `apps/uvo-cli/src/conformance.rs` has no
`unlock`/`revoke_mandate` op, so a reader who equates "the instruction is
implemented" with "the instruction appears in a vector" will be wrong for two of
sixteen names.

---

## 5. Invariants INV-01..INV-20: which are one-sided

Two levels, and the answer differs.

**At the Rust test level: none is one-sided.** All 20 rows of
`docs/invariants-status.md` name a positive and a negative test, and 40 `invNN_*`
functions exist (20 pairs). The mutation gate is the mechanism that makes the
negative half load-bearing: a guard removed and the test still green is a
survivor, and the record reports zero.

**At the formal-model level: three have a negative half that is not
independently observable**, and the repository states two of them itself
(`formal/invariants/invariants.md`):

- **INV-02** (no double-spend). Removing Transfer's spent-guard admits
  re-consumption, but the outputs then add supply against no issue, so
  `Inv01Conservation` trips first. INV-02's own model falsification is coupled to
  INV-01.
- **INV-14** (assets of different issuers are distinct). Removing the
  asset-equality guard trips INV-01 first; the independent falsification of
  INV-14 is not isolated. (This is the row the codeable-gap list calls out as an
  open fix.)
- **INV-20** (cross-domain migration). Removing the Transfer-side domain guard
  alone produces no counterexample, because the Issue-side domain guard prevents
  a foreign-domain object from existing; removing *that* trips INV-20. The
  Transfer guard is defence-in-depth whose removal is not separately observable.

**Model-absent (not one-sided, but uncovered by the model):** INV-16 (expiry)
needs a clock the model does not carry, and mandate scope beyond the limit is
reduced away; INV-05/INV-06 (Rust determinism/atomicity), INV-07 (hash-linked
id), INV-11 (unsigned quantity) and INV-15 (canonical CBOR) are properties of the
implementation, the type system or the codec, so they are covered by Rust tests
and the codec property suite rather than by the transition model. INV-19 is the
accounting restatement of INV-01.

**One additional nuance a reviewer will raise.** INV-20 is *tested* only for its
refusal half (an object whose domain differs is refused). The mechanism it
references - value crossing domains through a specified burn/mint plus a
per-domain finality proof - is not built, so INV-20 currently pins that the door
is closed, not that the specified door exists.

---

## 6. Formal, fuzz, mutation, independent implementations: proven vs claimed

| Surface | Claimed | What is actually established |
|---|---|---|
| TLA+ `UvoTransition` | "twelve of twenty invariants, all sixteen instructions" | TLC finds no error over the reachable states of a bounded abstraction. It is a model, not a refinement of the Rust. INV-02/INV-14/INV-20 negatives are coupled (section 5). |
| TLA+ `UvoOrdering` | "quorum-intersection safety, one round, n=4" | A bounded single-round model of `crates/uvo-net`. Not a protocol, not multi-round, no reorg. |
| TLA+ `UvoHotstuff` | "the direct 3-chain commit rule" | A bounded (`n=4`, 44560 states) model of the commit *rule* only: no pipelining, view change, leader election, responsiveness, liveness, message loss, asynchrony, or HIDE signatures. |
| TLA+ `UvoPartition` | "NR-17..NR-19" | A bounded model; partition protection is closed by the quorum rule, not by a mechanism on the wire. |
| Fuzzing | five targets, seeded corpus | Bounded smoke runs by the repo's own wording; "a bounded run is a smoke test, not a proof". |
| Mutation | 1462 generated, 0 survivors | That no *simple edit* of the 26 files goes unnoticed by the current tests. Not a correctness claim. Scope excludes `tests/` (the oracles) and platform-plumbing mutants (a stated coverage gap). |
| Independent implementations | three independent (JS, Go, Python) | Three languages, no `uvo-*` import, agreeing on every frozen vector. They **model** signatures; they do **not** re-implement crypto. Independence is cross-language, not cross-team (section 7). |
| SDK harnesses | three registered | Codec only (`encoding` + `rejections`), by design; they run no economic scenario. |

---

## 7. What a serious external reviewer would attack

Ranked by how much damage the attack could do.

1. **"Independent" is cross-language, not cross-team.** The JS and Python
   implementations share near-identical comments and structure
   (`independent-js/run.mjs` and `independent-python/run.py` open with the same
   paragraphs). Three implementations by one author from one reading share one
   misreading; the only truly separate artefact is the Rust reference, which is
   the thing under test. A reviewer will ask for an implementation written from
   the *specification alone* by a party that did not read the reference - and for
   a differential derivation test that re-derives every id from an independent
   formula.
2. **The security-critical path is outside the frozen corpus.** Signatures,
   identity and crypto are modelled away, so the differential gate never runs
   HIDE or the hybrid verifier. A cash system's life is in that path.
3. **No audit, no proof, software keys.** No invariant is proven; the audit is a
   scope, not a report; the seed is exportable. These three are the top of
   `docs/limitations.md` and they are not engineerable away inside this repo
   alone.
4. **The model can't fail on INV-02/INV-14/INV-20 alone.** See section 5. A
   reviewer reading `formal/invariants/invariants.md` will note that three
   negatives are coupled and ask why the model was not shaped so each falsifies
   independently.
5. **Self-authorised identity, no Sybil resistance, no key-to-person binding.**
   For a public profile this is the whole ball game; the repo says so, but a
   reviewer will press on whether the *specification* even has a hook for it
   (it has an admission-rule sentence in UVO-0007, not a mechanism).
6. **The clock is caller-supplied.** Expiry, mandate windows and lock/lease/loan
   terms are only as good as an untyped `u64` field. Nothing in the engine can
   reject a stale or future timestamp.
7. **Unbounded state.** Spent tombstones and the applied set grow forever; no
   compaction, archive or snapshot-pruning design. The benchmark pins growth
   deterministically, which is honest, but honest linear growth is still growth.
8. **Documentation drift a reviewer will find quickly.** Three concrete
   inconsistencies, all small, all real (VERIFIED-by-read):
   - `AGENTS.md:48` and `README.md:40` say "11 Rust crates"; there are 17 crate
     directories. The two files were not updated as crates were added.
   - `docs/mutation-testing.md` says "Runtime: 16m for the whole 26-file scope"
     and, in the same section, quotes the verbatim summary "1462 mutants tested
     in 49m"; `docs/mutation-latest.json` records `"runtime": "49m"`. The 16m is
     a leftover from the earlier 18-file run.
   - `docs/status/2026-12-15-codeable-gap-inventory.md` row A9 says mandate
     evaluation is single-hop and that `apply` never walks the chain, while
     `docs/limitations.md` (same date) says the engine "now walks the whole
     delegation chain" - and the code does (`resolve_delegation_chain`,
     `verify_delegation_chain_unsigned`). A9 is stale.
   None are correctness bugs; together they say "no gate checks the prose for
   freshness", which is exactly the axis a serious reviewer probes.
9. **Specification surface vs deployment surface.** The repo issues nothing,
   deploys nothing, operates nothing. `GD-0018` places the coin in a separate
   repository (`E:\gh\uvocash`), and `docs/limitations.md` is explicit that
   nothing here is evidence about that programme. A reviewer must not read a
   green conformance gate as "a cash system works".
10. **Two of sixteen instructions are not in the frozen scenarios**
    (`Unlock`, `RevokeMandate`), and the escrow protocol is not in the corpus at
    all. The claim "the engine implements sixteen instructions, all vectorised"
    is, precisely, "fourteen are reachable through the scenario runner".

---

## 8. Ranked new ideas to lift the protocol

Each entry: what it buys, what it costs, and CODEABLE-NOW (in this repository,
no external party needed) vs BLOCKED (and on whom). Ranked by value.

1. **Put the signature path inside the verified surface: a frozen hybrid-signature
   KAT.** Add a fixed test key, fixed message, fixed context and expected
   signature to the conformance corpus, and have the Rust reference verify it
   end-to-end. *Buys:* the one layer the gate currently models away becomes
   checked; a codec or combiner regression is caught by a vector, not only a unit
   test. *Costs:* a fixed test key in-tree (clearly a vector, never a secret) and
   a small runner change. **CODEABLE-NOW** for the in-repo KAT; the cross-repo
   HIDE vector is BLOCKED on HIDE.
2. **Extend the scenario runner and corpus to `Unlock`, `RevokeMandate` and the
   escrow protocol.** Add `unlock`, `revoke_mandate` and an `escrow` scenario,
   and make the three independent implementations run them. *Buys:* closes the
   one honest hole in the frozen set; escrow becomes reproduced by a second
   implementation. *Costs:* ripple across `apps/uvo-cli/src/conformance.rs`, the
   three independent implementations, new scenario files, `limitations.md` and
   `conformance/README.md`. **CODEABLE-NOW.**
3. **Isolate the coupled model negatives (INV-02, INV-14, INV-20).** Shape
   `UvoTransition.tla` so each guard's removal trips its own invariant (e.g. a
   dedicated ghost for spent-consumption and for class-mixing). *Buys:* removes
   the "three negatives are not independently falsifiable" attack; strengthens
   the model's authority. *Costs:* model surgery plus re-running TLC and updating
   `formal/invariants/invariants.md`. **CODEABLE-NOW.**
4. **A reorganisation property for the model.** Add a depth-N fork model (a
   branch that loses) and state that no committed transaction is later reversed.
   *Buys:* the ledger's differentiator gets a machine-checked reorg-safety
   statement rather than a single-round one. *Costs:* a new TLA+ module + config
   + gate entry + coverage note. **CODEABLE-NOW.**
5. **Kani harnesses for the codec and the parser.** The master plan names Kani;
   no harness exists. *Buys:* bounded-model-checked proof (not test) that the
   canonical codec round-trips and that the decoder's bounds hold. *Costs:*
   authoring the harness is **CODEABLE-NOW**; running it is **BLOCKED** on Kani
   being installed on the machine (environment).
6. **A device-backed `DeviceSigner` behind the existing seam.** Implement the
   trait over a platform keystore / HSM client and add a compile-time and
   behavioural test that the key never crosses the seam. *Buys:* turns the seam
   from a substitution point into the start of the non-extractability criterion;
   the hybrid-split constraint (`docs/status/2026-12-13-hybrid-split-designs.md`)
   is already measured. *Costs:* the trait impl and tests are **CODEABLE-NOW**;
   a real non-extractable key is **BLOCKED** on hardware (`GD-0017`, OWN-5).
7. **A transparency-log witness client.** Consume HIDE's verifiers to verify a
   checkpoint plus a co-signing witness and to detect a split view. *Buys:*
   closes the "promise, not a proof" gap on the client side. *Costs:* the client
   is **CODEABLE-NOW**; operating a log and a witness is **BLOCKED** (OWN-6).
8. **A `TimeSource` seam and a documented clock policy.** Replace the raw
   `timestamp: u64` trust boundary with an explicit, testable interface and a
   written policy for who supplies time per profile. *Buys:* makes the largest
   permanent trust assumption visible and testable; de-risks INV-16. *Costs:* a
   specification change plus ripple into `uvo-transaction`/`uvo-execution` and
   the profiles in `trust-model.md`. **CODEABLE-NOW** (design + impl); the
   *choice* of clock authority is OWNER.
9. **State-growth control.** Design and implement commitment-preserving
   compaction of spent tombstones and a bounded applied set (with a snapshot
   anchor). *Buys:* addresses unbounded growth before it becomes a deployment
   blocker; keeps the benchmark's deterministic size rows meaningful. *Costs:*
   touches `uvo-state`/`uvo-storage`, the commitment derivation and every test
   that assumes tombstones persist. **CODEABLE-NOW.**
10. **A cross-domain finality-proof prototype (the differentiator).** Implement
    a per-domain finality proof and a duplication guard keyed by source object id
    as an in-process, single-machine prototype over `uvo-state::commitment`.
    *Buys:* closes the largest historical loss class at the design level and gives
    UVO-0015 code to review. *Costs:* large; the prototype is **CODEABLE-NOW**,
    the networked version is **BLOCKED** (WP-7, owner-funded).
11. **A differential id-derivation test and a second-author request.** Add a
    property test that re-derives every id (`asset_class_id`, `object_id`,
    `lock_id`, `tx_id`, `mandate_id`) from an independent formula and compares;
    and formally request one implementation written from the spec alone.
    *Buys:* weakens the cross-language-not-cross-team attack. *Costs:* the test
    is **CODEABLE-NOW**; a genuinely separate author is **BLOCKED** (OWNER).
12. **Reconcile and gate the prose.** Fix the crate count in `AGENTS.md`/`README.md`,
    the runtime figure in `docs/mutation-testing.md`, and the stale A9 row; then
    add a gate that derives the crate count from `crates/` and compares it with the
    prose, and that checks a status note's tree/sha against the record. *Buys:*
    closes the "the docs are not checked" attack and prevents the next drift.
    *Costs:* small, mechanical. **CODEABLE-NOW.**
13. **A `uvo escrow` CLI command with a frozen digest.** Mirror `uvo net-prototype`
    so the escrow protocol is demonstrable from the CLI and pinnable byte-exact.
    *Buys:* the built escrow half becomes observable and regression-pinned.
    *Costs:* a subcommand + a digest test. **CODEABLE-NOW.**
14. **Harden the mutation guard against record drift.** Extend
    `scripts/check-mutation-doc.mjs` to refuse when a scope file changed after the
    recorded sha, and `check-mutant-scope.mjs` to require an entry for any new
    crate (it already refuses a crate that is neither examined nor excused).
    *Buys:* the record can no longer describe a tree it does not match. *Costs:*
    a small script change plus a self-test fixture. **CODEABLE-NOW.**
15. **An operator-grade audit log and safe-mode.** Add an append-only, hash-chained
    log over applied transactions and a safe-mode gate for administrative
    actions. *Buys:* a prerequisite for any operated or bank profile; makes
    operational behaviour reviewable. *Costs:* moderate; touches `uvo-storage`
    and the CLI. **CODEABLE-NOW.**
16. **Publish the honest surface.** Render `limitations.md`, the decision
    records and the threat/trust models into the documentation site so the
    audit trail is externally citable and does not depend on reading the repo.
    *Buys:* turns internal honesty into a public, checkable claim. *Costs:*
    small; the site and its status generator already exist. **CODEABLE-NOW.**

---

## 9. Fix plan / next step

Highest value first, all in this repository:

1. Idea 1 (frozen signature KAT) - closes the biggest coverage hole in the frozen
   gate.
2. Idea 2 (scenario runner + escrow scenario) - closes the second.
3. Idea 3 (model negatives) and idea 4 (reorg property) - close the formal
   attacks.
4. Idea 12 (prose reconciliation + gate) - closes the documentation-drift attack
   cheaply and permanently.
5. Then idea 8 (clock seam) and idea 9 (state growth), which are the two
   structural items a funded programme will hit next.

Everything else on the list is real but non-blocking. The items that stay BLOCKED
on a party outside this repository - the cryptographic audit (OWN-5), the
operated transparency log (OWN-6), the hardware key (OWN-5 / `GD-0017`), the
genuinely separate second author, and any monetary policy (OWN/counsel) - are
already named, with conditions, in `governance/DECISIONS.md` and
`docs/audit-scope.md`, and are not engineering work.

**Bottom line for the private-cash programme.** This specification is a sound
substrate: the value model, the codec, the instruction set and the invariants are
implemented, vectorised and conservative about what they claim. No part of it is
a cash system, and the layer a cash system stakes everything on - identity,
signatures and keys - is the layer that is modelled in the conformance corpus and
unaudited in reality. The programme should treat the deterministic core as
frozen-and-trustworthy-for-its-scope, and treat the cryptographic and network
layers as greenfield work with their own audit, their own key custody and their
own tests, not as inherited from this repository.

## 10. Status of this list (2026-12-16)

This section was added the day after the audit, when the report was committed. The
audit's numbers are 2026-12-15 numbers and are not rewritten; what follows is what
moved since, and where each ranked item stands, so a reader does not mistake the
list above for the current queue.

**Added 2026-12-16, second pass: items 1 and 2 are now implemented here, and item
12 is half done.** **Third pass, later the same day: every codeable item is now
closed in this repository** - items 3, 4, 5, 11 and 12 in Wave A, items 6, 8, 9,
10, 13 and 15 in Wave B - and the remainder is blocked outside this repository
with a named owner. What follows in this paragraph is the state as first written;
the entries below it record what landed after.

**Fourth pass, 2026-12-16 (GD-0023): the network column moved from "modelled" to
"runs over a real socket", and nothing was deployed.** `crates/uvo-transport/src/stream.rs`
binds a TCP socket over **loopback** and runs the NR-5 mutual challenge-response
over it; `crates/uvo-net/src/wire.rs` runs chained **HotStuff** over those sockets
- blocks, signed block votes, certificates carrying the signed votes themselves,
a view change past a silent leader and a refusal when no quorum forms - with
`uvo-hotstuff`'s direct 3-chain rule committing. It is also measured across
carriers: four threads and four **processes** agree on one state, one tip and one
commit log with the same report digest (`cargo test -p uvo-net`), and the CLI
carries a `uvo net --tcp` mode with frozen stdout. That corrects two rows of
section 4 below (UVO-0007 and UVO-0008: `partial`, driven, still not deployed) and
item 5 of section 3 (`crates/uvo-transport` now binds a socket; discovery,
synchronisation over a wire and deployment still do not exist), and it moves the
cross-domain row from "neither code nor vector" to code + wire test (UVO-0015:
`partial`; verification replays the source's log, so there is still no inclusion
proof and no cross-domain move). Levels 5 and 6 remain **Not met** for exactly
those missing halves, and `docs/limitations.md` says so in the same commit
(`docs/status/2026-12-16-wire-transport-and-driver.md`).

Nothing else in items 3-14 had been implemented in THIS repository at that first
pass, with one exception recorded in its own entry below (item 12's README half).
The later passes are the Wave A and Wave B paragraphs near the end of this
section. The work that
landed in the meantime is in the sibling implementation repository
(`E:\gh\uvocash`, the private-cash programme's own tree), which is the subject of
section 4 rather than of this audit's coverage: the wire size budgets are now
derived by a gate that parses the specification (it found and fixed a real
contradiction in the framing totals), the signing mode is explicit with a
deterministic entry point that takes its entropy as an input, the crate layering
inversion is gone into a leaf crate with a gate that pins the edges, the wire
decoder names the field a wrong type sat at, coin selection has a stated step
budget, the hiding prover takes its entropy as an input, the Swift binding
compiles, links and runs with a gate replaying the seed vector through it, the
Android surface has a contract and locale gates, and one vector that no client
surface replayed (the merchant service's off-ramp cases) is now replayed by two of
them, each with a mutation or revert proof recorded. Those are the uvocash rows,
not this list.

### Item 1 - DONE, with one deliberate deviation from its letter

`crates/uvo-crypto/tests/signature_kat.rs` freezes a public test seed, the
verifying key it derives, a 32-byte message, the transaction context and the
hybrid signature over them, and drives them through the verifier `uvo-hide`
registers for suite 1, resolved through `uvo-crypto`'s registry. Six tests: the
frozen signature verifies through the real path, the deterministic signer
reproduces the frozen bytes, and four negatives prove the message, the context,
either half of the signature and the public key are each load-bearing. The seed
is public test material, and the file's header states its provenance (generated
once with this repository's own `Device::from_seed` plus `Device::sign`).

The deviation: idea 1 asked for the values "in the conformance corpus". They are
frozen in the crate test instead, because every file under `conformance/` is fed
to each registered implementation, and the three independent ones model
signatures rather than re-implementing ML-DSA-65 - so a corpus file could be
replayed by one of the four and would have to be excused for the other three,
which weakens what the corpus means. The reason is written in the KAT's own
header. Measured: `cargo test --workspace` exits 0 with all six tests listed as
passed.

### Item 2 - DONE for `Unlock` and `RevokeMandate`; escrow deliberately deferred

Two frozen scenarios, replayed by all four core implementations, with their
refusals: `conformance/scenarios/unlock.json` (the owner opens its own lock; a
stranger refused `NotLockOwner`; an unknown lock `LockNotFound`; a lease released
by the lessee and never by the owner, INV-13; the same for a pledge; unlock-again
`LockNotFound`) and `conformance/scenarios/revoke_mandate.json` (principal-only,
the agent refused `NoAuthority`; `MandateMissing`; the delegated spend refused
after revocation while the owner's own signature still lands; a repeat revoke
accepted by the engine's idempotent path, which is its semantics as it stands,
pinned here rather than assumed). The runner records the lock a `lock`, `lease`
or `pledge` places and the mandate a `delegate` grants, so `unlock` and
`revoke_mandate` name one by the op that made it or by an embedded id, and the
three independent implementations grew the same two ops with their own
derivations.

Measured: the differential harness with `--require-complete` reports
`CONFORMANCE OK` over 15 vector files (12 scenarios and 3 encoding/rejections
files) and 8 registered implementations, each of the four core implementations
passing 15/15. Together the scenarios now reach all sixteen instructions.

Escrow is NOT in the slice, deliberately: `crates/uvo-escrow` composes engine
instructions and adds none of its own, the CLI has no `escrow` command, so no
scenario can drive its plan. `conformance/README.md` records that under what the
vectors do not cover, and item 13 (a `uvo escrow` command) is what would make it
drivable.

### Item 12 - DONE: the README is corrected and the gate exists, with the AGENTS.md line as a pending entry

The drift idea 12 names was real and measured: `README.md` said `11 crates` where
`crates/` holds 17, and its layout tree listed two of the three independent
implementations. Both corrected here. `AGENTS.md` carries the same two drifts and
is trust surface (it needs an owner ticket), so it is NOT edited: the exact
replacement text and the measurements are filed as
`~/.copilot/rules/proposals/UVOAGENTSLAYOUTCOUNTS20261216.proposal.json`.

The gate half is `scripts/check-crate-count.mjs`, a step of `scripts/verify.mjs`.
It derives the crate count from `crates/` and the implementation count from
`conformance/implementations/`, compares them with the prose, and carries the two
`AGENTS.md` statements as EXPLICIT pending entries naming the proposal - an entry
FAILS WHEN STALE, so the moment the owner applies the proposal the check refuses
to pass until the exemption is deleted. That middle position is the honest one: a
gate that tolerates a wrong line forever is not acceptable, and a gate that fails
while the line cannot be fixed is not either. Its `--self-test` covers seven
fixtures (README matching, README drifted, pending present, pending stale, a value
that is neither, a statement gone, the derivation itself); one expectation was
broken and observed failing before being restored, and the real run exits 0 with
the two pending statements named in its output.

### Item 14 - ALREADY DONE, verified against its own self-tests

Idea 14 asked for two guard extensions: `check-mutation-doc.mjs` refusing when a
scope file changed after the recorded sha, and `check-mutant-scope.mjs` requiring
an entry for any crate the scope does not cover. Both were already implemented
(the drift check carries its own measured example in a comment: `uvo-hide/src/lib.rs`
changed in `258c0ab`, a commit after the recorded `4666f34`, and nothing had said
so). Verified by running their fixtures: `check-mutation-doc.mjs --self-test`
passes over three fixtures, one of which is "a changed scope file reported by
name", and `check-mutant-scope.mjs --self-test` passes over nine, five of them for
the scope config's own content. The two guards are also red RIGHT NOW for real
reasons - the record still describes the pre-`Unlock` scope while the scope grew -
which is the same drift they were written to refuse.

### What remains, in the order the fix plan gives it

The mutation scope grew with item 2 (the CLI runner it extended is in
`examine_globs`), which is the scope guard doing its job, and the record is
re-measured with it. Measured cost to plan around: `check-mutant-scope.mjs`
compares the mutant list against the record's digest, so any change to a file under
`examine_globs` invalidates the record and needs a full re-measurement - measured
on this workstation on 2026-12-16 at `-j 8`: **27 minutes** with warm worker trees,
**95 minutes** when all eight worker trees cold-build the CLI test binaries once
and four other verification jobs run beside them. Tests (`crates/*/tests/**`,
`apps/*/tests/**`), `scripts/**`, `formal/**`, `site/**` and docs are NOT in the
scope, so work that only adds tests, guards, model or prose can be batched freely.
That is what Wave A did.

**Wave A - DONE in the same push, and the recorded measurement stayed true.** Idea
3 (the coupled model negatives) is closed by reseeding the model so every probed
guard trips its own invariant alone, proven by a 24-probe sweep whose raw log is
committed beside the table (`formal/invariants/sweep-2026-12-16.txt`): 23 probes
pass both halves, and the 24th - `inv12-transfer`, the replay guard - has its full
half but its others half does not terminate (the removed guard makes TLC's state
space grow without bound: 19 minutes, 38,677 distinct states, the queue still
growing when stopped), which the table records as not established rather than
clean. Idea 4 (the fork/reorg property) is `UvoFork.tla`, registered with the gate
and verified by six checks. Idea 11's differential id-derivation test passes in
`crates/uvo-execution/tests/` with its own mutation probe (one byte changed in the
library's tag makes exactly the two asset-class tests fail, restored byte-exact).
Idea 12's gate exists as `scripts/check-crate-count.mjs`, runs in `verify.mjs` and
in CI, and carries the two `AGENTS.md` statements as explicit pending entries that
fail once stale. Idea 16 put the decision records and the threat/trust models on
the site as 22 mirror pages, bodies byte-identical to their sources. Idea 5's Kani
harnesses WERE authored and RUN: `cargo kani` 0.68.0 (CBMC 6.11) was installed
in WSL, five bounded harnesses over the codec were executed under explicit
wall-clock budgets, and every one of the three attempted reached its bound
without a verdict - the measured intractability IS the outcome of this pass, and
`docs/status/2026-12-16-kani-codec-proofs.md` records each harness, its bound,
its transcript size and the two concrete routes that would close it. The item
stays open with that sharper reason, and no codec property is claimed proven by
Kani: the proptest suite, the frozen vectors and the mutation gate remain the
codec's evidence.

**Wave B - DONE, and measured ONCE for exactly the reason the split existed.**
Idea 6 (the device-backed `DeviceSigner` behind the existing seam, `GD-0022`),
idea 8 (the `TimeSource` seam and its clock policy - the authority choice stays
OWNER, `GD-0020`), idea 9 (commitment-preserving state-growth control, `GD-0021`),
idea 10 (the single-machine cross-domain finality prototype, `GD-0022`), idea 13
(`uvo escrow` with a frozen digest) and idea 15 (the append-only audit log and
the safe-mode gate, `GD-0022`) are all in the tree with their own tests and
status notes under `docs/status/2026-12-16-*`. The six modules the wave added
joined `.cargo/mutants.toml`, so the scope grew from 26 to 32 files and the
recorded measurement was re-run, once, over the widened scope. That first pass
reported 38 survivors, and they were worth the run: each is now either killed by
a test added for exactly it (a store refusal variant, three `Display` texts, the
negative half of four accessors, the encoder/decoder arms that make an EXCHANGE
and a CONSUME count as consumption, two read-error kinds that only `NotFound`
separated) or excluded in `.cargo/mutants.toml` with its stated reason (three
provably equivalent forms, and the Unix-only halves of the keystore's platform
split that the gate's Windows build never compiles - a coverage gap, named as
one). The numbers that stand are the re-run's: recorded in
`docs/mutation-latest.json` and transcribed into `docs/mutation-testing.md`,
where the scope, the run time and the exclusions are stated together.

**Blocked outside this repository, each with its owning row in
`governance/DECISIONS.md`.** The cryptographic audit and the hardware key
(OWN-5, `GD-0017`), the operated transparency log and witness (OWN-6), a
genuinely separate second author (OWN-8), any monetary policy and the asset
perimeter (OWN-9), and the clock authority choice (OWN-7, after idea 8 made it a
decision rather than an assumption).
