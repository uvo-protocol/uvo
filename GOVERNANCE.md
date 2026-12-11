# Governance

UVO is a standard, and the point of a standard is that it stays useful even if
its original authors stop working on it. This document states how decisions are
made and how the standard changes.

## Principles

1. **Implementations, not authors, define the standard.** A rule that only the
   reference implementation follows is not part of UVO until a second
   independent implementation agrees on the same vectors.
2. **No token, no vote, no capture.** There is no on-chain or token-weighted
   governance. Decisions are made on technical merit and are recorded publicly.
3. **Backwards compatibility is a promise, not a preference.** A canonical
   encoding, an id derivation or an invariant changes only with an explicit
   compatibility note and a migration path.
4. **Honesty about weakness.** A limitation that is written down is acceptable;
   one that is hidden is a defect. `docs/limitations.md` is part of the
   specification surface.

## How a decision is made

- **Small changes** (a clarification, a test, a non-normative document) are made
  through a pull request and reviewed by maintainers.
- **Normative changes** (an encoding, an id derivation, an invariant, an
  instruction) require a **decision record** under `docs/decisions/` describing
  the problem, the options considered and the compatibility impact, and they
  require **two implementations** to pass the resulting vectors before they are
  accepted.
- **Breaking changes** carry a migration note in the changelog and are announced
  before they land.

## Levels

The project grants readiness **per profile**, not globally (see
`docs/00-master-plan.md` §11). A local registry can reach a level before a public
network does. The launch gate for a "Standard Ready" claim is explicit:

> At least **two independent implementations** that accept the same valid
> vectors, reject the same invalid vectors, and produce identical results for
> the same transitions.

Today that gate is satisfied **for the conformance vector set** — the Rust
reference and the independent JavaScript implementation agree on every frozen
vector (`node conformance/harness/run.mjs --require-complete`). It is **not**
satisfied for the whole surface, because most of the surface is not implemented
(see `docs/limitations.md`).

## The name

"UVO" is a **provisional** name. Legal clearance for software and financial
classes (Nice 9/36/42) is the owner's decision and is not yet obtained, and a
reading of the public registers on 2026-12-11 could **not** confirm the
automotive-mark collision that was originally recorded
(`docs/legal/trademark-search-OWN-1.md`); classes 9 and 42 are nevertheless
crowded with `...UVO...` marks, so the provisional status stands. The standard is
designed so that a rename is a documentation change, not a semantic one.

## Composition

The initial technical council is not yet formed. Until it is, changes are made by
the maintainers of the repository, and the two-implementation rule above is the
check on unilateral change.
