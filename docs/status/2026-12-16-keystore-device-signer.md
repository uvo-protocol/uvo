# A device-backed `DeviceSigner`: the OS-keystore plug behind the seam (2026-12-16)

**What this records.** Idea 6 of `docs/status/2026-12-15-protocol-audit-and-gaps.md`
§8 — "implement the trait over a platform keystore / HSM client and add a
compile-time and behavioural test that the key never crosses the seam" — the
codeable-now half only. What exists after this round: a `KeystoreSigner` behind
the existing seam whose key is sealed **at rest** by the operating system's own
store (DPAPI on Windows; an owner-only file elsewhere), with behavioural tests
that a key created in the store signs and verifies, that the on-disk bytes on
Windows do not contain the seed in any 32-byte window, and with `compile_fail`
pins that the export path does not compile. **No hardware is involved. GD-0017
and condition (2) of `docs/audit-scope.md` stay exactly as they were — not met.**
This is the plug; the element is still blocked on procurement.

## 1. The seam, named exactly

`pub trait DeviceSigner` in `crates/uvo-hide/src/lib.rs` (introduced 2026-12-13,
described in `docs/audit-scope.md` § Condition (2)). Its surface: `verifying()`,
`sign(context, message)`, a defaulted `id()`, and **no method returning key
material** — `Device::seed` is not part of it, which is what makes a
non-exportable implementor possible. The signature-producing entry points
(`sign_tx`, `sign_mandate` here; `Envelope::sign` in `uvo-net`) take
`&dyn DeviceSigner`, so a device-backed signer is a substitution. Before this
round the only implementation was the software `Device`.

## 2. What was built

`crates/uvo-hide/src/keystore.rs` — `pub struct KeystoreSigner`, with:

| Item | Behaviour |
|---|---|
| `KeystoreSigner::create(store_dir)` | generates a device, seals its 32-byte seed, writes `device-key.bin`; refuses to overwrite an existing key store; creates the directory if absent |
| `KeystoreSigner::open(store_dir)` | reads, permission-checks (Unix), header-checks, unseals **inside the constructor**, rebuilds the device; the seed is never returned |
| `impl DeviceSigner for KeystoreSigner` | `verifying()` / `sign()` delegate to the unsealed device; `id()` is the trait default |
| `KEY_FILE_NAME` | the one public constant (`"device-key.bin"`) |

The store file, uniformly: 8-byte magic `UVOKEYS1`, one protection-kind byte
(`1` = DPAPI blob, `2` = seed as-is, owner-only), then the sealed payload. A
store sealed on one platform is refused by the other (kind mismatch); a tampered
payload fails DPAPI's integrity check; a payload that unseals to anything but
exactly 32 bytes is refused. The format is internal to the crate — it is not a
wire format, and nothing plotted or economic touches it.

No public item returns the seed, the HIDE `SigningIdentity`, or any other form
of the private key: the public surface is the two constructors, the trait
methods and the file-name constant. That absence is pinned executably — a
`compile_fail` doctest on the module and a second one on `DeviceSigner` itself
both fail to compile by design, and a `no_run` doctest next to the first pins
that the intended shape (create/open → `verifying`/`id` → `sign_tx`) still
compiles.

## 3. What the store protects — and what it does not

| Platform | At rest | In this process | Honest label |
|---|---|---|---|
| Windows | The seed is sealed with **DPAPI** (`CryptProtectData`/`CryptUnprotectData`, `crypt32.dll`, `CRYPTPROTECT_UI_FORBIDDEN`), bound to the calling user's profile, integrity-protected, randomised per seal | Unsealed inside `open`/`create`; the derived HIDE signing identity lives in memory (HIDE zeroizes its secret on drop) | **OS at-rest protection.** Not a secure element |
| Unix | The seed is written as-is with `0600` creation permissions; opening a store whose mode grants group/other access is refused | Same | **Access control only — not encryption, not hardware.** Any process as the owner (and root) can read it |

* **No cryptography is invented here.** DPAPI is an operating-system facility
  called through audited `windows-sys` declarations; on Unix there is no
  cryptography at all. HIDE stays pinned at `=0.10.0` and remains the only
  source of primitives; the wire format, contexts and suite id are untouched.
* **This is not non-extractability.** The seed is unsealed into the signing
  process; a process running as the same user can ask DPAPI for the same blob
  (Windows) or read the file (Unix). In the taxonomy of
  `docs/status/2026-12-13-hybrid-split-designs.md` this is **Design 3**
  ("both halves non-exportable, enforced by the platform") with the platform
  guarantee reduced to *at-rest sealing* — the code half of Design 3 (no
  accessor, pinned by tests) is real; the platform half is not a hardware
  claim. **GD-0017 stays open; condition (2) stays not met.**
* **The oracle property is untouched**: a signer still signs any
  `(context, message)` it is handed; no policy was added here, and the split
  designs document why that is a separate question.
* **The CLI path is unchanged.** Genesis still builds software devices from
  seeds (`Device::seed` remains the backup path); wiring the production path to
  a store-backed signer is a separate decision with its own record.

One deliberate deviation, stated rather than implied: `crates/uvo-hide` moves
from `#![forbid(unsafe_code)]` to `#![deny(unsafe_code)]` plus **one**
`#[allow(unsafe_code)]` module (`keystore::dpapi`), because calling an OS C API
is FFI and Rust expresses FFI entry points as `unsafe`. The exception is named
in the crate root's comment, the manifest explains why the crate cannot use
`[lints] workspace = true`, and every call site carries a `SAFETY` comment. No
cryptographic primitive is implemented in this crate — that has not changed.

## 4. The tests, and what each one pins

All in this round's two new targets (unit tests live in `src/keystore.rs`'s
trailing `#[cfg(test)]`; the public-API tests in `tests/keystore_signer.rs`):

| Test | Pins |
|---|---|
| `sealing_round_trips_the_seed` | `seal`/`unseal` return the exact seed (both platforms) |
| `the_dpapi_blob_is_not_the_seed` (Windows) | with a **known** seed: no 32-byte window of the DPAPI blob equals it; two seals of one seed differ while both unseal to it |
| `an_empty_payload_is_refused` | empty payload never unseals |
| `an_unsealed_payload_of_the_wrong_length_is_refused` (Windows) / `a_payload_of_the_wrong_length_is_refused` (Unix) | a payload that is not exactly 32 bytes is refused |
| `the_store_header_is_checked` | bad magic, missing kind byte, and the other platform's kind each refused, with their own messages |
| `a_created_store_records_the_platform_kind` | the on-disk kind literals (1 = DPAPI, 2 = owner-only) |
| `a_world_readable_store_is_refused` (Unix) | a `0644` store is refused before its header is even read |
| `a_stored_key_signs_and_a_stranger_store_refuses_its_signatures` | create → `sign_tx`/`sign_mandate` through `&dyn DeviceSigner` → verifies through the normal `HybridVerifier` entry points under the store's own public half; a **different** store's verifier refuses both; two stores are two identities; `KeystoreSigner` is `Send + Sync + 'static` |
| `signing_is_deterministic_across_calls_and_across_reopens` | two signings are byte-identical; a reopened store is the same device producing the same bytes (HIDE 0.10.0's deterministic contract, pinned by `crates/uvo-crypto/tests/signature_kat.rs` and `crates/uvo-hide/tests/uvo_signature_vector.rs`) |
| `creating_over_an_existing_key_is_refused_and_changes_nothing` | the overwrite refusal, and that the refused call did not touch the file or the key |
| `an_absent_or_alien_store_is_refused` | no store opens from an empty directory or a non-store file |
| `the_sealed_store_on_disk_does_not_contain_the_key` (Windows) | the real store file: magic, kind 1, DPAPI provider GUID present, and **every** 32-byte window of the file fails to rebuild the signer's key |
| `create_makes_the_store_directory_and_lands_the_documented_file` | the directory/file contract |
| doctests `keystore (line 62)` and `DeviceSigner (line 129)` (`compile_fail`) | the export path does not compile (`signer.seed()` on the store signer, and on `&dyn DeviceSigner`) |
| doctest `keystore (line 77)` (`no_run`) | the intended API shape compiles |

## 5. Commands and observed results

Run 2026-12-16 on this machine (Windows 11, toolchain 1.99.0). `cargo mutants`
was deliberately **not** run (wave-B rule), and nothing was committed.

```text
cargo test -p uvo-hide                                    # job 20261216-161012-6a99, EXIT=0
  Running unittests src\lib.rs             15 passed; 0 failed   (6 new keystore unit tests)
  Running tests\keystore_signer.rs          6 passed; 0 failed   (all new)
  Running tests\signer_abstraction.rs       2 passed; 0 failed   (pre-existing, still green)
  Running tests\uvo_signature_vector.rs     1 passed; 0 failed   (pre-existing, still green)
  Doc-tests uvo_hide                        5 passed; 0 failed   (2 new compile_fail + 1 new compile)
  warning/error lines in the log: 0

cargo check -p uvo-hide --all-targets --target x86_64-unknown-linux-gnu
                                                          # job 20261216-160623-0e4f, EXIT=0
  Finished `dev` profile ... in 7.57s — 0 warning/error lines: the Unix half
  (0600 store, permission refusal, Unix tests) type-checks on Linux.

node scripts/check-key-material-sites.mjs                 # PASS
  check-key-material-sites: PASS - 11 marked key-materialising call(s) in
  34 production file(s), none unmarked      (the two new call sites carry markers)

cargo fmt -p uvo-hide -- --check                          # exit 1: 11 diff headers,
                                                          # 0 of them in the two new files
  the 11 are pre-existing formatting drift in `src/lib.rs`,
  `tests/signer_abstraction.rs` and `tests/uvo_signature_vector.rs` (untouched
  here; no fmt gate exists in `ci.yml`); both files this round adds are
  rustfmt-clean under the default settings.
```

**VERIFIED (ran, saw it):** every row above, on this Windows host — the DPAPI
round-trip, the on-disk window scan, the determinism-across-reopen, the
`compile_fail` pins, the `no_run` compile, the refusal paths. Plus: the Unix
half **compiles** (cross-checked with the installed
`x86_64-unknown-linux-gnu` target).
**EXPECTED (authored, not observed here):** the Unix tests **running** — this
host cannot execute Linux binaries, so the `0600` creation, the widened-store
refusal and the Unix payload-length refusal are compile-verified only, and the
first CI run on Linux is what will turn them green (or red).

## 6. Files changed or added

| Path | Change |
|---|---|
| `crates/uvo-hide/src/keystore.rs` | **NEW** — the signer and its unit tests. **Add this path to `.cargo/mutants.toml` `examine_globs`** (the lead's edit; the scope guard is crate-level, so nothing else is required mechanically) |
| `crates/uvo-hide/tests/keystore_signer.rs` | **NEW** — the public-API tests (never a mutation target: the oracle) |
| `crates/uvo-hide/src/lib.rs` | `forbid`→`deny` with the named exception; `pub mod keystore;`; the trait doc corrected (two implementations now) and the no-key-material `compile_fail` pin added. The trait's surface is unchanged |
| `crates/uvo-hide/Cargo.toml` | `windows-sys =0.61.2` (features `Win32_Foundation`, `Win32_Security_Cryptography`) **cfg(windows) only**; `tempfile` as a dev-dependency; explicit `[lints]` mirroring the workspace with `unsafe_code = "deny"` (Cargo forbids combining `workspace = true` with an override) |
| `Cargo.lock` | two dependency edges inside the existing `uvo-hide` entry (`windows-sys`, `tempfile`) — **no new package, no version change**. The lock also carries a sibling's unrelated `uvo-escrow` edge; that hunk is not from this round |
| `docs/status/2026-12-16-keystore-device-signer.md` | this file |

**Later the same day:** the path IS in `.cargo/mutants.toml`'s `examine_globs`
(the scope stands at 32 files) and the wave's one re-measurement ran over it.
It reported 15 survivors in this module, and every one of them is now either
killed by a test (`NotFound` on an absent store, the NUL terminator of the
DPAPI description) or excluded in the config with its stated reason — the
Unix-only halves of the platform split, which this gate's Windows build never
compiles (a coverage gap, named as one), plus one provably equivalent constant.
The recorded run is transcribed in `docs/mutation-testing.md`.

## 7. What this round does not claim

* It does not meet, or move, condition (2) of `docs/audit-scope.md`: no hardware
  element, no non-extractability, no platform attestation. `docs/limitations.md`
  ("No hardware key protection") remains true as written — nothing here was
  edited outside the file list above, deliberately.
* It does not change `Device::seed`'s exportability, the CLI, the wire format,
  the conformance corpus, or any context string.
* It does not pin behaviour that only a Linux run can show (see §5), and it
  does not claim DPAPI protects against a compromised user session — it is
  at-rest sealing, and §3 says so.
