# UVO fuzz targets

Coverage-guided fuzzing for the UVO protocol crates, driven by
[`cargo-fuzz`](https://github.com/rust-fuzz/cargo-fuzz) and libFuzzer. The
targets attack the two boundaries an untrusted peer actually reaches — the
canonical byte codec and the transaction decoder — plus the deterministic state
transition that consumes them.

This directory is its **own workspace** and is deliberately excluded from the
root manifest (`exclude = ["fuzz", ...]`): libFuzzer needs a nightly toolchain
and a sanitizer build, neither of which belongs in `cargo test --workspace`.

## Targets

| Target | What it drives | Invariant asserted |
| --- | --- | --- |
| `canonical_decode` | `uvo_format::decode_value` on arbitrary bytes | never panic; a decoded value re-encodes to **identical** bytes (canonical form, RFC 8949 §4.2.1) |
| `transaction_decode` | `uvo_format::from_canonical::<SignedTransaction>` on arbitrary bytes | never panic; an accepted value re-parses to the same value |
| `scenario_apply` | an `Issue` then a `Transfer` through `uvo_execution::apply` against a fresh `State`, with every signer marked verified in the `AuthReport` | never panic; when a transfer is accepted, conservation holds (INV-01) — the total supply is unchanged and the balances move by exactly the sent amount |

`scenario_apply` produces no signatures: signature validity is HIDE's job, and
the engine consumes only the `AuthReport`. The target marks each signer verified
directly, which is the interface an independent implementation uses to reproduce
acceptance without reimplementing post-quantum crypto.

## Setup

Nightly Rust and `cargo-fuzz` are required (libFuzzer is nightly-only):

    rustup install nightly
    cargo install cargo-fuzz

## Running

Run a target from the repository root:

    cargo +nightly fuzz run canonical_decode -- -runs=100000

The `-runs=100000` argument is a **bounded** run: it stops after the given
number of executions instead of fuzzing forever, which keeps a CI or a manual
pass short and reproducible. Swap the target name for `transaction_decode` or
`scenario_apply`. A bounded run is a smoke test, not a proof — raise the count
or let it run unbounded for a deeper campaign.

Seeds live in `fuzz/corpus/<target>/`. A crash is written to
`fuzz/artifacts/<target>/` as a `crash-*` file; reproduce it with:

    cargo +nightly fuzz run <target> fuzz/artifacts/<target>/crash-<hash>

## Scope and limits

Fuzzing **does not replace an audit**. It searches for inputs that make the
invariants above fail — a panic, a non-canonical decode, a broken round-trip, a
conservation break — within the inputs the mutator reaches. It says nothing
about the absence of such bugs, about the parts of the protocol these targets do
not touch (signature verification, storage, authority evaluation beyond the
transfer path), or about behaviour a coverage-guided search is unlikely to
stumble onto. Treat a clean run as one more signal, and a crash as a real,
reproducible defect.
