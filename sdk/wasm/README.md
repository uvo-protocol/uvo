# uvo-wasm

WebAssembly bindings for the [UVO protocol](../../README.md) deterministic core.
It lets a browser or Node host canonicalise values, inspect signed transactions
and run the state-transition function `F(S, T) = S'` — without reimplementing
any of it in JavaScript.

This crate is standalone: it is excluded from the root workspace and carries its
own `[workspace]` table. It depends only on `uvo-format`, `uvo-transaction`,
`uvo-execution`, `uvo-state`, `uvo-types` and `wasm-bindgen`.

## What it exposes

| Function | Signature | What it does |
| --- | --- | --- |
| `canonical_encode` | `(bytes: Uint8Array) => Uint8Array` | Validates that the bytes are the canonical encoding of a UVO value (signed transaction, transaction, transaction body or domain state) and returns those exact bytes. Errors if the input is not canonical. |
| `decode_transaction` | `(bytes: Uint8Array) => string` | Decodes a **canonical signed transaction** and returns a JSON summary: tx id, `domain`, `chain`, `timestamp`, `nonce`, `instruction`, a per-instruction `body`, the `signers` and the `signatures` count. |
| `apply_transactions` | `(state: Uint8Array, txs: Uint8Array) => Uint8Array` | Applies a length-prefixed sequence of transactions to a canonical domain state and returns the new state bytes. |

### `apply_transactions` input framing

`txs` is a flat sequence of records, each a **4-byte big-endian `u32` length**
followed by exactly that many bytes holding one canonical transaction (a bare
`Transaction`, or a `SignedTransaction` whose inner transaction is used). The
sequence runs to the end of the buffer. A truncated prefix, or a length past the
end of the buffer, is an error, as is the first economically rejected
transaction — no partial state is produced.

## The crypto boundary is yours

The engine's own documentation is explicit: signature *validity* is the identity
layer's (HIDE's) job, and the economic decision is this core's job. This binding
keeps that split:

- It performs **no cryptography**. It never verifies and never produces a
  signature, and it does not depend on any cryptographic crate.
- The engine asks for an auth report naming the signers whose signatures were
  cryptographically verified. Because the binding cannot verify signatures, it
  **marks every declared signer as verified** and says so plainly. Only pass
  transaction bytes whose signatures you have already checked with HIDE.
- Everything after that — domain binding, signer set, authority, conservation
  (INV-01), double-spend (INV-02), replay (INV-12), locks (INV-13) — is enforced
  by the deterministic core exactly as it is anywhere else.

## Build

From the repository root:

```sh
cargo build --target wasm32-unknown-unknown --manifest-path sdk/wasm/Cargo.toml
```

or a release artifact:

```sh
cargo build --release --target wasm32-unknown-unknown --manifest-path sdk/wasm/Cargo.toml
```

The output is a `cdylib` under
`target/wasm32-unknown-unknown/{debug,release}/uvo_wasm.wasm` (the crate also
builds an `rlib`). To generate bindings for a bundler or Node, point
`wasm-bindgen`/`wasm-pack` at that `.wasm` as usual; the crate itself only
produces the core module.

### Note on wasm32 and randomness

Nothing in this crate needs an OS random source. If a *transitive* dependency
pulled in for a native build ever requires one on `wasm32-unknown-unknown`, the
final application build must enable that crate's wasm backend (the common case
is `getrandom` with its `js` feature). That is a consumer-side build setting, not
a dependency of this crate.
