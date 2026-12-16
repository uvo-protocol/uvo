# Kani codec harnesses: what was attempted, and what the attempts measured

Status note for the 2026-12-15 audit's ranked item 5 (formal-verification
harnesses for the codec). Written the day the harnesses were authored and run;
every number below is from this machine's own transcripts.

## What exists

`crates/uvo-format/src/kani_proofs.rs` (committed, `#[cfg(kani)]` — the module
declaration in `lib.rs` is `#[cfg(kani)]`, so `cargo build`/`cargo test` never
compile it and the published crate carries no proof-only code) holds five
bounded harnesses:

| Harness | What it covers | Bound |
| --- | --- | --- |
| `codec_roundtrip_bounded` | the composite shape with every scalar unrestricted (both the plain and the tag-2 bignum `u128` path), strings ≤ 3 bytes, arrays ≤ 3, a two-key map | full shape |
| `codec_roundtrip_up_to_u64` | the same shape with scalars drawn from `u64` (every plain integer head; the bignum path is out of this one) | `u64::MAX` scalars |
| `codec_roundtrip_bignum_boundary` | the tag-2 bignum path on three concrete values (`u64::MAX + 1`, `2^127`, `u128::MAX`) | those three values |
| `decoder_never_panics_on_arbitrary_bytes` | every byte string of length ≤ 6 through every public decode entry point | length ≤ 6, unwind 12 |
| `decoder_rejects_non_canonical_constructed_cases` | one constructed witness per non-canonical rule the crate documents | the witness set |

The module's own header states each bound literally; the bounds are the honest
limit of what a green run would prove, and the file says which shapes are
outside them.

## How they were run

Kani 0.68.0 (cargo plugin) with CBMC 6.11.0, installed in the WSL2 Ubuntu
distribution on this machine (Rust stable toolchain, `RUSTUP_TOOLCHAIN=stable`
so `rust-toolchain.toml`'s extras are not required). The workspace sources were
copied into the WSL filesystem and the copied `kani_proofs.rs` was hash-checked
against the Windows tree before the run (both `45aef4b91646da312de7acad79d0ce2f`),
so the proofs ran on the committed module. Every harness ran under its own
wall-clock bound (`timeout N`), with `/usr/bin/time -v` writing its stats beside
the transcript.

## What the attempts measured

| Harness | Budget | Outcome |
| --- | --- | --- |
| `decoder_never_panics_on_arbitrary_bytes` | 1200 s | **No verdict; the budget was exhausted.** The transcript reached 1.84 MB of solver state; CBMC was exploring, not hung. |
| `decoder_rejects_non_canonical_constructed_cases` | 600 s | **No verdict; the budget was exhausted.** Transcript 577 KB. |
| `codec_roundtrip_bignum_boundary` | 1200 s | **No verdict; the budget was exhausted.** Transcript over 1.0 MB; the run was stopped in the same state at the end of the attempt. |
| `codec_roundtrip_up_to_u64` | 5400 s (declared) | Not executed in this attempt: after four consecutive budget exhaustions (including the 25-minute full-shape attempt recorded in the module header) the honest reading is that a longer extension of the same run, at night, was the wrong next spend rather than a missing fact. |
| `codec_roundtrip_bounded` | 7200 s (declared) | Not executed tonight; the module header already records a previous 25-minute attempt that reached no verdict. |

## What this does and does not establish

- The harnesses **execute**: they compile under `cargo kani`, start CBMC and
  fill solver transcripts (megabytes of output per run). A broken harness would
  fail to compile; an out-of-resources one would abort; neither happened.
- **No harness reached a verdict, so no new codec property is PROVEN by Kani.**
  What the runs establish is a measured intractability: the recursive decoder
  and the canonical encoder over these shapes exceed what CBMC discharges here
  within minutes, from the smallest bound (three concrete bignum values) to the
  largest. The proptest suite (`crates/uvo-format/tests/properties.rs`), the
  frozen conformance vectors and the mutation gate remain the codec's evidence;
  none of them is replaced by this note, and none of them is weakened by it.
- The item stays **open**. What would close it, stated as the two concrete
  routes: (1) run the same five harnesses with multi-hour budgets on a machine
  with more memory per core and take each verdict as it comes; or (2) shrink
  the bounds until one completes — a smaller verdict is still a proof OF THAT
  BOUND, and the harness header is where the bound is written, so the shrink is
  a visible edit and not a silent weakening.

## Where the transcripts live

`.copilot-tmp/kani/` (per-harness `.txt` transcripts and `.time.txt` stats,
`r3-` prefixed for the run this note records) — git-ignored scratch, not
committed; the committed artifact is the harness set and this note.
