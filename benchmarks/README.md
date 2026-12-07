# UVO benchmarks

A small, `std`-only benchmark binary (no external crates) that measures the UVO
engine and its canonical codec on the machine that runs it. It depends on the
uvo crates **by path**, so it always measures the working tree.

This crate is a **standalone workspace**: `benchmarks/Cargo.toml` declares its own
empty `[workspace]` table, so it is deliberately *not* a member of the root
workspace at `E:\gh\uvo\Cargo.toml`. That root manifest is not touched, and the
harness builds on its own.

## How to run it

From the repository root:

```
cargo run --release --manifest-path benchmarks/Cargo.toml
```

Or, equivalently, from inside this directory (`benchmarks/`):

```
cargo run --release
```

Use `--release`. A debug build is typically 10–50× slower and its numbers are
not worth reporting; the crate's release profile matches the workspace's
(`lto = "thin"`, `codegen-units = 1`).

## What each number means

### 1. `apply` throughput

For a state holding **N objects** (N = 100, 1_000, 10_000), the harness times a
loop of `uvo_execution::apply(state, tx, auth)` calls and reports
**transactions per second**:

- **Issue** — each transaction mints one object to a recipient.
- **Transfer** — each transaction consumes one existing object and re-creates the
  same amount to the holder (a valid, conservative move).

Every call is applied to the *same* starting state (with a distinct `nonce` per
transaction, so no replay), so N stays fixed and the figure reflects the cost of
`apply` at that state size. Note that `apply` **clones the whole state** before
mutating it, so throughput falls as N grows — that clone is a real part of the
engine's cost, not an artefact.

Iteration counts are reduced as N grows (5 000 → 2 000 → 500) to keep the total
runtime bounded.

### 2. Latency of `Transaction::id()` and the canonical codec

For one transfer transaction, the harness takes `K = 1_000` single-call timings
and reports the **median** in microseconds (µs) for:

- `Transaction::id()` — SHA-256 over the canonical body.
- `to_canonical(transfer)` — canonical encode (deterministic CBOR).
- `from_canonical(transfer)` — canonical decode + strict validation.

### 3. State growth

Bytes of `State::to_bytes()` (the canonical encoding of the whole state) after
**N transfers**, applied in a chain: each transfer consumes the object the
previous one produced. The "bytes/transfer" column is the total divided by N.
Because each step clones the growing state, this stage is O(N²) and dominates
the run time at N = 10 000; that is expected.

### 4. Large-quantity codec

The canonical size in bytes and the median encode/decode latency (µs) of
`u128::MAX` encoded as a UVO `Quantity`. A large quantity needs a CBOR bignum
(tag 2), so this is the expensive end of the quantity codec.

## Measurement discipline

- Every number here is **MEASURED on this machine** — the exact figures depend on
  CPU, memory, OS, compiler version and load at the time of the run.
- These are **local, single-process, in-memory microbenchmarks**. They are **not**
  a network benchmark, not a storage benchmark, and they involve **no
  signatures** (the harness feeds a pre-verified `AuthReport`).
- The figures are **not a protocol guarantee**: they say nothing about how any
  implementation, on any other machine, will perform. Report them as measured on
  a named machine, never as a specification.
- Take a median over several runs of the whole program if you need stability; the
  first run on a cold cache is usually slower.
