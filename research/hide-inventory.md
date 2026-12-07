# HIDE — implementation inventory for UVO integration

**Question this report answers.** What does `E:\gh\HIDE` actually implement today, so a new
economic protocol ("UVO") can REUSE it for identity/crypto instead of reinventing it.

**Method.** Read-only. `rg` / `read_file` over `E:\gh\HIDE` on 2026-12-07. No source file in
`E:\gh\HIDE` was modified; nothing was committed. Counts were obtained by counting the tree, not by
copying README numbers. Every claim is tagged **VERIFIED** (I read the file / counted the tree) or
**EXPECTED** (inferred).

**Revision read.** Working tree at version **0.10.0** (`Cargo.toml:10`). The repository was rated
against the same tree the README describes.

---

## 1. Project identity

| Field | Value | Evidence |
| --- | --- | --- |
| Name | **HIDE** | `README.md:1` |
| Long name | Human-friendly Identity & Data Encryption | `README.md:3` |
| Tagline | "encrypt to a person, not to a key" | `README.md:3` |
| Crate version | **0.10.0** | `Cargo.toml:10` (`[workspace.package] version = "0.10.0"`) |
| Node SDK version | 0.10.0 | `sdk/node/package.json:3` |
| License | **Apache-2.0** | `Cargo.toml:14`, `LICENSE:1` (Apache License), `README.md` License section |
| Repository | `https://github.com/hide-protocol/hide` | `Cargo.toml:15` |
| Edition / MSRV | edition 2024, `rust-version = "1.88"` | `Cargo.toml:11–12` |
| Toolchain | `stable` | `rust-toolchain.toml:2` |
| Maturity | experimental, unaudited, RC wire format | `README.md:14`, `SECURITY.md:6` |
| Security contact | `hide-security@codai.ro`, GitHub advisory form | `SECURITY.md` |

**Version inconsistency (VERIFIED).** The workspace version is **0.10.0**, but:
- `README.md:103` cites a release asset named **`hide-v0.9.1-x86_64-pc-windows-msvc.zip`** in the
  performance table (a stale asset name), and `README.md:59` says "Relying-party structures (0.9.1)".
- `spec/hide-1.md:1` titles itself "release candidate (**0.9.0**)"; §Change log line 1304 says
  "0.9.0 — format release candidate for 1.0".
- `SECURITY.md:6` and `docs/TRACKER.md` correctly say the current release line is **0.10.x**.

There is **no single top-of-README version declaration**; a new reader must reconcile three numbers.
Ship the UVO prompt pinning the workspace version `0.10.0`, not "0.9.x".

OS-repo name: the README `README.md:127`/`158` repeatedly says HIDE has **"no directory"** — there is
no key directory service; recipients are raw key files.

---

## 2. Identity model

**An identity is a hash-linked, append-only log of signed device events, not a key.**
Crate: **`hide-identity`** (`crates/hide-identity/src/lib.rs`). (VERIFIED)

Core types / IDs (all in `crates/hide-identity/src/lib.rs`):

| Item | Line | Meaning |
| --- | --- | --- |
| `type Sequence = u64` | :81 | position in the log; root = 0 |
| `type DeviceId = [u8; 32]` | :85 | SHA-256 of a device's verifying key |
| `fn device_id(&VerifyingIdentity) -> DeviceId` | :87 | stable, unchoosable device name |
| `enum Event { Create, Enrol, Revoke, Recover }` | :134 | the four event kinds |
| `struct Entry { sequence, event, signer, link, signature }` | :168 | one signed, linked record |
| `Entry::signed_bytes(previous)` | :182 | exact bytes the signature covers |
| `struct Device { id, key, label, enrolled_at }` | :229 | a trusted device |
| `struct Membership` | :238 | device set after replay; `contains/get/devices/revoked_at` |
| `struct IdentityLog { entries, recovery }` | :274 | the log + the offline recovery key |

Public API of `IdentityLog` (VERIFIED):
- `IdentityLog::create(founder, label, recovery)` — `lib.rs:283` (founder's self-signed Create is the one signature not checked against prior membership).
- `enrol(author, device, label)` — `lib.rs:346`
- `revoke(author, device_id)` — `lib.rs:363`
- `recover(recovery_key, device, label)` — `lib.rs:373`
- `from_entries(entries, recovery)` — `lib.rs:390` (verifies before accepting)
- `verify(entries, recovery) -> Membership` — `lib.rs:427` (the function a third-party verifier runs)
- `head() -> [u8;32]` — `lib.rs:403`; **`root() -> [u8;32]`** — `lib.rs:410` (the identity's stable
  32-byte name a relying party pins); `membership()` — `lib.rs:420`; `recovery_key()` — `lib.rs:415`
- Wire codec `encode(entries)` / `decode(bytes)` — `lib.rs:595` / `:638`

**Device history / signed log:** yes — every entry's `link` binds it to the whole prior history; the
signature covers `previous‖sequence‖tag‖signer‖len-prefixed fields` (`signed_bytes`, `lib.rs:~196`).
**Recovery key:** yes — the `IdentityLog.recovery` field is a `VerifyingIdentity` held offline;
only it may sign `Recover` (`lib.rs:373`). §16.1 recovery binding in
`crates/hide-identity/src/bindings.rs:29` (`RecoveryBinding`), with `verify_pinned` (`:115`) and
`verify_pinned_all` (`:133`, refuses conflicting bindings).

**Identity ID semantics.** `root()` (entry 0's link) is the stable 32-byte identity name
(`lib.rs:410`, spec §16.1). VERIFIED.

---

## 3. Cryptography actually implemented

**No primitive is implemented in HIDE; it composes pinned upstream crates** (`AGENTS.md` invariant
"No new cryptographic primitives, and no hand-rolled KEM combiner"). (VERIFIED)

| Function | Algorithm | Provider crate (pinned exact) | Where |
| --- | --- | --- | --- |
| Key encapsulation | **X-Wing** = X25519 + ML-KEM-768 (FIPS 203), HPKE base mode | `hpke = 0.15.1` (`Cargo.toml:26`), KEM id `0x647A` | `crates/hide-crypto/src/lib.rs` (`wrap_cek` :199, `unwrap_cek` :233) |
| AEAD (payload, metadata) | **ChaCha20-Poly1305** | `chacha20poly1305 = 0.11.0` (`Cargo.toml:27`) | `hide-crypto` `seal`/`open` :358/:374, `ChunkCipher` :298 |
| KDF | **HKDF-SHA256** | `hkdf = 0.13.0` (`Cargo.toml:28`) | `hide-crypto` `derive_key` :350 |
| MAC (header) | **HMAC-SHA256** | `hmac = 0.13.0` (`Cargo.toml:29`) | `hide-crypto` `mac` :398 |
| Hash | **SHA-256** | `sha2 = 0.11.1` (`Cargo.toml:30`) | throughout |
| Signatures | **Ed25519 + ML-DSA-65 hybrid, concatenated; both must verify** | `ed25519-dalek = 3.0.0` (:44), `ml-dsa = 0.1.2` (:46) | `crates/hide-sign/src/lib.rs` |
| Key-file KDF | **Argon2id** | `argon2 = 0.6.0` (:38) | `crates/hide-keyring/src/lib.rs` |
| Group messaging | MLS (RFC 9420), **classical X25519 suite only** | `mls-rs = 0.57.0` (:49) | `crates/hide-mls/src/lib.rs` (SUITE = `CURVE25519_AES128`, `lib.rs:59`) |

**Hybrid signature type (VERIFIED).** `hide-sign`:
- `SigningIdentity` (`lib.rs:119`), `VerifyingIdentity` (`lib.rs:202`).
- Sizes: `VERIFYING_KEY_LENGTH = 32 + 1952 = 1984`; `SIGNATURE_LENGTH = 64 + 3309 = 3373`
  (`lib.rs:38–43`). Both halves derive from one 32-byte seed via HKDF domain separation
  (`ED25519_INFO` / `ML_DSA_INFO`, `lib.rs:49–50`).
- `sign(context, message)` `:167`; `sign_application(...)` `:181` **refuses contexts starting
  `HIDE/`** (`RESERVED_CONTEXT_PREFIX`, `:54`) so app code cannot mint protocol signatures;
  `verify(context, message, sig)` `:273` evaluates both halves then requires both.

**Crypto-agility / algorithm identifiers (VERIFIED, minimal).**
- Suite id: `pub const SUITE: u16 = 1` in `crates/hide-format/src/lib.rs:13`; `const SUITE: [u8;2]`
  in `crates/hide-crypto/src/lib.rs`. There is exactly **one** suite; the design is to add a **new
  suite id** rather than mutate suite 1 (`README.md` Cryptography; `docs/stability.md`).
- Versioning identifiers: preamble **major** (must be 0) / **minor** (writer emits 1; 0 refused;
  legacy 2 read-only) / **critical flags** (`FLAG_SIGNED = 0x01`, every unknown flag refused) /
  **ignorable extension keys 64..=65535** (`hide-format/src/lib.rs:22–36`).
- Domain-separation labels are registries in spec Appendix A (`HIDE/0.6 identity entry`,
  `HIDE/1.0 recovery binding`, `HIDE/1.0 checkpoint`, etc.).
- **No negotiation surface**: `docs/comparison.md` states HIDE has "No algorithm negotiation or
  configuration surface."

---

## 4. Delegation / authorization / capabilities / spending limits

**NOT FOUND — it does not exist.** (VERIFIED)

Two whole-tree ripgrep sweeps returned **empty**:
- `capability|capabilities|permission|mandate|delegat|spending|budget|scoped authority|allowance|entitlement`
- `wallet|payment|transaction|balance|escrow|attestation|voucher|authoriz`

The only authority concept is **identity-log membership authority-at-position**: a device may act only
while trusted at that entry (`hide-identity` module doc, `lib.rs:8–17`). There is:
- no capability token, no permission bitmask, no role, no scope,
- no mandate / delegation of authority from one principal to another,
- no spending / rate / value limit of any kind,
- no notion of a resource, an action, or an authorisation grant.

Any capability/authorization layer UVO needs is **entirely new**; HIDE offers only "which device of
this identity is trusted right now".

---

## 5. Revocation & recovery

**Revocation (VERIFIED).** Append a `Revoke { device: DeviceId }` entry signed by a still-trusted
device — `IdentityLog::revoke` (`crates/hide-identity/src/lib.rs:363`). Authority is evaluated
**at the position** the entry appears (`apply`/`replay`, `lib.rs:~440`/`:427`), so:
- a revoked device cannot re-enrol itself or revoke another after its removal;
- entries it signed **before** revocation stay valid (revocation is **not retroactive**);
- `Event::Revoke` takes effect for every later entry.
Guard errors: `AlreadyEnrolled`, `NotEnrolled`, `WouldOrphan` (won't revoke the last device)
(`IdentityError`, `lib.rs:95`). `Membership::revoked_at` distinguishes "never existed" from "removed".

**Recovery (VERIFIED).** The offline **recovery key** (`IdentityLog.recovery`) signs
`Recover { device, label }` — `IdentityLog::recover` (`lib.rs:373`) — replacing the **whole** device
set. This is the only key that may sign `Recover`. Relying-party pinning: `RecoveryBinding`
(`bindings.rs:29`) ties `root ‖ recovery_key` to the **founder's** signature, so a verifier that
pins the 32-byte `root` learns the one genuine recovery key
(`RecoveryBinding::verify_pinned` `bindings.rs:115`; `verify_pinned_all` `:133` refuses two verified
bindings). CLI: `hide identity-recover` (from 0.10.0; `README.md:400`).

**Caveats stated by the project (VERIFIED, quoted):**
- "Revoking a device also does not evict it from MLS groups automatically; that is a separate,
  explicit call." (`README.md`, "What is NOT implemented")
- "Revocation is deliberately not retroactive." (`README.md`)

---

## 6. Transparency logs / witnesses

Crate: **`hide-transparency`** (`crates/hide-transparency/src/{lib,checkpoint,witness}.rs`). (VERIFIED)

**Implemented (code present, tests present):**
- **RFC 6962 Merkle tree** with `0x00` leaf / `0x01` node prefixes (`lib.rs:35–36`, `leaf_hash` :177,
  `node_hash`), `TransparencyLog` (`:234`) with `append/root/root_at/prove_inclusion/prove_consistency`;
  verifiers `verify_inclusion` `:353`, `verify_consistency` `:403`.
- **Signed checkpoints** in the C2SP `signed-note` text form — `crates/hide-transparency/src/checkpoint.rs`
  (`SignedNote`, `Checkpoint`, `key_id` :53, `sign` :210, `cosign` :223, `verify` :242,
  `verify_witnessed` :248). HIDE-Sign under the signed-note `0xff` escape (`SIGNATURE_TYPE`).
- **Witness cosignature verification (the relying-party half)** — `witness.rs`: C2SP Ed25519
  cosignature (`verify_ed25519_cosignature` :122, `cosignature_input` :74, `c2sp_key_id` :58),
  `add-checkpoint` request body (`add_checkpoint_body` :162) and response classification
  (`classify_add_checkpoint` :215). ML-DSA-44 cosignatures are **out of scope** (HIDE is ML-DSA-65).

**Implemented (identity-side leaves/bindings):**
- `identity_leaf` / `epoch_leaf` (`lib.rs:85`/`:96`), `EpochBinding` / `RecoveryBinding`
  (`hide-identity/src/bindings.rs`).

**NOT implemented (VERIFIED, the project says so explicitly):**
- No operated log, no running witness, no gossip, no network client. Quotes:
  - `lib.rs` module doc: *"Nothing here implements witnessing, and a log without it is a promise, not
    a proof."* and *"It cannot detect a split view on its own."*
  - `witness.rs` module doc: *"Nothing here talks to the network: the request and response are
    bytes, so the caller decides what performs the HTTP call."*
  - `README.md` "What is NOT implemented": *"No directory, and no key-transparency service. The
    RFC 6962 log primitive exists, but no one operates a log…"*
  - `docs/TRACKER.md` "What does not exist": *"No directory or operated transparency log."*

So: the **cryptographic primitives and verifiers exist**; the **service, the operator and the
witness network do not**. A UVO that wants a transparency *service* builds it; a UVO that wants to
*verify* HIDE proofs/checkpoints/cosignatures reuses this crate verbatim.

---

## 7. Serialization / wire format

**Canonical encoding = deterministic, bounded CBOR (RFC 8949 §4.2)** via `minicbor = 2.3.1`
(`Cargo.toml:25`). Crate **`hide-format`** (`crates/hide-format/src/{lib,codec}.rs`). (VERIFIED)
- The decoder **re-encodes and compares bytes**, refusing non-canonical input rather than normalising
  it (`docs/architecture.md`, "hide-format"; error `FormatError::NonCanonical`, `lib.rs:42`).
- Container preamble: 16 bytes — magic `HIDE\r\n\x1a\n`, major (0), minor, kind, flags, `header_len`
  (`hide-format/src/lib.rs:9–13`, `Preamble` :71).
- Protected header CBOR map with **extension ranges**: keys 6–63 critical (refused if unknown),
  64–65535 ignorable byte strings; unknown recipient stanzas skipped; exactly one signature stanza
  (`MAX_SIGNATURES = 1`). (`hide-format/src/lib.rs:17–36`, `codec.rs`.)
- **Versioning / algorithm-id negotiation**: preamble **major** (must be 0) + **minor** (non-breaking
  revision; 0 refused, legacy 2 read-only) + **critical flags** + **ignorable extensions** +
  **suite id** (`SUITE = 1`). Rules in `docs/stability.md` "Frozen from 0.9.0" / "How the format
  evolves without breaking". There is **no runtime algorithm negotiation**.
- Identity log and epoch chain have their own frozen CBOR encodings (`hide-identity/src/lib.rs:595`
  encode / `:638` decode; `hide-epoch/src/lib.rs:331` encode_records / `:348` decode_records).
- **Conformance vectors dir: yes** — `conformance/vectors/` (86 frozen vectors, `manifest.json` with
  expected outcome + SHA-256) and `conformance/vectors/rejections/` (33 rejection vectors +
  `rejections.txt`). A generic CBOR decoder is *not* used for the security-critical maps — the codec
  is hand-written and canonicality-checked.

---

## 8. SDKs

**All nine surfaces call one C ABI** — `crates/hide-ffi` (the only crate with `unsafe`) — header
`crates/hide-ffi/include/hide.h`. No language reimplements cryptography; secrets stay in Rust as
opaque handles. (VERIFIED)

| Language | Dir | Binding mechanism | Evidence |
| --- | --- | --- | --- |
| C / C++ | `crates/hide-ffi/include/hide.h` | the ABI itself | `docs/architecture.md` |
| Python | `sdk/python` | **`ctypes`** (no compiler in wheel) | `docs/architecture.md` |
| TypeScript / Node | `sdk/node` | **`koffi` over the shared lib** | `sdk/node/package.json:35` (`"koffi": "3.3.1"`) |
| Browser | `sdk/wasm` | **WebAssembly via `wasm-bindgen`** | `docs/architecture.md` |
| Go | `sdk/go` | **`cgo`**, static lib | `docs/architecture.md` |
| Java / Kotlin | `sdk/java` | **Foreign Function & Memory API, no JNI** | `docs/architecture.md` |
| Ruby | `sdk/ruby` | stdlib **`fiddle`** | `docs/architecture.md` |
| PHP | `sdk/php` | **`ext-ffi`** | `docs/architecture.md` |
| .NET / C# | `sdk/dotnet` | source-generated **`LibraryImport`** | `docs/architecture.md` |

Confirmed SDK dirs present: `dotnet, go, java, node, php, python, ruby, wasm` (`sdk/`).
The C ABI exports **36 functions** (VERIFIED by count), including: `hide_keypair_generate`,
`hide_secret_key_open/protect/public`, `hide_encrypt`, `hide_decrypt`, `hide_public_key_armor/dearmor`,
`hide_identity_generate`, `hide_signing_identity_open/public`, `hide_sign_message`, `hide_verify_message`,
`hide_challenge_new/answer/accept`, `hide_spent_nonces_new`, `hide_identity_verify`,
`hide_identity_trusts_device`, `hide_identity_head`, `hide_epoch_verify`, `hide_epoch_public_key`,
`hide_transparency_verify_inclusion/consistency`, `hide_identity_verify_pinned`, `hide_epoch_verify_bound`,
`hide_checkpoint_verify`. Error codes incl. `HIDE_ERR_*`, `HIDE_ERR_PANIC` (`hide.h`).

**Note (VERIFIED, matters for UVO):** `hide-mls` is **Rust-only** — "not reached by the CLI, the FFI
or WASM yet; it is a Rust-only surface" (`docs/architecture.md`). Group messaging is **not** available
to any non-Rust SDK.

---

## 9. Test & conformance posture

| Claim (source) | Tree (VERIFIED count) | Verdict |
| --- | --- | --- |
| "473 tests" (`README.md:50`, `docs/architecture.md:99`) | 487 `#[test]` attribute occurrences across `crates/`+`apps/` (excl. `target/`) | **Not reproduced** — I did not run `cargo test` (time-boxed, and it would build). The attribute count is 487, so 473 *executed* tests is plausible but unverified here. |
| "eleven libFuzzer targets" (`README.md:43`, `docs/architecture.md:101`) | **16** files in `fuzz/fuzz_targets/` | **FALSIFIED** — see below. |
| "Sixteen fuzz targets" (`SECURITY.md`, `docs/audit-status.md`, `docs/TRACKER.md`) | 16 | matches. |
| "86 vectors" (`README.md`, `docs/TRACKER.md`) | 86 entries in `manifest.json` (86 `sha256` entries; `compliance.json` `total: 86`) | matches. |
| "Thirty-three frozen rejection vectors" (`README.md`) | **33** files + `rejections.txt` in `conformance/vectors/rejections/` | matches. |

**FALSIFIED README CLAIM.** `README.md:43` says *"eleven libFuzzer targets under `fuzz/`
(`format_header`, `object_open`, `keyring_open`, `identity_log`, `epoch_chain`,
`transparency_proofs`, `challenge_decode`, `mls_message`, `epoch_store`, `checkpoint_note`,
`identity_bindings`) run 45 seconds each…"*. The tree actually contains **16** targets:
the 11 listed **plus** `agent_request.rs`, `device_credential.rs`, `public_key_armor.rs`,
`relying_party.rs`, `ffi_bytes.rs`. `docs/architecture.md:101` repeats the stale "eleven" in its CI
paragraph while the same file and `SECURITY.md`/`audit-status.md` correctly say sixteen — an internal
inconsistency, not a security issue, but the README number is wrong.

Test modules present (VERIFIED): `hide-epoch/tests/{erasure,properties,restore,spec}.rs`,
`hide-ffi/tests/{c_abi,subsystems}.rs`, `hide-format/tests/properties.rs`,
`hide-identity/tests/{authority,bindings,properties,spec,vectors}.rs`, `hide-mls/tests/groups.rs`,
`hide-object/tests/{properties,signing,vectors}.rs`, `hide-sign/tests/vectors.rs`,
`hide-transparency/tests/{checkpoint,proofs,properties,spec}.rs`. Property tests via `proptest = 1.11.0`
(`Cargo.toml:34`).

**Independent implementations / conformance harness present (VERIFIED):**
- `conformance/node/verify.mjs` + `conformance/node/subsystems.mjs` — independent Node verifier.
- `conformance/differential/run.mjs` — Rust↔Node differential.
- `conformance/harness/run.mjs` + `conformance/harness/adapters/` — the conformance harness "runs any
  implementation against every frozen vector … through exit statuses", with machine-readable
  `conformance/compliance.json`. But `docs/TRACKER.md` / `docs/stability.md` state **no implementation
  maintained outside this repository has run it**.
- `conformance/cross-surface/verify.mjs` + adapters (`dotnet, go, java, php_adapter.php,
  python_adapter.py, ruby_adapter.rb`).

**CI workflows** in `.github/workflows/` (8 files, VERIFIED): `ci.yml`, `fuzz-nightly.yml`,
`pages.yml`, `publish-packages.yml`, `publish-sdks.yml`, `release.yml`, `sbom.yml`, `supply-chain.yml`.

---

## 10. Known gaps / TODOs the project itself documents  ← most important

The project documents gaps unusually well. Exact quotes and locations:

### (a) README.md:154 — "What is NOT implemented or guaranteed"
> - **No directory, and no key-transparency *service*.** The RFC 6962 log primitive exists, but no one
>   operates a log, so recipients are still raw key files…
> - **Sender authentication only when the container is signed.** …it attests to a *key*, and nothing
>   yet proves that key belongs to a particular person.
> - **Forward secrecy is by erasure, not by ratchet.** …anyone who later obtains a secret that was
>   *not* erased can decrypt every container captured under it.
> - **No hardware protection.** …no Keychain, TPM, Secure Enclave or Keystore integration…
> - **Recipient privacy is limited.** …the recipient *count* and the ciphertext size are visible…
> - **Signing is not streaming.** …
> - **SSH authentication is not post-quantum.** …
> - **An agent is a signing oracle.** …
> - **Group messaging is not post-quantum.** `hide-mls` uses X25519…
> - **A transparency log cannot detect a split view by itself.** …no one operates a log or a witness…
> - **Epoch erasure is only as strong as the storage underneath.** …
> - **Revocation is deliberately not retroactive.** …
> - **An identity still is not a person.** …
> - **The MLS credential binding was introduced in 0.7.0** and has been exercised only by this
>   repository's own tests…
> - **The installers are not code-signed.** …

### (b) SECURITY.md — "What this version does not protect against"
Summarises the same list: identity≠person, sender auth only when signed, forward secrecy by erasure,
no recipient anonymity, no hardware protection, forgotten passphrase unrecoverable, **group messaging
not post-quantum**, SSH not post-quantum, agent is a signing oracle, replay detectable only by the
verifier.

### (c) docs/TRACKER.md — "What does not exist"
> No third-party audit. No directory or operated transparency log. No PQ group messaging. No hardware
> key protection. No recipient anonymity. See `SECURITY.md` and `docs/threat-model.md`.

### (d) docs/stability.md — "What 1.0 requires" (open criteria)
> 1. **A third-party audit** … (none)
> 2. **One year of frozen container format** … (started 0.9.0)
> 3. **Two independent implementations** … **No implementation maintained outside this repository has
>    run the harness yet**, so this criterion is still open.
> 4. The HPKE-PQ specification carrying X-Wing published as an RFC … (blocked, external)
> 5. Epoch secrets persisted … (done in 0.9.0)
> 6. The stability table above with no "evolving" row among the crates a container depends on.

### (e) docs/audit-status.md — "Road to 1.0"
Criterion 1 open (no sponsor), criterion 3 "still one author", criterion 4 blocked. Also: **no formal
verification** ("No component has a machine-checked proof…").

### (f) docs/next-round-ideas.md (Romanian; the maintainer's own "not done" list)
Ranked undone work, with the decision recorded:
1. **A second, independent container reader** (the big item) — a reader that imports no `hide-*`, proven
   with `node conformance/harness/run.mjs --command '<path>' --require-complete`.
2. **Hardware key protection** — `KeyPurpose::Hardware`, FIDO2 `hmac-secret` recommended; *"after the
   freeze it becomes a key-file format change"*.
3. Cheap gate hardening — `cargo-semver-checks` in CI, F-15 WASM `verifyCheckpoint` inconsistency,
   a writer-path fuzz target, a performance gate.
4. **Sigstore witness keys** (consume C2SP/TUF witness policy).
5. Identity log as a KT directory (`directory.json`).
6. Third-party audit (external; only the audit *package* is deliverable).
7. PQ group messaging (**blocked** on `draft-ietf-mls-pq-ciphersuites`).
8. Remaining P2 groups `S-08…S-23, B-08…B-27, CLI-06…CLI-19, F-17…F-26, SRE-F-14…SRE-F-22,
   FE-01…FE-07, A11Y-01…A11Y-06`.
9. 15 Dependabot alerts seen on push `46ed2d6` — measured down to 1 open (`glib GHSA-wrw7-89jp-8q8g`,
   already accepted in `apps/hide-desktop/src-tauri/.cargo/audit.toml`).

**Read these for the authoritative gap list** — do not trust a fresh reader's "looks complete"; the
P0/P1 items are exactly (f) items 1–2 plus the 1.0 criteria in (d).

---

## 11. Build & tooling

- **Build / test**: `cargo test --workspace --all-features` (`AGENTS.md` "Commands";
  `docs/architecture.md:99`). **There is no `justfile` and no `cargo xtask`** (VERIFIED: neither path
  exists). Regenerate vectors only via
  `cargo run -p hide-object --features test-vectors --example generate_vectors` (`AGENTS.md`).
- **Workspace layout** (`Cargo.toml:2,6`): members = `crates/*` + `apps/hide-cli`; **excludes**
  `apps/hide-desktop/src-tauri` and `fuzz`.
  - *Why the desktop app is separate* (`Cargo.toml` comment, `AGENTS.md`): it needs a built frontend
    (Node/Tauri) before it compiles, which would make `cargo test --workspace` depend on Node. Build it
    with `cd apps/hide-desktop; pnpm install --ignore-workspace; pnpm tauri build`; test it with
    `cargo test --manifest-path apps/hide-desktop/src-tauri/Cargo.toml`.
  - *Why `fuzz` is separate*: it needs **nightly + libFuzzer** (`Cargo.toml` comment; `CONTRIBUTING.md`
    fuzzing section, `cargo +nightly fuzz run …`). Corpus carried forward (`fuzz/corpus/`).
- **MSRV**: **1.88** (`Cargo.toml:12`), verified by the `minimum-supported-rust` CI job; toolchain
  `stable` (`rust-toolchain.toml`).
- **Hooks**: `npm install` at root installs husky pre-commit (fmt + clippy) and pre-push (full suite +
  release build + refuses a dirty `conformance/vectors`) (`CONTRIBUTING.md`, `docs/architecture.md:99`).
- **`codwen.standard.json`** (VERIFIED): `"standard": "^1.2.0"`, `profiles: ["core"]`, `surfaces: ["*"]`,
  **`facets: {}` (empty)**, `off: []`, and **7 attestations** (`config.env-docs`,
  `product.model-reviewed`, `test.coverage`, `legal.cookie-consent`, `legal.open-source-posture`,
  `release.surfaces`, `ci.slowest-gate-budget`), each `by: "Dragos Catalin Vladulescu"`, dated
  2026-11-29/30. Notably `release.surfaces` records **the version lives in 23 places across 7
  ecosystems, moved together by `scripts/set-version.ps1 -Check`** (asserted in CI).
- **`codwen.platform.json`** (VERIFIED): only a `surface` section (public/private/individual/shared/
  classification); the `$comment` states HIDE is a local tool with no hosted service, account or tenancy.
- **Scripts**: `scripts/{build-llms-full.mjs, check-ledger.mjs, check-lock-drift.mjs, codwen.mjs,
  pack-native.mjs, set-version.ps1, track.mjs}`.

---

## 12. What a new "UVO" project can import verbatim vs must build

### (a) HIDE primitives directly reusable (VERIFIED public API)

**Identity — `hide-identity` (Rust crate).**
`IdentityLog::{create, enrol, revoke, recover, from_entries, verify, head, root, membership,
recovery_key, entries}`; types `Event, Entry, Device, DeviceId, Membership, Sequence`; wire codec
`encode/decode`; relying-party bindings `RecoveryBinding`, `EpochBinding` (with `verify_pinned` /
`verify_pinned_all`). This is a complete multi-device identity-with-revocation-and-recovery primitive.

**Signatures — `hide-sign`.** `SigningIdentity`, `VerifyingIdentity`, `sign`, `sign_application`,
`verify`, challenge–response (`Challenge`, `SpentNonces`), detached signatures. Hybrid
Ed25519+ML-DSA-65, both halves required.

**Encryption — `hide-crypto` + `hide-object`.** `RecipientPublic/Secret`, `ContentKey`,
`wrap_cek`/`unwrap_cek`, `derive_key`, `mac`/`verify_mac`, `ChunkCipher`, `hash`; container
`encrypt` / `encrypt_signed` / `decrypt` (`hide-object`), 64 KiB authenticated streaming.

**Key files — `hide-keyring`.** `protect`/`open`/`protect_identity`/`unprotect_seed`, `KeyPurpose`,
`Identity`, `EpochStore`, public-key armor (`encode_public`/`decode_public`).

**Forward security — `hide-epoch`.** `EpochChain` (`new/advance/erase/erase_before/is_readable/
records/head/restore/verify`), `recipient_for`, wire codec.

**Transparency — `hide-transparency`.** `TransparencyLog`, inclusion/consistency proofs and verifiers,
`SignedNote`/`Checkpoint`/`cosign`/`verify_witnessed`, C2SP `verify_ed25519_cosignature`,
`add_checkpoint_body`, `classify_add_checkpoint`.

**FFI/SDKs — `hide-ffi` + `sdk/*`.** If UVO is not Rust, use the C ABI (`hide.h`, 36 functions) or an
SDK; the identity + signature + transparency subsets are already exported
(`hide_identity_verify`, `hide_identity_trusts_device`, `hide_identity_verify_pinned`,
`hide_epoch_verify`, `hide_epoch_verify_bound`, `hide_checkpoint_verify`, etc.).

### (b) HIDE gaps UVO MUST NOT assume are solved

1. **No authorization / capability / permission / spending model at all** (§4). UVO must build every
   grant, scope, mandate and limit itself on top of "which device is trusted".
2. **No directory, no key-transparency *service*, no operated log, no witness, no gossip** (§6, §10a/c).
   The Merkle/proof code exists; the service and the split-view defence do not. UVO that wants a
   transparency service or "key belongs to person" builds it.
3. **No key↔person binding.** A valid signature proves a *key* signed; nothing ties it to a human (§10a).
4. **Group messaging is not post-quantum and is Rust-only** (no FFI/WASM): classical X25519, and not
   exposed outside Rust (§8, §10a).
5. **No hardware key protection, no ratchet/post-compromise security, no freshness/anti-rollback**;
   epoch "forward secrecy" is **by erasure only** and is unprovable to a third party (§5 caveat, §10).
6. **Unaudited, pre-1.0, RC wire format.** No third-party audit; the format "changes before 1.0 only to
   fix a security flaw"; APIs marked "evolving" (`hide-identity`, `hide-epoch`, `hide-transparency`,
   `hide-mls`, `hide-format`) may change in a 0.x minor (§10d). Pin the exact version.
7. **`hide-mls` and all HIDE deps are unaudited** (mls-rs, ml-kem, ml-dsa, x-wing, hpke per their READMEs).
8. **Version bookkeeping is spread over 23 files / 7 ecosystems** — if UVO vendors or forks HIDE, budget
   for that (`codwen.standard.json` `release.surfaces`).

### (c) Exact file paths a UVO implementer must read first

1. `E:\gh\HIDE\README.md` — esp. "What is verified today" and **"What is NOT implemented"** (line 154).
2. `E:\gh\HIDE\SECURITY.md` — "What this version does not protect against".
3. `E:\gh\HIDE\docs\threat-model.md` — assets, adversaries, prop × adversary matrix, out-of-scope.
4. `E:\gh\HIDE\docs\stability.md` — frozen vs evolving, per-crate API status, "What 1.0 requires".
5. `E:\gh\HIDE\docs\audit-status.md` and `E:\gh\HIDE\docs\TRACKER.md` — the honest status and gaps.
6. `E:\gh\HIDE\docs\next-round-ideas.md` — the maintainer's own ranked TODO (Romanian).
7. `E:\gh\HIDE\docs\architecture.md` — crate graph, the C ABI seam, how SDKs load the core.
8. `E:\gh\HIDE\spec\hide-1.md` — the normative wire format (RC, labeled 0.9.0).
9. `E:\gh\HIDE\crates\hide-identity\src\lib.rs` and `...\bindings.rs` — the identity API UVO reuses.
10. `E:\gh\HIDE\crates\hide-sign\src\lib.rs`, `crates\hide-crypto\src\lib.rs`, `crates\hide-object\src\lib.rs`
    — signatures and encryption UVO reuses.
11. `E:\gh\HIDE\crates\hide-transparency\src\{lib,checkpoint,witness}.rs` — what exists vs what a service must add.
12. `E:\gh\HIDE\crates\hide-ffi\include\hide.h` — the exact non-Rust surface.

---

## Verdict for UVO integration

**(a) HIDE primitives directly reusable.**
- **Identity with multi-device revocation and offline recovery** — `hide-identity` (`IdentityLog`,
  `Entry/Event/Device/Membership`, `RecoveryBinding`), including the 32-byte pinning `root()`.
- **Hybrid signatures (Ed25519 + ML-DSA-65, both required)** with challenge–response replay refusal —
  `hide-sign`.
- **Hybrid PQ envelope encryption and 64 KiB authenticated streaming** — `hide-crypto` + `hide-object`.
- **Passphrase-sealed key files + public-key armor + epoch keystore** — `hide-keyring`.
- **Forward security by epoch erasure** — `hide-epoch`.
- **RFC 6962 proofs, signed checkpoints, and C2SP witness-cosignature *verification*** —
  `hide-transparency`.
- **One C ABI + nine SDK surfaces** if UVO is not Rust — `hide-ffi` / `sdk/*` (identity, signature,
  transparency subsets already exported).

**(b) HIDE gaps UVO must NOT assume are solved.**
No capability/permission/mandate/spending/authorization model (build it); no directory or operated
log/witness (build the service); no key↔person binding; group messaging is non-PQ and Rust-only; no
hardware keys, no ratchet, no anti-rollback; **unaudited and pre-1.0 with an RC wire format and
"evolving" crate APIs** — pin 0.10.0 exactly.

**(c) Read-first files:** the 12 paths in §12(c), starting with `README.md` (§"What is NOT
implemented"), `SECURITY.md`, `docs/threat-model.md`, `docs/stability.md`, and
`crates/hide-identity/src/lib.rs`.

---

*Report generated read-only; no file under `E:\gh\HIDE` was modified and nothing was committed.*
