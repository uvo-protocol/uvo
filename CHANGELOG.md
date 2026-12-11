# Changelog

All notable changes to UVO are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

UVO is **pre-1.0**: until `1.0.0`, the wire format, the specification documents
and the SDK surfaces may change between minor versions, and a release may contain
breaking changes. Each such change is listed explicitly below, under a
`### Changed` / `### Removed` heading, so an upgrade is a decision and not a
surprise. Versioning follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html)
once the project reaches 1.0.0.

## [Unreleased]

### Added

- **A third independent implementation**
  (`conformance/implementations/independent-python/run.py`, Python standard library
  only, importing no `uvo-*` crate). The differential harness now compares the Rust
  reference, three independent implementations (JavaScript, Go, Python) and three
  SDK harnesses (`sdk-node`, `sdk-python`, `sdk-go`) over the frozen vectors, so
  Level 11 (Standard Ready) is met for the frozen set.
- **`crates/uvo-sim`** — the deterministic economic simulator (UVO-0018): a seeded
  `Config`, an exact-rational metric set (no float anywhere) and the
  `uvo simulate` CLI command. `spec/registry.json` build axis: `implemented`.
- **`crates/uvo-accounting`** — the accounting profile (UVO-0018b):
  `post`/`balance_sheet`/`assert_balanced` over the engine, with the
  `Assets = Liabilities + Equity` golden check. `spec/registry.json` build axis:
  `implemented`.
- **Full delegation-chain evaluation** in `uvo-authority`
  (`verify_delegation_chain`): a sub-mandate is checked against its whole ancestry to
  the root principal, with no amplification at any hop and a bounded depth.
- The TLA+ model now checks **six** invariants (INV-03 added) and is enforced by a
  blocking CI job (`scripts/check-formal.mjs`).
- `scripts/land_gate.ps1` (the `agentq` land gate) and the Codwen-Standard
  conformance files (`codwen.platform.json` real facts, `attestations`,
  `CHANGELOG.md`, `.github/instructions/`, `.github/skills/`, `THIRD-PARTY-NOTICES.md`,
  `sbom.json`, `package.json`).

### Changed

- Every external-standard claim in `spec/` now cites its source (RFC 8949 §4.2.1 and
  §4.2.2, FIPS 204, W3C VC 2.0, RDFC-1.0, ISO 20022, MiCA); the "one canonical
  encoding" claim is scoped to UVO's CBOR, and the Ed25519 + ML-DSA signature
  combiner is stated as UVO/HIDE's own construction, not a standardised scheme.
- `apps/uvo-node` runs its child processes asynchronously with a bounded timeout, so
  `/health` and `/v1/specs` answer during a long conformance run.
- `governance/LEVELS.md` records the chosen finish line (Genesis-complete +
  Standard-Ready for the frozen vector set); levels 1, 2, 3, 4 and 11 are met.

### Notes

- `crates/uvo-sim` and `crates/uvo-accounting` are covered by
  `cargo test --workspace` but are not yet in the mutation scope
  (`.cargo/mutants.toml`); their metric/PRNG internals need golden tests first.

## [0.1.0] - 2026-12-10

The Genesis release: a local, deterministic value-object engine — no network, no
consensus, no custody.

### Added

- The normative specification under `spec/` (UVO-0000..UVO-00NN), indexed by
  `spec/registry.json`, with each entry carrying the two independent axes
  `status` (document maturity) and `build` (implementation state) — GD-0003.
- Eleven Rust crates (`crates/`) forming the protocol core: types, canonical
  format, the crypto boundary, the HIDE identity layer, value, ownership,
  authority, transaction, execution, state and storage.
- The deterministic execution engine and its instruction set, including
  `BURN`/`CONSUME` (GD-0004), `REDEEM` (GD-0005), `EXCHANGE` (GD-0006), `LEASE`
  (GD-0007), `PLEDGE` (GD-0008), `LEND` (GD-0009), `ATTEST` (GD-0010) and
  `PROVE` (GD-0011).
- A frozen conformance corpus with two independent implementations
  (`conformance/implementations/{independent-js,independent-go}`) and the
  differential harness `node conformance/harness/run.mjs --require-complete`,
  which fails on any disagreement.
- The `uvo-cli` Genesis scenario and the local experimental `uvo-node` HTTP
  service.
- SDKs for Node, Python, Go and WebAssembly (`sdk/`), each checked against the
  same frozen vectors.
- A TLA+ transition model and an invariant catalogue (`formal/`), `cargo-fuzz`
  targets (`fuzz/`) and a standalone benchmark crate (`benchmarks/`).
- The Astro documentation site (`site/`), published at
  <https://uvo.apps.codwen.com>.

### Changed

- `SWAP` is an alias of `EXCHANGE`, not a separate instruction — one
  discriminant, one applier (GD-0006).

### Deprecated

- Nothing is deprecated yet; there is no earlier release to keep compatible.

### Notes

- `INV-01`..`INV-20` each carry a positive and a negative test that fails when
  the invariant is broken; the per-invariant status is in
  `docs/invariants-status.md`.
- The properties that are deliberately **not** proven — consensus, P2P transport
  and custody among them — are listed in `docs/limitations.md`.
- This implementation issues nothing: no token, no validator set, no network.
  The standard may describe a native-asset profile, but the reference
  implementation ships no asset (see `governance/DECISIONS.md` GD-0002 and D9).

[0.1.0]: https://github.com/uvo-protocol/uvo/releases/tag/v0.1.0
