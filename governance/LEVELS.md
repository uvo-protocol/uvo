# Definition-of-done levels

`docs/00-master-plan.md` §11 defines eleven readiness levels, from **Concept
Ready** to **Standard Ready**. This document gives each level **concrete,
verifiable exit criteria** and marks the **current state** honestly.

Two rules apply throughout (`../GOVERNANCE.md`):

- **Levels are granted per profile, not globally.** A local registry can reach a
  level before a public network does. The states below describe the repository's
  own artefacts, which concern the *local deterministic engine* only.
- **A level is met only if a command shows it.** A written claim is not a level.

State as of **2026-12-31**. The CI is two workflows: `.github/workflows/ci.yml`
(`workspace tests + differential conformance`, `document guards`, `mutation numbers:
the document matches the recorded run`, `mutation testing, out-of-workspace surfaces
(blocking)`, `TLA+ model check (blocking)`, `documentation site builds`, `ledger +
Codwen checks`) and `.github/workflows/mutation.yml` (four `--shard k/4` jobs and one
aggregating job); `main` requires the mutation aggregation checks
(`mutation testing (blocking)` and `mutation testing, out-of-workspace surfaces
(blocking)`) before a merge. The most recent all-green run this document read was run
`48140143671` at `58f828d` (read 2026-12-10); it is not re-verified here, and the job
list above is read from the workflow files rather than from that run. Where this
document did not run the command itself, it says so and tags the claim **EXPECTED**; a
claim backed by a file that exists is **VERIFIED** by reading it.

Legend: **Met** = the exit criteria hold today · **Partial** = some hold · **Not
met** = the criteria do not hold.

## The chosen finish line (owner decision, 2026-12-11)

The project's own scope decision **D2** fixes Genesis as "a local, deterministic
engine only" (`governance/DECISIONS.md`). The finish line for the **UVO Genesis
1.0** release is therefore:

> **Genesis-complete + Standard-Ready for the frozen vector set** — every level
> whose exit criteria are reachable by a local, single-writer, deterministic
> engine, with no network, no third-party audit and no monetary policy.

**In the line:** 1 Concept Ready · 2 Specification Ready · 3 Prototype Ready ·
4 Research Ready · 11 Standard Ready (for the frozen vector set). Each Met level
below carries the command that shows it.

**Deliberately OUT of the line** (each a named, accepted limitation recorded in
`docs/limitations.md`, not a defect): 5 Distributed Ready and 6 Interoperability
Ready need a network and consensus; 7 Security Ready needs a third-party
cryptographic audit and a machine-checked proof; 8 Economic Ready needs a
monetary policy chosen with counsel; 9 Legal Ready needs trademark clearance and
a governance body; 10 Production Ready needs an operated service. None of these
is a local engineering deliverable, which is exactly why they are outside the
finish line rather than "unfinished".

| # | Level | Current state |
|---|---|---|
| 1 | Concept Ready | **Met** |
| 2 | Specification Ready | **Met** |
| 3 | Prototype Ready | **Met** — the local Genesis engine (`cargo test --workspace`, `cargo run -p uvo-cli -- genesis`) |
| 4 | Research Ready | **Met** |
| 5 | Distributed Ready | **Not met** — outside the Genesis finish line; the named protocol runs over real loopback sockets and one hop of discovery and a from-genesis log catch-up now cross them, but the discovery is one hop wide and nothing is deployed |
| 6 | Interoperability Ready | **Not met** — outside the Genesis finish line; the proof and its duplicate guard cross a socket, but there is no inclusion-proof verification and no cross-domain move |
| 7 | Security Ready | **Not met** — outside the Genesis finish line (needs a third-party audit + a machine-checked proof) |
| 8 | Economic Ready | **Not met** — outside the Genesis finish line (needs a monetary policy chosen with counsel) |
| 9 | Legal Ready | **Not met** — outside the Genesis finish line (needs trademark clearance + a governance body) |
| 10 | Production Ready | **Not met** — outside the Genesis finish line (needs an operated service) |
| 11 | Standard Ready | **Met** — the launch gate holds for the frozen vector set (three independent implementations) |

**Met today: 1, 2, 3, 4, 11. Not met: 5, 6, 7, 8, 9, 10** — every one of the
six is outside the chosen Genesis finish line above, and each is a named
limitation, not a defect.

---

## 1. Concept Ready — Met

**Exit criteria.** The concept, its scope and its non-goals are written and
public; the architecture decision (separate the standard from the infrastructure)
is stated; the licensing and governance intent is stated.

**Evidence.** `README.md` §1–4; `docs/00-master-plan.md` §1–2; `GOVERNANCE.md`.

**Why met.** Those documents exist and agree with each other.

## 2. Specification Ready — Met

**Exit criteria.** Every document in `spec/registry.json` is at least `specified`
(normative text written); the canonical encoding is frozen with acceptance **and**
rejection vectors.

**Evidence.** `spec/registry.json` (now carrying two independent axes — document
maturity and build state, `docs/decisions/0003-registry-status-axes.md`);
`conformance/vectors/encoding.json` and `conformance/vectors/rejections.json` (the
frozen vector set); and the command that shows the level:
`node scripts/check-spec-status.mjs`.

**Why met (VERIFIED 2026-12-08).** `node scripts/check-spec-status.mjs` exits 0 and
prints `PASS — 19 document(s), none draft` and
`Level 2 (Specification Ready): MET — every document in spec/registry.json is at
least \`specified\``. The documents that were below the bar were completed to full
normative text — each now has Definitions, Normative rules (MUST/MUST NOT),
Refusals, a worked example and a Testability note — and carry no placeholder text:
`UVO-0000/0001/0001b/0011/0018b` were `draft`, `UVO-0008/0015/0018` were `not
built`, `UVO-0012` was `partial`. Their **build** axis stays honest and has moved
since (`spec/registry.json` is the authority; `docs/limitations.md` carries the
detail): the network (UVO-0008), cross-domain finality (UVO-0015) and finality /
conflict resolution (UVO-0007) are **partial** — a loopback carrier, the named
protocol's driver and one hop of discovery are built, with no deployment — the
simulation (UVO-0018) and accounting (UVO-0018b) are **implemented**, the monetary
model (UVO-0011) is **not built**, the instruction set (UVO-0005) is **implemented**
and settlement (UVO-0012) is **partial** — but build state is a separate axis and
does not hold back Specification Ready.

## 3. Prototype Ready — Met

**Exit criteria.** A local, deterministic prototype runs the Genesis scenario
end-to-end and prints the conservation proof (`alice 660 + bob 300 + provider 40 =
1000`); the workspace tests pass.

**Evidence.** `apps/uvo-cli/src/main.rs` implements the `genesis` subcommand and
`conformance run` / `conformance verify`; the `crates/` workspace exists.

**Why met (VERIFIED 2026-12-11).** `cargo test --workspace` exits 0 (42 test
suites, all `ok`), and `cargo run -p uvo-cli -- genesis` prints the conservation
proof `660 + 300 + 40 = 1000`. The prototype is **local and deterministic only**
— there is no networked prototype, which is the documented boundary of the
Genesis phase (`governance/DECISIONS.md` D2), not a gap in this level.

## 4. Research Ready — Met

**Exit criteria.** The evidence-backed research dossier exists, and the threat and
trust models are written.

**Evidence.** `research/hide-inventory.md`, `research/codai-inventory.md`,
`research/axiom-inventory.md`, `research/standard-inventory.md`,
`research/web-research.md`; `docs/threat-model.md`, `docs/trust-model.md`,
`docs/related-work.md`, `docs/01-research-synthesis.md`.

**Why met.** Every named document exists.

## 5. Distributed Ready — Not met

**Exit criteria.** Node identities, authenticated peer-to-peer transport,
discovery, synchronisation and partition protection exist, and a conflict
resolution rule is specified **and** implemented.

**Evidence (as first written, 2026-12-15).** `spec/consensus/network.md` was then
`not built`; `spec/consensus/finality.md` is `specified` (a rule is written, not
implemented); `crates/uvo-net` was a loopback-only, in-process prototype of one
ordering round, in which a quorum signs the same state commitment and equivocation
is detected (GD-0012). **Since GD-0023 (2026-12-16) the two rows below replace
this paragraph.**

**Evidence (2026-12-16).** The protocol is **named and driven**: chained HotStuff
(**GD-0019**) runs over **real loopback TCP sockets** — blocks, signed block votes
and certificates that carry the signed votes themselves — with a quorum
`2f + 1` of `3f + 1` (`f = floor((n - 1) / 3)`), the **direct 3-chain** commit rule
(`crates/uvo-hotstuff`) as the conflict resolution rule, a **view change** past a
silent leader, and a **refusal** when no quorum forms (`crates/uvo-net/src/wire.rs`,
**GD-0023**). Node identities are HIDE devices and every link completes the NR-5
mutual challenge-response before one application byte (`crates/uvo-transport/src/stream.rs`).
Measured: four threads and four **processes** agree on one state, one tip and one
commit log — the in-process runs pinned by one report digest across repeated
runs, the process runs asserted equal to the in-process state, tip and commit log
(`cargo test -p uvo-net`). `spec/consensus/network.md` is now `build: partial`
instead of `not built`. **Added 2026-12-17**: the same sockets carry one hop of
discovery (a bootstrap serves its signed world; the joiner pins one identity and
refuses a forged world, a missing identity or a substituted key) and synchronisation
(the bootstrap's log replayed by the joiner, which must reproduce the declared
head) — `crates/uvo-net/src/join.rs`, six integration cases in `tests/join.rs`.

**Why not met.** One criterion item is absent and one is only modelled.
**Discovery is one hop, not a network** (2026-12-17): a joiner holding one pinned
bootstrap identity learns the signed member list and refuses a wrong pin, a missing
identity or a key that does not derive it (`crates/uvo-net/src/join.rs`, GD-0023
addendum) — but there is no second hop, no DHT, no competing world to compare
against, and **no membership change**; an eclipse of that one hop is possible by
construction. **Synchronisation over the wire exists as a from-genesis replay**:
the joiner receives the committed log, re-executes it and must land on the head the
bootstrap declared; snapshots, compaction and NR-13..NR-16's incremental forms are
not served.
**Partition protection** beyond the model is still a model
(`formal/tla/UvoPartition.tla`): the driver survives a silent member and refuses
without a quorum, but no long-run liveness or reordering campaign has been run over
the wire. And **nothing is deployed**: loopback only, no operated validator set,
which is what this level's column ultimately asks for. The repository's own
`apps/uvo-node` remains a **local** service and is explicitly **not** a network
node.

## 6. Interoperability Ready — Not met

**Exit criteria.** Per-domain finality proofs and cross-domain duplication
prevention are implemented and tested, and atomic exchange is complete.

**Evidence.** `spec/interoperability/settlement.md` = `partial` (`"build":
"partial"`, `spec/registry.json`); the atomic *local* exchange is built
(`EXCHANGE`/`SWAP`, `TxBody::Exchange`, kind 10, GD-0006;
`crates/uvo-execution/src/lib.rs` `apply_exchange`), but no escrow, no conditional
transfer and no settlement into an external rail exist (`docs/limitations.md`);
`spec/interoperability/cross-domain-finality.md` = `partial` since **GD-0023**.

**Why the first clause is now met, and the level is still not.** The replay binding
to `(domain, chain, entrypoint)` **is** implemented (`Transaction::id`,
`crates/uvo-transaction/src/lib.rs` — the domain, chain and instruction are fields
1, 2 and 5 of the hashed body); the finality **proof** (UVO-0015 §4) and the
duplication guard now cross a **real connection**: the relayer sends the proof and
the source's applied log, the destination re-executes the log to rebuild the
committed head itself, imports **once**, refuses the second claim as a `Duplicate`
and refuses a log with the consuming transaction stripped
(`crates/uvo-net/tests/wire_cross_domain.rs`, GD-0023). What keeps the level unmet
is the rest of the criterion and the third clause: verification still **reads the
source's committed state** (the log is replayed; there is no inclusion proof
against a published head and no light client), there is **no cross-domain move
instruction** — the settlement into another domain does not exist as an
instruction, a rail or a profile — so **"atomic exchange is complete"** is false:
the atomic *local* exchange (`EXCHANGE`/`SWAP`, GD-0006) and the escrow protocol
(GD-0013) exist, and cross-domain escrow does **not**. This level remains
**outside the Genesis finish line**.

## 7. Security Ready — Not met

**Exit criteria.** The cryptography is third-party audited; keys can be held in
hardware; the invariants are machine-checked (proven), not merely tested; the
parser is fuzzed to a production bar.

**Evidence.** `docs/limitations.md` ("Cryptography", "Verification");
`docs/invariants-status.md`.

**Why not met.** "No third-party audit"; "No hardware key protection"; "No
machine-checked proof… No invariant is marked *proven*"; the property and fuzz
suites are "shallow relative to a production system". The 20 invariants are
`tested`, not `proven`. The TLA+ model now checks **twelve** of the twenty
invariants (`TypeOK` + INV-01, INV-02, INV-03, INV-04, INV-08, INV-09, INV-10,
INV-12, INV-13, INV-14, INV-18, INV-20) and is enforced by a blocking CI job
(`scripts/check-formal.mjs`), but it remains a **model**, not a refinement proof
of the Rust — so it does not move this level. One thing did close in-repo on
2026-12-11: the durability half of the local store (`uvo-storage` replaces the
state atomically, refuses a store whose commitment does not match, takes an
exclusive single-writer claim and releases it on drop, and `break_lock` reclaims
a stale lock while refusing a live holder). The three conditions of this
programme are recorded in **GD-0014**; the level still stands **Not met**, with
no audit, no hardware key and no proof.

## 8. Economic Ready — Not met

**Exit criteria.** The full instruction registry is implemented (including `BURN`,
`CONSUME`, `REDEEM`, `EXCHANGE`, `LEASE`, `PLEDGE`, `LEND`, `ATTEST` and `PROVE`); a monetary policy is
chosen; metered settlement exists; the economic simulation runs.

**Evidence.** `spec/registry.json`: `UVO-0011` (monetary models) = `specified`
(`build: not built`) — the policy is unchosen **by decision** (GD-0016);
`UVO-0018` (simulation) = `implemented`; `docs/limitations.md` ("Economic
engine").

**Why not met.** A monetary policy is not chosen (`UVO-0011` = "no policy
chosen") and metered settlement does not exist (`UVO-0012` settlement = `partial`).
The economic simulation now runs (`UVO-0018` = `implemented`) and the accounting
profile is built (`UVO-0018b` = `implemented`), so two of the remaining
checkpoints here are closed — but the monetary policy is deliberately unchosen, so
the level stays **Not met** (and it is outside the Genesis finish line: choosing a
policy is a legal/owner decision). All sixteen
numbered registry entries are now implemented — `BURN` and `CONSUME` (GD-0004),
`REDEEM` (GD-0005), `EXCHANGE`/`SWAP` (GD-0006), `LEASE` (GD-0007), `PLEDGE`
(GD-0008), `LEND` (GD-0009), `ATTEST` (GD-0010) and `PROVE` (GD-0011) were the
last built — but three other criteria of
this level still do
not hold, and the name beyond the sixteen (`SETTLE`)
remain specified-not-built. Mandate evaluation is single-hop, and there is no
compute market, order book or escrow/dispute flow.

## 9. Legal Ready — Not met

**Exit criteria.** The name is cleared (or changed) in the relevant trademark
classes; the licence is final; the regulatory perimeter is decided with counsel;
the governance body is formed.

**Evidence.** `docs/limitations.md` ("Legal and naming"); `GOVERNANCE.md`
("The name", "Composition").

**Why not met.** "The name 'UVO' is provisional. It collides with an automotive
mark. Legal clearance in Nice classes 9/36/42 is the owner's decision and is not
obtained." The initial technical council "is not yet formed". These are the open
owner decisions recorded in `DECISIONS.md` (OWN-1 … OWN-4).

## 10. Production Ready — Not met

**Exit criteria.** An operated service with SLOs and monitoring; a third-party
audit; a migration path from Genesis; the absence of the unproven surface above.

**Evidence.** None. There is no operated service (`docs/limitations.md`).

**Why not met.** Every one of its dependencies (Distributed Ready, Security
Ready, Legal Ready) is itself not met.

## 11. Standard Ready — Met

**Exit criteria (the launch gate, `docs/00-master-plan.md` §11).** At least two
**independent** implementations accept the same valid vectors, reject the same
invalid vectors, and produce identical results for the same transitions — such
that the standard is usable without DEZUX.

**Evidence.** `conformance/harness/implementations.json` registers the Rust
reference (`rust-reference`, the `uvo` CLI) and **three independent**
implementations that import no `uvo-*` crate: `independent-js`
(`conformance/implementations/independent-js/run.mjs`), `independent-go` and
`independent-python` (`conformance/implementations/independent-python/run.py`),
plus three SDK harnesses (`sdk-node`, `sdk-python`, `sdk-go`). The gate is the
command:

```powershell
node conformance/harness/run.mjs --require-complete
```

**Why met (VERIFIED 2026-12-11).** The command exits 0 and prints `CONFORMANCE
OK` over 13 vector files: the Rust reference and all three independent
implementations pass every vector file, and the three SDK harnesses pass the
encoding and rejection vectors. The gate holds **for the frozen vector set** (the
deterministic core and the canonical codec) — `docs/limitations.md` records that
the independent implementations "cover the deterministic core and the codec, not
cryptography" — so the standard is demonstrably usable without DEZUX for that
set, which is the exit criterion. Cryptography and the network are out of the
Genesis finish line (levels 5–7).

---

## What moves a level

`docs/limitations.md` is the change list: each gap recorded there is an exit
criterion of an unmet level above, and closing it is a specification or
engineering change recorded through the flow in `README.md`.
