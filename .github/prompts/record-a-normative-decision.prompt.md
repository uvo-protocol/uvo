---
mode: agent
description: 'Record a normative UVO decision as a GD-00xx row plus a docs/decisions/ record, with the full ripple closed.'
---

# Record a normative decision

Use this when a change alters what the UVO specification **permits** (an
instruction, an error code, a state field, an authorization rule). A code change
alone is not a decision: `governance/DECISIONS.md` (GD-0001) requires a record
and a row in the same change. The full procedure is the skill
`add-a-governance-decision`; this is the short form.

Do, in order:

1. Read `governance/DECISIONS.md`; take the next free `GD-00NN`.
2. Write `docs/decisions/NNNN-<slug>.md` matching `0008-pledge.md`: a header
   block (`ID`, `Date`, `Status`, `Decided by`, `Affects`), a **Decision**
   section with the exact shape, and a **Why this shape** section naming the
   rejected alternative.
3. Add one row to `governance/DECISIONS.md`: `ID | Date | Title | Decision |
   Rationale | Status`.
4. Close the ripple from the `Affects:` list — spec text, the determinism code
   table, `spec/registry.json` (`build` axis), `docs/limitations.md` **and its
   site mirror in `site/src/content/docs/`**, `governance/LEVELS.md`, and
   `docs/invariants-status.md` when an invariant is involved. Never renumber an
   existing decision.
5. Add the frozen conformance vectors and run
   `node conformance/harness/run.mjs --require-complete` — it must exit 0.
6. Run `cargo test --workspace`. Add the negative test that fails when the new
   rule is broken; a test named for the rule must break when the rule does.

Return: the GD id, the record path, the ripple files touched, and the harness +
`cargo test` output.
