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

## Regression ratchet (`scripts/bench-ratchet.mjs`)

`scripts/bench-ratchet.mjs` runs this binary, parses the numbers it prints, and
compares them with a committed baseline (`benchmarks/baseline.json`). It exits
non-zero when a metric regresses past a stated tolerance, so a performance
regression becomes a visible failure instead of a silent drift.

```
node scripts/bench-ratchet.mjs                     # compare vs baseline, fail on regression
node scripts/bench-ratchet.mjs --write-baseline    # record the current run as the baseline
node scripts/bench-ratchet.mjs --runs 5            # median of 5 whole-program runs
node scripts/bench-ratchet.mjs --deterministic-only  # enforce only the machine-independent metrics
node scripts/bench-ratchet.mjs --report-only       # never fail; just report
node scripts/bench-ratchet.mjs --json              # one JSON line (machine-readable)
node scripts/bench-ratchet.mjs --summary FILE      # append a Markdown table to FILE
node scripts/bench-ratchet.mjs --simulate-regression throughput.issue.N100=0.5  # self-test aid
```

The tooling defaults to the binary at `benchmarks/target/release/uvo-benchmarks`
and builds it if it is missing; set `UVO_BENCH_BIN` to use a prebuilt binary.

### Two kinds of metric

- **Timing metrics** (throughput, the canonical codec latencies) depend on the
  machine and its load. They carry a **generous tolerance** (default 60%,
  overridable with `--tolerance`) so the gate flags a real regression rather than
  jitter. **CI timing is noisy**: a shared runner with bursty neighbours can swing
  a throughput row by tens of percent between runs, so a tight timing gate on CI
  would be flaky - and a flaky gate is worse than no gate. Tighten the tolerance
  only once your own numbers have proven stable over many runs.
- **Deterministic metrics** are a pure function of the encoding and must be
  identical on every machine: the `State::to_bytes()` byte counts and the
  `u128::MAX` canonical size. They carry **tolerance 0** and are the only metrics
  safe to enforce on a shared CI runner. `--deterministic-only` enforces exactly
  these and reports the timing metrics as advisory; that is the mode
  `.github/workflows/benchmarks.yml` runs.

### The baseline

`benchmarks/baseline.json` is a **REAL measured run**, recorded with
`node scripts/bench-ratchet.mjs --write-baseline --runs 5`. The file records the
machine (CPU, core count, OS, memory, Node and `rustc` versions) and the run
count alongside the values, so a reader can judge whether a comparison is
meaningful. It is regenerated, never hand-edited, and a change to it should be
justified by the measurement, not by the desire to make a red gate green.

The committed baseline was recorded on: **Intel Core i9-14900K, 32 cores,
Windows 11 (win32/x64), 192 GB RAM, Node v26.1.0** - a **loaded developer
workstation**, so its timing values sit near the low end of what the hardware can
do. On that machine, five back-to-back runs produced byte-identical state-growth
counts every time (26351 / 256754 / 2560754 bytes) while the throughput rows
swung by up to ~40%; the 60% default tolerance reflects that measured spread.
