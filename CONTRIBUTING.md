# Contributing to UVO

Thank you for considering a contribution. UVO is a standard, so the bar for a
change is higher than for an application: a change to the specification or to a
canonical encoding changes what every implementation must do.

## Before you start

- Read `AGENTS.md` (the working rules) and `docs/limitations.md` (what is not
  proven today).
- For a specification change, open an issue describing the problem, the
  alternatives and the compatibility impact **before** writing code or prose.
- For a code change, look for the crate that owns the concern; the workspace is
  partitioned by concern on purpose.

## Building and testing

```powershell
cargo test --workspace
cargo run -p uvo-cli -- genesis
node conformance/harness/run.mjs --require-complete
```

## Verifying a change, in one command

```powershell
node scripts/verify.mjs                 # the Rust suite, the differential harness, the document gates
node scripts/verify.mjs --with-site     # also build the documentation site (needs pnpm)
node scripts/verify.mjs --with-mutation # also run the mutation gate (about half an hour)
node scripts/verify.mjs --skip cargo    # everything that does not need the Rust toolchain
```

It prints one verdict per step and exits non-zero if any step failed, so "green"
is a command with visible output rather than a claim. The gates it runs are the
ones `AGENTS.md` and `governance/LEVELS.md` name, and the same headless ones a
land runs through `scripts/land_gate.ps1`.

**Enable the pre-push guards** (once per clone — git runs them only when the
hooks path points at them):

```powershell
git config core.hooksPath .husky
```

`.husky/pre-push` runs the four cheap document guards
(`scripts/check-audit-scope-symbols.mjs`, `scripts/check-key-material-sites.mjs`,
`scripts/check-decision-records.mjs`, `scripts/check-owner-rows.mjs`) and builds
nothing. Skip it for a documentation-only push the way the land gate is skipped,
with `UVO_SKIP_PUSH_CHECKS=1`. On a clone made with a POSIX git, make it
executable once: `chmod +x .husky/pre-push`.

If you change an encoding, an id derivation or an engine rule, you **must**:

1. regenerate or extend the frozen vectors under `conformance/`,
2. make the independent implementations
   (`conformance/implementations/independent-js`,
   `conformance/implementations/independent-go`) pass them too — a change that
   only one implementation follows is not a change to a standard,
3. update `docs/invariants-status.md` if an invariant's status moved.

## Trust surfaces, and the owner ticket

Some files here change how every agent on the machine behaves rather than what
UVO does. Those are *trust surfaces*: a rule file, a hook, an instruction file or
`AGENTS.md` itself. An edit there can silently change what the next agent is
allowed to do, so a guard refuses it unless a **ticket the owner issued
interactively** covers the path:

```powershell
& "$env:USERPROFILE\.copilot\hooks\rules-ticket.ps1" -Issue -Hours 24 `
  -Reason "what the change is for" -Scope 'E:\gh\uvo\AGENTS.md'
& "$env:USERPROFILE\.copilot\hooks\rules-ticket.ps1" -Show   # expect: scope count = 1
```

Two traps, both measured: a scope written as `-Scope 'a','b'` and passed through
`pwsh -File` binds as **one** string, which authorises nothing while printing
`VALID` — check `scope count` instead; and a ticket is bound to this machine and
expires, so it is issued when the edit is ready rather than in advance.

`scripts/`, `docs/` and the workflows are **not** trust surfaces: a guard, a
verifier or a CI job is changed the ordinary way, with `node scripts/verify.mjs`
as the evidence.

## What a pull request must contain

- A Conventional Commit message (`feat(engine): …`, `fix(format): …`).
- Tests. A test named for a property must fail when the property is broken —
  mutation-check it, and say in the PR how you did.
- No new floating point in an economic path, and no new cryptographic primitive.
- If the behaviour is not fully proven, update `docs/limitations.md` in the same
  change. An honest limitation is welcome; an unstated one is a defect.

## Licensing of contributions

Contributions are accepted under the Apache License 2.0 (see `LICENSE`). By
submitting a pull request you confirm you have the right to license your
contribution under those terms. There is no separate CLA.

## Code of conduct

Be precise, be kind, and attack problems rather than people. Disagreement about
a specification is expected and useful; it is resolved with evidence (a test, a
vector, a proof sketch), not with volume.
