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

If you change an encoding, an id derivation or an engine rule, you **must**:

1. regenerate or extend the frozen vectors under `conformance/`,
2. make the independent implementations
   (`conformance/implementations/independent-js`,
   `conformance/implementations/independent-go`) pass them too — a change that
   only one implementation follows is not a change to a standard,
3. update `docs/invariants-status.md` if an invariant's status moved.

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
