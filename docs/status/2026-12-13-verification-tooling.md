# The verification tooling — what runs where, and what each piece protects

- **Prepared:** 2026-12-13.
- **Why this file exists:** the repository gained seven pieces of machinery in two
  days (a one-command verifier, three document guards, a scope guard, a pre-push
  hook and a separate mutation workflow), and "which gate runs where" is the kind of fact that decays
  silently — a hook nobody enabled looks identical to a hook that never fires.
  Each row below states where the piece runs, what it protects and what it does
  **not** do; the authoritative commands stay in `AGENTS.md`, `CONTRIBUTING.md`
  and each script's own header.

## The pieces

| Piece | Runs where | What it protects |
|---|---|---|
| `scripts/verify.mjs` | by hand, and in a review | the Definition of Done in one command: the workspace suite, the differential conformance harness and the document gates, one verdict per step, non-zero if any step failed. `--with-site` adds the site build, `--with-mutation` the two mutation gates, `--skip <step>` a subset. |
| `scripts/check-verify-coverage.mjs` | CI job `guards`, the land gate, the verifier | that no gate a workflow runs is missing from the verifier — the two lists live in different files and neither reads the other. Also that an exception with a reason is not stale. |
| `scripts/check-mutant-scope.mjs` | `.github/workflows/mutation.yml`, the verifier | that the recorded mutation numbers still describe the scope: `cargo mutants --list` enumerates it in seconds (no build) and the count, and the digest when the record carries one, must match. |
| `scripts/check-key-material-sites.mjs` | CI job `guards`, the land gate, the pre-push hook, the verifier | that a new place which materialises signing key material carries an explicit `key-material-ok: <reason>` — where a signing key comes into being is a security-relevant change. |
| `scripts/check-audit-scope-symbols.mjs` | CI job `guards`, the land gate, the pre-push hook, the verifier | that every path and symbol named in `docs/audit-scope.md` still exists — a rename would otherwise turn a priced engagement scope into a scope for code that is not there. |
| `scripts/check-decision-records.mjs` | CI job `guards`, the land gate, the verifier | that `governance/DECISIONS.md` and `docs/decisions/` agree: every `GD-` row names a record file that exists, the file's number matches its row, and no record file sits there unnamed. A decision log that quietly loses its reasoning is the failure this catches. |
| `scripts/check-owner-rows.mjs` | CI job `guards`, the land gate, the verifier | that each open owner decision (`OWN-` rows) has a section outside the table saying **what would close it** and naming an artifact that exists. A row that only says "open" tells a reader nothing about who unblocks it. |
| `scripts/check-site-numbers.mjs` | CI job `site` (after the build), and the verifier's `--with-site` arm | that the **rendered** page carries the numbers the record carries (`docs/mutation-latest.json`): the published limitations mirror cannot silently drift from the measurement, and a record with survivors refuses to be presented as fine. |
| `.husky/pre-push` | a push, where `git config core.hooksPath .husky` is set | the two cheap guards above, before the CI round trip. It builds nothing, so the cost is about a second; `UVO_SKIP_PUSH_CHECKS=1` is the documented skip. |
| `.github/workflows/mutation.yml` | a push and a pull request | the blocking mutation gate, in a workflow **without** a `concurrency` block: measured 2026-12-13, three consecutive pushes cancelled three mutation runs through `ci.yml`'s `cancel-in-progress`, so the gate delivered no verdict at all. |
| `docs/mutation-latest.json` | written by `node scripts/check-mutation-doc.mjs --from-target` | the machine-readable record the documents are checked against. It now carries the **commit sha** the run measured and a **digest of the mutant list**, so a reader can tell whether the numbers describe the tree in front of them. |

## What each piece does NOT do

- **The verifier does not decide anything.** It reports the gates' verdicts; every
  judgement belongs to the gate it runs.
- **The coverage guard checks presence, not force.** A gate behind
  `--with-mutation` is present but only runs when asked, deliberately.
- **The scope guard does not run the mutation gate.** It compares the scope with
  the record; whether any mutant survives is the gate's answer, half an hour away.
- **The key-material guard is a source-level rule.** It cannot see a key
  materialised through a path it does not name, which is why its pattern list and
  its markers live in one place and are meant to grow with the code.
- **The audit-scope guard reads text.** A symbol that appears only in a comment
  counts as present.
- **The owner-rows guard checks presence, not attribution.** It requires that
  some section outside the table names the row's id and names a file that
  exists; it does **not** judge whether that section is that row's own closure.
  A paragraph that lists several open rows therefore satisfies each of them, as
  the shared "Prepared for the third parties" paragraph does today. Closing that
  gap would mean parsing intent, which is a reviewer's job; the guard's job is to
  make sure a row cannot sit there with no pointer at all.
- **The decision-records guard checks the pair, not the content.** It requires a
  record file per `GD-` row and no orphan file; whether the record says what the
  row decided is a reader's question.
- **The pre-push hook is not installed by cloning.** Git runs hooks from
  `core.hooksPath`, so a fresh clone runs nothing until that is set; the file is
  there, and `CONTRIBUTING.md` says how to enable it. On a POSIX clone it also
  needs `chmod +x`.
- **Nothing here is a substitute for the audit.** These are gates over this
  repository's own claims; `docs/audit-scope.md` is the surface an independent
  auditor would price, and no audit is commissioned.

## Why the duplication is deliberate

Four of the pieces run in more than one place, and that is the point rather than
an oversight: the same guard is cheap enough to run at the three moments a mistake
can be caught — before a push (the hook), before a land (the land gate) and on a
push (CI) — and a guard that runs in only one of those is a guard whose failure
arrives at the wrong time. `scripts/check-verify-coverage.mjs` is what keeps that
set from silently shrinking.
