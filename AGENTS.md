# AGENTS.md - uvo

The first file an agent reads before touching this repository. It is deliberately short: it
states what is non-obvious and links out instead of inlining. `E:\gh\uvo` is its own git repo,
not a monorepo package.

## What this is

UVO (Unified Value Object) is an open specification for representing, owning and moving value as
**signed, canonically-encoded, deterministic state transitions** - independent of any currency,
chain, issuer or vendor. This repository is the reference implementation of that specification:
the spec text, a Rust protocol core, a deterministic execution engine, a frozen conformance corpus
with two independent implementations of it, an SDK set, a formal model, and the Genesis scenario.

"Working" means: every invariant INV-01..INV-20 has a positive and a negative test that fails when
the invariant is broken, the two independent implementations agree on the frozen vectors, the
canonical encoding is byte-exact, and `cargo test --workspace` plus the conformance harness are
green. It does **not** mean there is a network: the Genesis phase has no consensus, no P2P
transport and no custody. See `docs/limitations.md` for what is deliberately unfinished.

## Commands

Run these from the repository root. Rust workspace, pinned by `rust-toolchain.toml` (stable, MSRV 1.88).

    cargo test --workspace                     # the whole test suite (unit + INV-01..INV-20 + property tests)
    cargo run -p uvo-cli -- genesis            # the Genesis scenario; prints the conservation proof
    cargo run -p uvo-cli -- conformance run    # run the frozen vectors against the Rust reference

    # The differential harness: every registered implementation must agree on every frozen vector.
    # Set UVO_CLI_BIN to target\debug\uvo.exe to reuse a built binary instead of rebuilding.
    node conformance/harness/run.mjs --require-complete

    cargo +nightly fuzz run canonical_decode -- -runs=100000   # fuzz targets: canonical_decode,
    cargo +nightly fuzz run transaction_decode -- -runs=100000  # transaction_decode, scenario_apply

    node scripts/check-mutants.mjs                             # mutation gate: fails if a mutant survives
    node scripts/check-mutants-surfaces.mjs                    # mutation gate: benchmarks, sdk/wasm, fuzz

    node E:\gh\standard\bin\codwen.mjs validate --root .       # Codwen Standard: catalog + project doc
    node E:\gh\standard\bin\codwen.mjs check --root .          # Codwen Standard: the facet checks
    node scripts/check-ledger.mjs                              # the append-only tracker ledger

    # Formal model (needs Java + tla2tools.jar on the classpath):
    cd formal\tla; java -cp <tla2tools.jar> tlc2.TLC -deadlock -workers 4 -config UvoTransition.cfg UvoTransition.tla

## Layout

    crates/          11 Rust crates: uvo-types, uvo-format, uvo-crypto, uvo-hide, uvo-value,
                     uvo-ownership, uvo-authority, uvo-transaction, uvo-state, uvo-execution, uvo-storage
    apps/            uvo-cli (the Genesis + conformance CLI); uvo-node (local experimental HTTP service)
    spec/            the normative specification: UVO-0000..UVO-00NN, indexed by spec/registry.json
    conformance/     frozen vectors (encoding, rejections, scenarios) + the differential harness
                     and implementations/{independent-js,independent-go}, two independent implementations that import no uvo-* crate
    sdk/             node, python, go, wasm - each checked against the same frozen vectors
    formal/          the TLA+ transition model and the invariant catalogue
    fuzz/            cargo-fuzz targets with a seeded corpus
    benchmarks/      a standalone crate for throughput / latency / state-growth / PQC cost
    docs/            the plan, limitations, invariant status, threat and trust models, glossary
    governance/      contribution levels and recorded decisions
    site/            the Astro documentation site
    cross-repo-docs/ the integration notes that belong in HIDE, axiom, standard and codai

## Invariants

Rules that are cheap to follow and expensive to get wrong.

- **No float, ever.** Quantities are exact integers (`Quantity(u128)`); the wire format forbids
  floating point. A float in an economic amount is a correctness bug, not a style issue.
- **Determinism is the product.** No wall clock, no randomness, no external read inside a state
  transition. `F(S, T)` must be a pure function of the inputs on every machine.
- **One canonical encoding.** Deterministic CBOR (RFC 8949 4.2.1): shortest-form integers, definite
  lengths only, ascending unique map keys, minimal bignum, no trailing bytes. Encoders must reject
  what decoders would reject; `crates/uvo-format/tests/properties.rs` pins this.
- **Never invent crypto.** Signatures and identity come from HIDE, pinned at `=0.10.0` (hybrid
  Ed25519 + ML-DSA-65) via `crates/uvo-hide`. UVO adds no primitive of its own.
- **AI has no implicit authority.** Every authority, human or machine, is a signed, scoped,
  revocable mandate; `uvo-authority::evaluate` is pure and denies by default.
- **Two implementations must keep agreeing.** A change to the encoding or the execution rules is
  not done until every implementation listed in `conformance/harness/implementations.json` agrees on the frozen vectors again.
  A single-implementation "standard" is not a standard.
- **This implementation issues nothing.** The standard may describe a native-asset profile
  (`governance/DECISIONS.md`, GD-0002), but the code in this repository ships no token, runs no
  validator set and holds nothing for anyone, and no network is deployed. A coin, a presale or
  custody is a separate programme that needs its own approval and a MiCA classification first -
  it is never a side effect of a patch here.
- **A test named for a property must fail when that property breaks.** Mutation-check it the moment
  you name it; `docs/invariants-status.md` records which invariants have both halves.
- **No unfinished-work language.** Never leave `stub`, `placeholder`, `TODO` or "to be completed" in
  a delivered file. If something cannot be finished, list it in `docs/limitations.md` as a known gap
  and say why.
- Never commit a real secret; `.env*` is git-ignored and `.env.example` is the template.
- A change is not done until the verifying command has been run and its output seen.

## Where the deeper docs live

- `docs/README.md` - the index of every document in this repo.
- `docs/00-master-plan.md` - the plan of record; `docs/02-parallel-build-plan.md` - the wave breakdown.
- `docs/limitations.md` - every property that is NOT proven, and why. Read before claiming anything.
- `docs/invariants-status.md` - per-invariant status: definition, positive test, negative test.
- `docs/threat-model.md`, `docs/trust-model.md` - what is and is not protected, per profile.
- `spec/registry.json` - the canonical list of specification documents and their status.
- `cross-repo-docs/LANDING-MANIFEST.md` - the integration notes' state in each sibling repo.
- `governance/LEVELS.md` - the maturity ladder and which level this repo currently meets.
