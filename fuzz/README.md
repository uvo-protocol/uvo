# UVO fuzz targets

Coverage-guided fuzzing for the UVO protocol crates, driven by
[`cargo-fuzz`](https://github.com/rust-fuzz/cargo-fuzz) and libFuzzer. The
targets attack the two boundaries an untrusted peer actually reaches — the
canonical byte codec and the transaction decoder — plus the deterministic state
transition that consumes them, the state commitment, and the on-disk store.

This directory is its **own workspace** and is deliberately excluded from the
root manifest (`exclude = ["fuzz", ...]`): libFuzzer needs a nightly toolchain
and a sanitizer build, neither of which belongs in `cargo test --workspace`.

## Targets

| Target | What it drives | Invariant asserted |
| --- | --- | --- |
| `canonical_decode` | `uvo_format::decode_value` on arbitrary bytes | never panic; a decoded value re-encodes to **identical** bytes (canonical form, RFC 8949 §4.2.1) |
| `transaction_decode` | `uvo_format::from_canonical::<SignedTransaction>` on arbitrary bytes | never panic; an accepted value re-parses to the same value |
| `scenario_apply` | an `Issue` then a `Transfer` through `uvo_execution::apply` against a fresh `State`, with every signer marked verified in the `AuthReport` | never panic; when a transfer is accepted, conservation holds (INV-01) — the total supply is unchanged and the balances move by exactly the sent amount |
| `state_commitment` | `uvo_state::State::from_bytes` on arbitrary bytes | never panic; an accepted state survives decode → encode → decode (same value, second encode a fixed point) and its `commitment()` is deterministic and unchanged by the round trip; `balance_of`/`total_supply` never panic |
| `storage_roundtrip` | `uvo_storage::Store`: the raw fuzzer input dropped in as a pre-existing `state.cbor`, then a built state saved and reloaded | never panic; an accepted blob is value- and commitment-stable, and the saved state reloads **byte-identical** with the same `commitment()`, `balance_of` and `total_supply` |

`scenario_apply` produces no signatures: signature validity is HIDE's job, and
the engine consumes only the `AuthReport`. The target marks each signer verified
directly, which is the interface an independent implementation uses to reproduce
acceptance without reimplementing post-quantum crypto.

`storage_roundtrip` writes into a scratch directory under the system temp
directory, named deterministically from the input bytes (and the process id) so
concurrent workers never collide; it removes the directory when it finishes.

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
`scenario_apply`, `state_commitment` or `storage_roundtrip`. A bounded run is a
smoke test, not a proof — raise the count or let it run unbounded for a deeper
campaign.

### Windows: the ASan runtime must be on `PATH`

On the MSVC host the libFuzzer build links dynamically against the AddressSanitizer
runtime, `clang_rt.asan_dynamic-x86_64.dll`, which the Rust toolchain does **not**
ship: it comes from a clang/LLVM install and its ABI must match the LLVM version the
active `rustc` was built with (`rustc +nightly -vV` prints it). Put the directory
that holds the matching DLL on `PATH` before running the target, or the loader fails
with `STATUS_DLL_NOT_FOUND (0xc0000135)` (no DLL found) or
`STATUS_ENTRYPOINT_NOT_FOUND (0xc0000139)` (wrong LLVM version). For example:

    $env:PATH = "C:\Program Files\LLVM\lib\clang\<ver>\lib\windows;$env:PATH"

`-s none` is **not** a workaround on MSVC: disabling the sanitizer leaves the
coverage counters (`__start___sancov_cntrs`, …) unresolved and the link fails.

Seeds live in `fuzz/corpus/<target>/`. A crash is written to
`fuzz/artifacts/<target>/` as a `crash-*` file; reproduce it with:

    cargo +nightly fuzz run <target> fuzz/artifacts/<target>/crash-<hash>

### Seeds for the nine instructions added to UVO-0005

`fuzz/corpus/transaction_decode/` additionally holds nine seeds with
content-derived names (the SHA-1 of the file's bytes — the naming libFuzzer uses,
so re-generating them is a no-op). They were written by a small deterministic
Node script from the `canonical_hex` values in
`conformance/vectors/encoding-bodies.json`, one per instruction kind added to
UVO-0005: BURN (7), CONSUME (8), REDEEM (9), EXCHANGE (10), LEASE (11),
PLEDGE (12), LEND (13), ATTEST (14) and PROVE (15).

**What they are:** the canonical CBOR **TxBody** byte strings for those nine
instructions — the inner map (key 1 is the instruction kind; its remaining keys
are the kind-specific fields) whose canonical form is frozen so every
implementation derives the same transaction id.

**What they are NOT:** they are **not** complete `SignedTransaction` frames — they
omit the signature and the outer envelope the target actually decodes, so on
their own they are rejected by `from_canonical::<SignedTransaction>`. They exist
only so the coverage-guided mutator *starts* from the new map shapes (varied map
sizes 0xa2..0xa5, array-of-ObjectId values, nested leg maps) instead of
rediscovering them from a corpus that predates the nine instructions. They do
**not** add or change the target's property: `transaction_decode` still asserts
only "never panic" and "an accepted value re-parses to the same value". There is
no per-kind fuzz target, because the single decoder already reaches every kind.

**Run performed (bounded).** The toolchain is present — `cargo +nightly
--version` → `cargo 1.101.0-nightly (3d7cf6e93 2026-09-25)`, `cargo fuzz
--version` → `cargo-fuzz 0.13.2`. `cargo +nightly fuzz build transaction_decode`
succeeds, and the bounded run

    cargo +nightly fuzz run transaction_decode -- -runs=20000 -max_total_time=120

completed cleanly: **no crash**, `exit code 0`, ending in

    INFO:      106 files found in E:\gh\uvo\fuzz\corpus\transaction_decode
    INFO: seed corpus: files: 106 min: 1b max: 155b total: 1273b rss: 42Mb
    #20000  DONE   cov: 341 ft: 392 corp: 105/682b lim: 161 exec/s: 0 rss: 48Mb
    Done 20000 runs in 0 second(s)

The 106 files loaded are the 97 pre-existing seeds plus the nine added here; the
155-byte maximum is this set's largest (the EXCHANGE body). `cov: 341` and
`corp: 105` are the coverage / feature counters at the end. A clean bounded run
is a smoke pass, not a proof.

On Windows the sanitizer runtime must be on `PATH` (see the section above). On
the machine this was run on, the LLVM 20 DLL under `C:\Program Files\LLVM` did
**not** match the toolchain's LLVM 23 (`STATUS_ENTRYPOINT_NOT_FOUND`); the
runtime shipped with Visual Studio 2022 (MSVC) did:

    $env:PATH = "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Tools\MSVC\<ver>\bin\Hostx64\x64;$env:PATH"

## Scope and limits

Fuzzing **does not replace an audit**. It searches for inputs that make the
invariants above fail — a panic, a non-canonical decode, a broken round-trip, a
conservation break — within the inputs the mutator reaches. It says nothing
about the absence of such bugs, about the parts of the protocol these targets do
not touch (signature verification, storage, authority evaluation beyond the
transfer path), or about behaviour a coverage-guided search is unlikely to
stumble onto. Treat a clean run as one more signal, and a crash as a real,
reproducible defect.
