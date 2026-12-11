# Third-party notices

UVO is licensed under Apache-2.0 (see [`LICENSE`](LICENSE)). It builds on the
third-party components listed below. This file covers the **direct** dependencies
of the Rust workspace (declared in `Cargo.toml` under `[workspace.dependencies]`)
and of the documentation site (`site/package.json`). Each license is the SPDX
identifier published in that component's own manifest.

The full **transitive** dependency set is pinned in `Cargo.lock` (Rust) and
`site/pnpm-lock.yaml` (JavaScript); regenerate this file from those lockfiles with
a tool such as `cargo about` (Rust) or `license-checker` (JavaScript) whenever a
dependency changes.

## Rust — runtime dependencies

| Component | Version | License |
|---|---|---|
| `hide-identity` | =0.10.0 | Apache-2.0 |
| `hide-sign` | =0.10.0 | Apache-2.0 |
| `hide-format` | =0.10.0 | Apache-2.0 |
| `thiserror` | =2.0.21 | MIT OR Apache-2.0 |
| `sha2` | =0.11.1 | MIT OR Apache-2.0 |
| `hex` | =0.4.3 | MIT OR Apache-2.0 |
| `clap` | =4.6.7 | MIT OR Apache-2.0 |
| `tempfile` | =3.27.0 | MIT OR Apache-2.0 |
| `serde_json` | 1.0 (locked 1.0.157) | MIT OR Apache-2.0 |

## Rust — test-only dependencies

| Component | Version | License |
|---|---|---|
| `proptest` | =1.11.0 | MIT OR Apache-2.0 |

## JavaScript — documentation site (`site/`)

| Component | Version | License |
|---|---|---|
| `astro` | ^7.4.14 | MIT |
| `@astrojs/starlight` | ^0.43.2 | MIT |

## Cryptography boundary

UVO adds no cryptographic primitive of its own. Signatures and identity are
provided by HIDE (`hide-identity`, `hide-sign`, `hide-format`, pinned at
`=0.10.0`), consumed through `crates/uvo-hide`. See `AGENTS.md` — "Never invent
crypto".
