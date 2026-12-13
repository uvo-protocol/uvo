# UVO governance — index and change flow

`../GOVERNANCE.md` at the repository root is the canonical statement of how UVO
is governed. This directory holds the governance documents that support it: this
index, the definition-of-done levels, and the decision log.

## Governance documents

| Document | Path | What it is |
|---|---|---|
| Governance principles | `../GOVERNANCE.md` | The principles, the launch gate, and the rule that **implementations — not authors — define the standard**. |
| This index | `governance/README.md` | The map of governance documents, and the flow a change follows from proposal to land. |
| Definition-of-done levels | `governance/LEVELS.md` | Concept Ready … Standard Ready, with verifiable exit criteria and the current state of each. |
| Decision log | `governance/DECISIONS.md` | Every decision recorded so far (D1–D10) and the open owner decisions. |
| Decision records | `../docs/decisions/` | One numbered record per `GD-` row of `DECISIONS.md` (17 rows, 17 records on 2026-12-13), the normatives included. The log carries the one-line decision and the record carries the reasoning and the evidence; `../scripts/check-decision-records.mjs` keeps the pair in step, so a row cannot name a file that is missing and a file cannot sit there unnamed. The `D1`..`D10` rows predate the convention and their rationale is in `../docs/01-research-synthesis.md`. |
| Evidence surface | `../docs/limitations.md`, `../docs/invariants-status.md` | What is asserted but not demonstrated, and the honest status of every invariant. A decision that contradicts these is wrong. |

## What counts as a change

`../GOVERNANCE.md` sorts changes into three classes; the class decides the
process.

- **Small** — a clarification, a test, a non-normative document. Process: a pull
  request, reviewed by maintainers. No decision record.
- **Normative** — an encoding, an id derivation, an invariant, an instruction.
  Process: a decision record **and** two independent implementations passing the
  resulting vectors (see below).
- **Breaking** — any normative change that invalidates existing vectors or
  already-encoded data. Process: a decision record, a migration note in the
  changelog, and an announcement before it lands.

## The normative change flow

A normative change flows through three gates, in order. Each gate has a command
or an artefact that shows it passed.

1. **Decision record.** Write `docs/decisions/NNNN-<slug>.md` describing the
   problem, the options considered, the chosen option, and the compatibility
   impact. Add a row to `governance/DECISIONS.md`. When a new record supersedes an
   earlier decision, the earlier row's `status` becomes `superseded by D<n>`; its
   meaning is not edited.

2. **Two implementations pass the vectors.** The change must ship frozen
   conformance vectors — acceptance **and** rejection — and **both** registered
   implementations must reproduce them: accept the same valid vectors, reject the
   same invalid vectors, and produce identical results for the same transitions.
   The reference is the Rust `uvo` CLI; the second is the independent JavaScript
   implementation. The gate is a single command:

   ```powershell
   # UVO_CLI_BIN lets the harness use a prebuilt `uvo` binary instead of `cargo run`.
   $env:UVO_CLI_BIN = "E:\gh\uvo\target\debug\uvo.exe"
   node conformance/harness/run.mjs --require-complete
   ```

   `--require-complete` additionally fails unless at least two implementations
   are registered and at least one vector of each kind (`encoding`, `rejections`,
   `scenario`) exists. The harness exits `0` and prints `CONFORMANCE OK` only when
   every registered implementation passes every vector. A new vector is a file under
   `conformance/` carrying a `kind` field; the implementations the harness runs
   are listed in `conformance/harness/implementations.json`.

3. **Land.** Merge only when the harness reports `ok: true`. A normative change
   also updates `spec/registry.json` (the affected document's `status`) and, when
   an invariant is touched, `docs/invariants-status.md`, in the same change.

## Who decides

The initial technical council is not yet formed (an open owner decision — see
`DECISIONS.md`). Until it is, changes are made by the maintainers of the
repository, and the two-implementation rule above is the check on unilateral
change. There is no token vote and no on-chain governance.

## Honest status

The two-implementation gate is satisfied **for the frozen vector set only** — the
Rust reference and the independent JavaScript implementation agree on every frozen
`encoding`, `rejections` and `scenario` vector. It is **not** satisfied for the
whole surface, because most of the surface is not implemented
(`../docs/limitations.md`). The vector files (`conformance/vectors/*.json`,
`conformance/scenarios/*.json`) and the harness (`conformance/harness/run.mjs`)
are present. The repository has **no commits yet**, so at the time of writing
(2026-12-07) "landed" means "present in the working tree", not "in history".
