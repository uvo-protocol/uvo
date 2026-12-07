# Landing brief: what actually sits on each topic branch

Written 2026-12-07, after inspecting the real branches. `LANDING-MANIFEST.md` records *where each
document is*; this file records **what it would take to land it, and whose call that is.**

Reality check first: the two "UVO topic branches" are **not** one-document branches. Each was cut
from a local integration branch that already carried an onboarding programme by a previous session,
so each carries that programme plus the UVO document. Every fact below was read with
`git log`/`git diff`/`git rev-list --left-right --count` against the live remote, not recalled.

---

## HIDE - `origin/chore/standard-onboarding` - **requires a merge, and it is not ours to merge**

| | |
|---|---|
| Head | `ab74881 docs: add the UVO integration note and correct the fuzz target count` |
| Drift | **9 ahead / 2 behind** `origin/main` |
| UVO content | `docs/integrations/uvo.md` (new) + the fuzz-count correction in `README.md` and `docs/architecture.md` |
| Everything else on it | the Codwen onboarding programme: `.agentq/ledgers.json`, `.env.example`, `.github/workflows/sbom.yml`, `NOTICE`, `commitlint.config.mjs`, `docs/HIDE.csv/.md/.ledger.jsonl`, `scripts/{check-ledger,codwen,track}.mjs`, `site/{privacy,terms}.html`, plus supply-chain lockfile fixes and `mod`ified `.gitattributes`, `Cargo.lock`, `codwen.*.json` |
| Blocking a merge | it is **2 commits behind** `main`, and the repo has a **full pre-push gate** (`cargo test --workspace --all-features`, clippy `-D warnings`, the desktop crate's tests, a release build, and a cross-surface check). Any merge must re-run that gate on the merged tree. |
| Path to landing | merge or rebase `chore/standard-onboarding` onto `main` and push (the gate will run), or delete the branch and re-land `docs/integrations/uvo.md` alone. |
| **Whose call** | the owner of the onboarding programme. It is a 9-commit programme review, not a documentation landing; an agent should not merge it on someone's behalf. |

## axiom - `origin/chore/standard-onboarding` - **a clean fast-forward, if the owner wants it**

| | |
|---|---|
| Head | `c140e51 docs(adr): UVO interop scope and domain/licence ownership` |
| Drift | **11 ahead / 0 behind** `origin/main` |
| UVO content | `docs/adr/0002-uvo-interop-scope-and-boundary.md` + `docs/adr/0003-domain-ownership-and-license.md` |
| Everything else on it | the onboarding programme: ledger, `commitlint`, `.githooks/commit-msg`, `docs/environment.md`, `docs/legal/{privacy,terms}.md`, `docs/runbooks/release.md`, the site footer component, ADR 0001, and the `codwen.*.json`/`package.json` updates |
| Blocking a merge | **nothing structural** - it is 0 behind, so `main` can fast-forward to it with no conflict. |
| Path to landing | `git push origin origin/chore/standard-onboarding:main` (a fast-forward), or a PR from GitHub's "Create a pull request" link printed by the push. |
| **Whose call** | the repo owner: `main` is protected, and this is an 11-commit programme, not a docs change. |
| **Outcome, 2026-12-07** | The owner asked for a fast-forward of `main`. It is **impossible**: the push is refused with `push declined due to repository rule violations` plus `7 of 7 required status checks are expected`, i.e. `main` is protected by a ruleset. The sanctioned path is a pull request, and **PR #51 already exists** (`dragoscv/axiom#51`), head `c32d1c7`, which now carries the two UVO ADRs *and* the replacement `AGENTS.md`. |
| **Why it is red** | For a reason that predates this work by 8 days: `main`'s own `ci.yml` run at its current tip (`886824b7`, 2026-11-29) is a **failure**, and the last green `ci.yml` on `main` is 2026-11-28 (`b44c5e5e`). The failing step in all four matrix jobs is **`Lint (Biome)`**. The branch touches **zero** files under `packages/`, so it neither causes nor can fix that. |
| **Also proven** | A local `typecheck` failure in `packages/apply/src/apply.ts` (8 errors) is likewise pre-existing: that file is byte-identical between `origin/main` and the branch. CI's red is `Lint (Biome)`, not typecheck. |

## standard - two refs, **the pushed one is mislabelled**

| | |
|---|---|
| Pushed ref | `origin/uvo/integration-note` = `2688afc` + **5 foreign commits** (a sibling's `rename` toolkit: `src/rename/*`, `.github/skills/rename/SKILL.md`, `templates/hooks/rename-guard.mjs`, `test/rename.test.mjs`) |
| Why | `2688afc` is **my** commit and it is clean (1 file, `docs/integrations/uvo.md`, +67). But I cut the branch from the local `main` tip, which carried the sibling's unlanded rename toolkit, so the branch as pushed is "rename toolkit + my doc", not "my doc". |
| Prepared alternative (local only, not pushed) | **`uvo/doc-only` = `62d9e83`** - built with git plumbing on top of `origin/main` (not on the foreign local `main`), carrying **exactly one** changed file. Proof: `git diff --name-status origin/main uvo/doc-only` prints only `A docs/integrations/uvo.md`. |
| Also true | the clone's local `main` is **6 ahead / 9 behind** `origin/main` with foreign *uncommitted* work (`LICENSE`, `catalog/facets/*`). `origin/main` was therefore deliberately not touched: a `main` push would be a non-fast-forward and a rebase would disturb another agent's draft. |
| Path to landing | either push `uvo/doc-only` and merge that one file, or force-update `uvo/integration-note` to `62d9e83` (a force-push of a branch this session created ~20 minutes earlier, whose 5 foreign commits remain reachable from the local `main`). The force-push needs the owner's approval; the clean push does not. |
| **Whose call** | the repo owner - specifically the force-push / branch-tidying choice. |

## codai - `docs/decisions/0016-uvo-adoption.md` - **landed**

Published `31b96cbaa905`, landed into `origin/main @ 2aacd65dc1`, verified on content. Nothing open.
(The ADR is numbered `0016`, not `0008`: `0008` is `0008-agent-pay-v0-financial-mandates.md`.)

---

## The one thing an agent should NOT do here

Merging a 9-to-11-commit onboarding programme into a repo's `main` on the owner's behalf. Each
branch mixes the UVO document with a programme this session did not author and did not gate, and
each repo's `main` is protected by convention. The correct agent action was to stage the documents
(which the earlier session did), push them somewhere durable, prove where they are, and hand the
merge decision over - which is what this brief exists to do.
