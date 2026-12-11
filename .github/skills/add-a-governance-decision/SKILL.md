---
name: add-a-governance-decision
description: Record a normative UVO decision (a GD-00xx row) and its docs/decisions/ record, covering the ripple in spec/, registry, limitations, the site mirror and the invariant status. Use when a change alters what the specification permits or adds/changes an instruction, an error code or a state field.
---

# Add a governance decision (GD-00xx)

A decision that changes what the specification **permits** is *normative*. It is
not done with a code change alone: by `governance/DECISIONS.md` (GD-0001) every
normative change adds a **record** under `docs/decisions/` **and** a **row** in
`governance/DECISIONS.md`, in the same change. A decision about the project
rather than the standard (naming, scope, tooling) is logged as a row; a decision
about what the spec permits needs both.

## When this skill applies

- Adding or changing an engine instruction, an error code or a state-encoding
  field (see GD-0004..GD-0011 for the pattern).
- Changing what an authorization rule permits, or a wire discriminant.
- Any edit a consumer of the frozen vectors would observe as a semantic change.

## Steps

1. **Pick the next id.** Read `governance/DECISIONS.md`, take the highest
   `GD-00NN` and add one. Never renumber an existing decision — the tracker rows
   (`docs/UVO.*`) and sibling records reference them by id.
2. **Write the record** at `docs/decisions/NNNN-<slug>.md`, matching the shape of
   an existing one (e.g. `0008-pledge.md`):
   - a header block — `ID`, `Date`, `Status`, `Decided by`, `Affects` (list every
     file the decision touches);
   - a **Decision** section with the exact shape (a body table for an
     instruction: body, kind/discriminant, who MUST authorise, effect);
   - a **Why this shape** section — the reasoning, and what alternative was
     rejected and why.
3. **Add the row** to `governance/DECISIONS.md`: `ID | Date | Title | Decision |
   Rationale | Status`, crossing into the current prose table style. Keep it one
   row; the record holds the detail.
4. **Close the ripple** — the `Affects:` list is the checklist. For an
   instruction that is typically: the spec text (`spec/execution/*`), the
   determinism code table, `spec/registry.json` (the `build` axis),
   `docs/limitations.md` **and its site mirror**, `governance/LEVELS.md`, and
   `docs/invariants-status.md` when an invariant is involved.
5. **Freeze the vectors.** Add the conformance vectors for the new behaviour and
   re-run the differential harness:
   `node conformance/harness/run.mjs --require-complete`. It must exit 0 — every
   registered implementation agreeing on every frozen vector.
6. **Prove it.** Run `cargo test --workspace` and the harness; a normative change
   whose tests do not fail when the new rule is broken is not finished.

## Traps

- **A reserved name with no text is not a decision.** Writing the semantics *is*
  the decision (see GD-0007..GD-0011); the record must state the authorization
  rule that makes it a distinct transition, not merely a rename.
- **Do not add a state field silently.** A new map key changes the state
  encoding; say so in the record (GD-0009, GD-0010 did) and add the vector.
- **Never leave the site mirror stale.** `docs/limitations.md` is generated into
  `site/src/content/docs/`; update both or CI's "generated site pages are
  current" step fails.
- **`SETTLE` is deliberately not an engine transition** (GD-0006) — do not turn
  every reserved name into one to close a list.
