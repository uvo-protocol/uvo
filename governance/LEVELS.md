# Definition-of-done levels

`docs/00-master-plan.md` §11 defines eleven readiness levels, from **Concept
Ready** to **Standard Ready**. This document gives each level **concrete,
verifiable exit criteria** and marks the **current state** honestly.

Two rules apply throughout (`../GOVERNANCE.md`):

- **Levels are granted per profile, not globally.** A local registry can reach a
  level before a public network does. The states below describe the repository's
  own artefacts, which concern the *local deterministic engine* only.
- **A level is met only if a command shows it.** A written claim is not a level.

State as of **2026-12-08**. The repository has commits on `main` and six green CI
jobs (`conformance`, `mutation`, `mutation-surfaces`, `mutation-record`, `site`,
`codwen`; 6/6 green on run `48140143671` at `58f828d`, re-read 2026-12-10), and
`main` requires the two mutation jobs before a merge. Where this document did not run the
command itself, it says so and tags the claim **EXPECTED**; a claim backed by a
file that exists is **VERIFIED** by reading it.

Legend: **Met** = the exit criteria hold today · **Partial** = some hold · **Not
met** = the criteria do not hold.

| # | Level | Current state |
|---|---|---|
| 1 | Concept Ready | **Met** |
| 2 | Specification Ready | **Met** |
| 3 | Prototype Ready | **Partial** — met for the local Genesis engine; no networked prototype |
| 4 | Research Ready | **Met** |
| 5 | Distributed Ready | **Not met** |
| 6 | Interoperability Ready | **Not met** |
| 7 | Security Ready | **Not met** |
| 8 | Economic Ready | **Not met** |
| 9 | Legal Ready | **Not met** |
| 10 | Production Ready | **Not met** |
| 11 | Standard Ready | **Partial** — met for the frozen vector set only |

**Met today: 1, 2, 4. Partial: 3, 11. Not met: 5, 6, 7, 8, 9, 10.**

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
built`, `UVO-0012` was `partial`. Their **build** axis stays honest
(`docs/limitations.md`): the network (UVO-0008), cross-domain finality (UVO-0015),
the simulation (UVO-0018), the monetary model (UVO-0011) and accounting
(UVO-0018b) are **not built**, the instruction set (UVO-0005) is **implemented**
and settlement (UVO-0012) is **partial** — but build state is a separate axis and does not hold
back Specification Ready.

## 3. Prototype Ready — Partial

**Exit criteria.** A local, deterministic prototype runs the Genesis scenario
end-to-end and prints the conservation proof (`alice 660 + bob 300 + provider 40 =
1000`); the workspace tests pass.

**Evidence.** `apps/uvo-cli/src/main.rs` implements the `genesis` subcommand and
`conformance run` / `conformance verify`; the `crates/` workspace exists.
`docs/limitations.md` ("What is demonstrated") states the Genesis scenario "runs
end to end with real hybrid signatures and prints `660 + 300 + 40 = 1000`".

**Why partial.** The prototype is **local and deterministic only**; there is no
networked prototype (a run of several nodes does not exist). **Not independently
run here** — this document did not execute `cargo test` or `uvo genesis`; the
evidence is the CLI source and the documented run, so the claim is **EXPECTED**
until someone runs the command.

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

**Evidence.** `spec/consensus/network.md` is `not built`; `spec/consensus/finality.md`
is `specified` (a rule is written, not implemented).

**Why not met.** `docs/limitations.md` ("Consensus, network, settlement"): "No
consensus… No network. No P2P transport, no discovery, no synchronisation, no
partition protection." The repository's own `apps/uvo-node` is a **local** service
and is explicitly **not** a network node.

## 6. Interoperability Ready — Not met

**Exit criteria.** Per-domain finality proofs and cross-domain duplication
prevention are implemented and tested, and atomic exchange is complete.

**Evidence.** `spec/interoperability/settlement.md` = `partial`;
`spec/interoperability/cross-domain-finality.md` = `not built`.

**Why not met.** The replay binding to `(domain, chain, entrypoint)` **is**
implemented (the domain and chain are inside the hashed transaction body) and the
atomic *local* exchange is built (`EXCHANGE`, GD-0006), but the finality **proof**
between two independent domains is not (`docs/limitations.md`). Something
implemented is not the whole criterion.

## 7. Security Ready — Not met

**Exit criteria.** The cryptography is third-party audited; keys can be held in
hardware; the invariants are machine-checked (proven), not merely tested; the
parser is fuzzed to a production bar.

**Evidence.** `docs/limitations.md` ("Cryptography", "Verification");
`docs/invariants-status.md`.

**Why not met.** "No third-party audit"; "No hardware key protection"; "No
machine-checked proof… No invariant is marked *proven*"; the property and fuzz
suites are "shallow relative to a production system". The 20 invariants are
`tested`, not `proven`.

## 8. Economic Ready — Not met

**Exit criteria.** The full instruction registry is implemented (including `BURN`,
`CONSUME`, `REDEEM`, `EXCHANGE`, `LEASE`, `PLEDGE`, `LEND`, `ATTEST` and `PROVE`); a monetary policy is
chosen; metered settlement exists; the economic simulation runs.

**Evidence.** `spec/registry.json`: `UVO-0011` (monetary models) = `draft` ("no
policy chosen"), `UVO-0018` (simulation) = `not built`; `docs/limitations.md`
("Economic engine").

**Why not met.** A monetary policy is not chosen (`UVO-0011` = "no policy
chosen"), metered settlement does not exist (`UVO-0012` settlement = `partial`)
and the economic simulation does not run (`UVO-0018` = `not built`). All sixteen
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

## 11. Standard Ready — Partial

**Exit criteria (the launch gate, `docs/00-master-plan.md` §11).** At least two
**independent** implementations accept the same valid vectors, reject the same
invalid vectors, and produce identical results for the same transitions — such
that the standard is usable without DEZUX.

**Evidence.** `conformance/harness/implementations.json` registers exactly two
implementations: `rust-reference` (the `uvo` CLI) and `independent-js`
(`conformance/implementations/independent-js/run.mjs`, written from the
specification with no Rust and importing no `uvo-*` crate). The gate is the
command:

```powershell
node conformance/harness/run.mjs --require-complete
```

**Why partial.** The two implementations agree on the **frozen vector set** (the
deterministic core and the canonical codec), so the gate holds for that set.
`docs/limitations.md` records that "the independent implementations cover the
deterministic core and the codec, not cryptography", and that most of the surface
is unimplemented. So the gate holds per covered profile and not for the whole
surface — the same distinction `../GOVERNANCE.md` draws when it says the gate "is
satisfied for the conformance vector set" but "not for the whole surface".

---

## What moves a level

`docs/limitations.md` is the change list: each gap recorded there is an exit
criterion of an unmet level above, and closing it is a specification or
engineering change recorded through the flow in `README.md`.
