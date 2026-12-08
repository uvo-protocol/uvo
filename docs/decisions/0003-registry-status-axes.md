# GD-0003 — The specification registry carries two independent axes

- **ID:** GD-0003 (normative; see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-08
- **Status:** accepted
- **Decided by:** the maintainers of the reference implementation (an editorial
  schema clarification inside the project, not a question the owner reserved)
- **Affects:** `../../spec/registry.json` (UVO-0019), `../../spec/README.md`,
  `../../governance/LEVELS.md`, `../../scripts/check-spec-status.mjs`

## Decision

Each entry in `spec/registry.json` carries **two independent fields** instead of
one overloaded `status`:

- **`status` — document maturity**: `draft` (the text is written but not yet
  ratified) · `specified` (the normative text is complete) · `implemented`
  (the normative text is complete **and** code exists with a covering test).
- **`build` — implementation state**: `implemented` · `partial` · `not built` ·
  `n/a` (a document with no code subject, e.g. the vision).

The two are orthogonal. A document may be `specified` while its `build` is
`not built` — that is the normal state of a specification written before its
code, and it is exactly what UVO-0008 (network), UVO-0015 (cross-domain finality)
and UVO-0018 (simulation) are.

**The Specification-Ready level** (`governance/LEVELS.md`, level 2) is defined on
the **document-maturity** axis alone: every `status` must be at least
`specified`. It is now a command, not a claim:
`node scripts/check-spec-status.mjs` exits 0 only when no row is `draft` and every
file agrees with its registry row.

## Why

The previous single `status` field mixed two different questions — *is the
document written?* and *is the code built?* — using one vocabulary
(`draft` / `specified` / `implemented` alongside `not built` / `partial`). That
made "Specification Ready" unmeasurable: a spec written in full but whose code was
deliberately deferred (the network layer) read as **not** specification-ready,
even though the only thing missing was code — which the Specification-Ready
criterion does not ask for. Splitting the axes lets each level test the axis it
actually means, and lets a reader see, per document, both facts at once.

## What this decision does NOT change

It changes **no specification text** and **nothing the protocol permits**. It is a
change to how the registry *records* status. The normative content of
UVO-0000 … UVO-0019 is unchanged by this record; where that content was
incomplete, it was completed separately and the maturity axis advanced with it.

## Consequences

- `spec/README.md` states the two axes and their vocabularies.
- `governance/LEVELS.md` level 2 moves from **Partial** to **Met**, with
  `node scripts/check-spec-status.mjs` as its evidence.
- A future row must set **both** fields; the gate fails on a missing or unknown
  value, so a new document cannot be added with one axis silently absent.
