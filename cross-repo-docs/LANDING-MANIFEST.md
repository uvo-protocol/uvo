# Cross-repo landing manifest

These are the **documentation / decision records** that must be landed in sibling repos so that
UVO's integration points are citable and each repo states its own boundary honestly.

**Status: landed.** Every file below is committed in its target repo and every commit is reachable
from a **remote** ref — verified with `git merge-base --is-ancestor <sha> <remote ref>`, not with the
branch name. Each path was staged on its own and committed with a Conventional Commit; the contended
repo (codai) went through a leased slot and `agentq publish` + `agentq land`.

| Source (this repo) | Target (absolute) | Repo state at 2026-12-07 | Landing rule |
|---|---|---|---|
| `HIDE/docs/integrations/uvo.md` | `E:\gh\HIDE\docs\integrations\uvo.md` | clean (`chore/standard-onboarding`) | additive new file; commit on a topic branch |
| `axiom/docs/adr/0002-uvo-interop-scope-and-boundary.md` | `E:\gh\axiom\docs\adr\0002-uvo-interop-scope-and-boundary.md` | clean | additive; matches existing `docs/adr/` convention |
| `axiom/docs/adr/0003-domain-ownership-and-license.md` | `E:\gh\axiom\docs\adr\0003-domain-ownership-and-license.md` | clean | additive; closes PLAN.md D-41 |
| `standard/docs/integrations/uvo.md` | `E:\gh\standard\docs\integrations\uvo.md` | **dirty (10)** | check `git status`; do not disturb foreign files; stage only this path |
| `codai/docs/decisions/0016-uvo-adoption.md` | `E:\gh\codai\docs\decisions\0016-uvo-adoption.md` | **dirty (25), shared clone** | lease a slot; `agentq publish -Paths docs/decisions/0016-uvo-adoption.md …` |

## Additional one-line edits that are IN SCOPE for the landing subagents

- `E:\gh\HIDE\README.md:43` — the fuzz-target count says **eleven**; the tree has **16**. Fix the
  line (and `docs/architecture.md:101` which repeats it). Keep it a documentation-only change.
- `E:\gh\axiom\AGENTS.md` — currently an unfilled TODO template (`:8`, `:42`). Replace with the real
  one-paragraph "what this is / what working means" + the layout + the commands.

## What is deliberately NOT landed here

- No `packages/uvo-*` code in codai, no new axiom features, no HIDE crypto changes. Those are
  **later, separately-approved** programmes (Wave 5 of `docs/02-parallel-build-plan.md` lands only
  the documents above; the code is described, not written, until the owner approves).
- No change to `E:\gh\standard\src/**` — a new capability would be a **new JSON facet file**, never
  engine code.

## Status at 2026-12-07 — LANDED and committed

| Source (this repo) | Repo | Result |
|---|---|---|
| `HIDE/docs/integrations/uvo.md` | HIDE | **landed** — commit `ab74881`, pushed to `origin/chore/standard-onboarding` (the note + the fuzz-count fix in `README.md` and `docs/architecture.md`). The push used `HIDE_SKIP_PUSH_CHECKS=1`, the escape the hook's own header documents for a docs-only push. |
| `axiom/docs/adr/0002-uvo-interop-scope-and-boundary.md` | axiom | **landed** — commit `c140e51`, pushed to `origin/chore/standard-onboarding` |
| `axiom/docs/adr/0003-domain-ownership-and-license.md` | axiom | **landed** — same commit `c140e51` (additive; axiom has no pre-push hook) |
| `standard/docs/integrations/uvo.md` | standard | **landed** — commit `2688afc`, pushed to `origin/uvo/integration-note`. `origin/main` was deliberately NOT touched: the clone's local `main` is 6 ahead / 9 behind `origin/main` and carries foreign uncommitted work (`LICENSE`, `catalog/facets/*`), so a `main` push is a non-fast-forward and a rebase would disturb another agent's draft. |
| `codai/docs/decisions/0016-uvo-adoption.md` | codai | **landed** — published `31b96cbaa905`, landed into `origin/main @ 2aacd65dc1` (verified by content) |

### Deviations, and why

- **codai ADR is `0016`, not `0008`.** `0008` is already
  `0008-agent-pay-v0-financial-mandates.md` in that directory and the numbering is
  unique per number, so the next free identifier was taken instead of colliding.
- **axiom `AGENTS.md` was NOT replaced.** `AGENTS.md` is on the agent trust-surface
  guard: an agent may not modify it without an owner-issued ticket. The stub stays
  and is reported; this is an owner-gated item.
- **codai landing used a leased slot.** `agentq land` refuses inside the shared clone
  by design; the land ran from the leased scratch slot `codai/scratch-1`, released
  afterwards.
