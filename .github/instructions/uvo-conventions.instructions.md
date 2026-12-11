---
description: 'UVO coding conventions — the invariants that are cheap to follow and expensive to get wrong. Applies to every file in the repository.'
applyTo: '**'
---

# UVO conventions

Read `AGENTS.md` first — it is the front door. The rules below hold across the
whole tree. They are enforced by review and by the conformance harness, not by a
linter, so a change that violates one is a correctness bug, not a style nit.

- **No float, ever.** Quantities are exact integers (`Quantity(u128)`); the wire
  format forbids floating point. A float in an economic amount is a correctness
  bug. When a metric is a ratio, compute it from integers and keep the precision
  explicit.
- **Determinism is the product.** No wall clock, no randomness, no external read
  inside a state transition. `F(S, T)` must be a pure function of its inputs on
  every machine.
- **One canonical encoding.** Deterministic CBOR (RFC 8949 §4.2.1): shortest-form
  integers, definite lengths only, ascending unique map keys, minimal bignum, no
  trailing bytes. An encoder must reject what a decoder would reject.
- **Never invent crypto.** Signatures and identity come from HIDE, pinned at
  `=0.10.0`, through `crates/uvo-hide`. UVO adds no primitive of its own.
- **AI has no implicit authority.** Every authority, human or machine, is a
  signed, scoped, revocable mandate; `uvo-authority::evaluate` is pure and denies
  by default.
- **Two implementations must keep agreeing.** A change to the encoding or the
  execution rules is not done until every implementation in
  `conformance/harness/implementations.json` agrees on the frozen vectors again.
- **This implementation issues nothing.** No token, no validator set, no custody,
  no deployed network. A coin is a separate programme with its own approval and a
  MiCA classification — never a side effect of a patch here.
- **A test named for a property must fail when that property breaks.**
  Mutation-check it the moment you name it. `docs/invariants-status.md` records
  which invariants have both a positive and a negative half.
- **No unfinished-work language.** Never leave `stub`, `placeholder`, `TODO` or
  "to be completed" in a delivered file. If something cannot be finished, list it
  in `docs/limitations.md` as a known gap and say why.
- **Line endings and encoding.** LF only, no BOM (`.gitattributes` pins
  `* text=auto eol=lf`). Never commit a real secret; `.env*` is git-ignored and
  `.env.example` is the template.

A change is not done until the verifying command has been run and its output
seen. "Green" means `cargo test --workspace` and
`node conformance/harness/run.mjs --require-complete` both pass.
