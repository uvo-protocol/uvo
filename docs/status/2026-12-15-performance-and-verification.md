# Performance and verification, 2026-12-15

**What this records.** One round of work widened the formal model to every
instruction and added a single-round ordering model, taught the engine to walk the
whole delegation chain, added a mutation scope-drift guard, and re-measured and
re-recorded the mutation numbers. This note records the verification result and the
measured performance of the UVO engine, and -- in the same place -- what they do
NOT establish.

## Performance: the benchmark ratchet (MEASURED, 3 whole-program runs)

`node scripts/bench-ratchet.mjs --runs 3` runs the benchmark binary
(`benchmarks/`, release profile) and compares it with the committed baseline
(`benchmarks/baseline.json`). Every metric passed; the machine-independent
(deterministic) metrics are byte-identical to the baseline, so the round added no
encoding or state-growth regression.

| metric | baseline | current | delta | tolerance | status |
|---|---|---|---|---|---|
| throughput.issue.N100 | 239743 | 267272 | +11.5% | 60% | ok |
| throughput.issue.N1000 | 10646 | 34010 | +219.5% | 60% | ok |
| throughput.issue.N10000 | 587 | 712 | +21.3% | 60% | ok |
| throughput.transfer.N100 | 212954 | 277199 | +30.2% | 60% | ok |
| throughput.transfer.N1000 | 41385 | 48950 | +18.3% | 60% | ok |
| throughput.transfer.N10000 | 739 | 780 | +5.5% | 60% | ok |
| latency.tx_id_us | 0.5 | 0.5 | 0.0% | 60% | ok |
| latency.to_canonical_us | 0.3 | 0.4 | +33.3% | 60% | ok |
| latency.from_canonical_us | 0.4 | 0.3 | -25.0% | 60% | ok |
| state_growth.bytes.N100 | 26351 | 26351 | 0.0% | **0%** | ok |
| state_growth.bytes.N1000 | 256754 | 256754 | 0.0% | **0%** | ok |
| state_growth.bytes.N10000 | 2560754 | 2560754 | 0.0% | **0%** | ok |
| codec.large_quantity.size_bytes | 18 | 18 | 0.0% | **0%** | ok |
| codec.large_quantity.encode_us | 0.1 | 0.1 | 0.0% | 60% | ok |
| codec.large_quantity.decode_us | 0.0 | 0.0 | 0.0% | 60% | ok |

The deterministic metrics (`state_growth.*` and `codec.large_quantity.size_bytes`)
carry tolerance 0 and are the only ones CI enforces
(`.github/workflows/benchmarks.yml` runs `--deterministic-only`); the timing metrics
are local microbenchmarks on a loaded developer workstation (Intel Core i9-14900K,
32 cores), reported with the baseline's generous 60% tolerance, and are not a
protocol guarantee.

## The one-command verification

`node scripts/verify.mjs` runs every gate the repository names, in order. With the
mutation gates re-recorded, the whole set is green (13 steps; the `site` and
`mutation` steps are opt-in and not in the default set):

| Step | Verdict |
|---|---|
| cargo (`cargo test --workspace`) | PASS |
| conformance (`node conformance/harness/run.mjs --require-complete`) | PASS |
| ledger | PASS |
| spec-status | PASS |
| formal (`node scripts/check-formal.mjs`, 2 models) | PASS |
| mutation-doc | PASS |
| mutant-scope | PASS |
| edge-files | PASS |
| key-material | PASS |
| audit-scope | PASS |
| decision-records | PASS |
| owner-rows | PASS |
| verify-coverage | PASS |

## The mutation gate (MEASURED, full scope)

`node scripts/check-mutants.mjs -j 8` over the 18 files in
`.cargo/mutants.toml`:

    1150 mutants tested in 16m: 1002 caught, 148 unviable

`0 missed`, `0 timeout`; recorded in `docs/mutation-latest.json` at sha
`ba6f8bcb3103` and checked by `scripts/check-mutation-doc.mjs` and
`scripts/check-mutant-scope.mjs`. The two mutants the round's first run left
uncaught -- the strict `<` in `uvo-authority`'s unsigned delegation walk -- are
now pinned by `the_unsigned_walk_enforces_the_validity_window` in
`crates/uvo-authority/tests/mutation_coverage.rs`, so a `valid_from` boundary is
observable where the previous test used `valid_from = 0`.

**Scope widened the same day.** The run above is the 18-file scope this
measurement was taken over. Later on 2026-12-15 the two network crates
(`uvo-hotstuff`, `uvo-transport`) were added to `.cargo/mutants.toml` and the
gate was re-run over 26 files; the record now carrying those totals is
`docs/mutation-latest.json`, stated in `docs/limitations.md` and pinned by
`scripts/check-mutant-scope.mjs`, which refuses a crate that is neither examined
nor explicitly excused. The numbers in this section are the measurement of the
scope as it stood when it was taken and are deliberately left as they were.

## What these numbers do NOT establish

- **No security proof.** The benchmark measures the engine's in-memory cost; the
  mutation gate measures what the tests pin. Neither says anything about whether
  the design is secure, and no audit is commissioned (`docs/audit-scope.md`).
- **Timing is machine-dependent.** The throughput and latency rows are local,
  single-process, in-memory figures on a loaded workstation; they are not a
  network benchmark, not a storage benchmark, and they feed a pre-verified
  `AuthReport` (no signatures are timed). The deterministic rows are the only
  machine-independent ones.
- **The formal models remain models.** `check-formal.mjs` proves TLC finds no
  error in two bounded abstractions, not that the Rust refines them
  (`formal/tla/README.md`).
