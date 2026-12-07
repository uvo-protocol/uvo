# Integration: how the UVO project adopts the Codwen Standard

Status: **proposal** · Date: 2026-12-07 · Audience: Standard maintainers

## Purpose

The independent project **UVO (Universal Value Object)** — a monetary-neutral economic protocol,
Rust reference implementation + TS/Python SDKs, Apache-2.0, its own GitHub org `uvo-protocol` —
adopts the **Codwen Standard** as its quality framework, exactly as **HIDE** and **Axiom** do.
This page records the onboarding contract and answers one question the Standard maintainers care
about: **does UVO need a NEW facet, or can it onboard with what the catalog already has?**

## Decision

**No new facet is required for onboarding.** UVO onboards with the existing `core` (+ `library`)
profile using the standard `init` / `apply` / `track init` flow. A new **JSON facet file** may be
warranted later (see "Possible future facet" below), but it is **not** a prerequisite and adding a
capability must remain a **new JSON facet file — never `src/` engine code** (catalog invariant).

## Onboarding contract (what UVO must produce to pass `codwen check`)

Files (order matters; most are scaffolded by `codwen apply --write`, which never overwrites):

1. `codwen.standard.json` — from `codwen init --write`; profiles/surfaces derived.
2. `codwen.platform.json` — keep **only** the sections UVO actually has.
3. `AGENTS.md` — real content (not a stub): what UVO is, the Rust + pnpm/uv commands, allowed/forbidden deps.
4. `README.md`, `docs/README.md`.
5. `LICENSE` (Apache-2.0) — mirrored in `Cargo.toml` (`license = "Apache-2.0"`) and `package.json`.
6. `.gitignore`, `.gitattributes` (`* text=auto eol=lf`, `*.ledger.jsonl merge=union`), `.editorconfig`.
7. `.env.example` (names only), `.github/dependabot.yml`, `SECURITY.md`, `CHANGELOG.md`.
8. Runtime pin: `rust-toolchain.toml` (MSRV ≥ 1.88 to match HIDE), plus `.nvmrc`/`.python-version`.
9. CI: `.github/workflows/standard.yml` (warn-only check) + `.github/workflows/ci.yml` (lint/typecheck/test).
10. `scripts/verify-provenance.mjs`; the ledger `.agentq/ledgers.json` + `docs/UVO-TRACKER.ledger.jsonl`.

Commands (point at the checkout until `@codwen/standard` is on PATH):

```
node E:\gh\standard\bin\codwen.mjs check --root . --verbose
node E:\gh\standard\bin\codwen.mjs validate
node E:\gh\standard\bin\codwen.mjs init --write
node E:\gh\standard\bin\codwen.mjs apply            # dry-run
node E:\gh\standard\bin\codwen.mjs apply --write
node E:\gh\standard\bin\codwen.mjs track init --ledger uvo
node E:\gh\standard\bin\codwen.mjs check --root .   # expect "[ok] no blocking findings"
```

## Facts UVO relies on (verified against the catalog)

- Every top-level field of both documents is **optional** — nothing is `required`.
- `core` is always implied; `library` is derived from `codwen.project.json` `kind`.
- `apply` **never overwrites**; `check` exits `0` unless a facet is `enforce:error/new` (or `--strict`).
- The ledger is append-only `*.ledger.jsonl` with `merge=union`; generated CSV/MD views must be
  regenerated (`codwen track view`), never hand-edited.

## Possible future facet (only if the ecosystem justifies it)

If several repos start emitting UVO declarations (e.g. a `uvo.standard.json` beside
`codwen.standard.json`, with an asset/domain/algorithm registry), a **`uvo.declaration` facet** could
be added as a new JSON file under `catalog/` so `codwen check` can validate it. Proposed checks:
"declares its algorithm registry with explicit version fields", "asset classes are closed enums",
"no floating-point in economic fields", "canonical encoding named". **Not proposed now** — premature.

## Related

- `E:\gh\uvo\research\standard-inventory.md` (full evidence + recipe)
- `E:\gh\uvo\docs\00-master-plan.md`, `E:\gh\uvo\cross-repo-docs\LANDING-MANIFEST.md`
- HIDE/axiom `codwen.standard.json` (reference adopters)
