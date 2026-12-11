# UVO-0004 — The HIDE integration profile

**Status:** implemented. **Normative.** Consumed through the `uvo-hide` adapter;
the signature suite is registered in `uvo-crypto`.

This document fixes **exactly which HIDE surface UVO consumes**, the version it is
pinned to, the signature it produces, the domain-separation contexts that keep
UVO signatures apart from every other use of the same keys, and — just as
importantly — **the boundary**: what HIDE does **not** provide and which UVO
therefore builds, or leaves absent.

UVO implements no cryptographic primitive of its own.

---

## 1. Version pin

| Field | Value |
|---|---|
| HIDE version consumed | **`0.10.0`** |
| Where pinned | the workspace `Cargo.toml` declares `hide-identity`, `hide-sign` and `hide-format` as **`=0.10.0`** (exact, `=`); `uvo_hide::HIDE_VERSION == "0.10.0"` records it; `uvo-crypto` pins the **suite id** (`SUITE_HYBRID_ED25519_ML_DSA_65 = 1`) |
| Upstream repository | `github.com/hide-protocol/hide` |
| HIDE licence | Apache-2.0 |
| HIDE maturity | pre-1.0; the container wire format is a **release candidate** and only changes before 1.0 to fix a security flaw |

The pin is exact, not a range. A HIDE minor-version change is a **change UVO must
follow**: the identity and signature APIs UVO consumes are upstream-rated
*evolving*, and the wire format is an RC. Any bump MUST be a deliberate,
reviewed change with its own vectors, never a caret. See `docs/limitations.md`.

---

## 2. The consumed surface

UVO reaches HIDE through one adapter crate, `uvo-hide`, which re-exports and
wraps a deliberately small set of HIDE items.

### 2.1 Rust crates and symbols

| HIDE item | Purpose in UVO |
|---|---|
| `hide_identity` (crate) | the identity log and its device membership |
| `hide_identity::IdentityLog` | the hash-linked device log: `create`, `enrol`, `revoke`, `recover`, `membership`, `root`, `recovery_key`, wire `encode`/`decode` |
| `hide_identity::identity::device_id(&VerifyingIdentity) -> [u8;32]` | the stable, unchoosable `DeviceId` |
| `hide_identity::Membership` | the trusted device set after replay (`contains`, `devices`) |
| `hide_sign::SigningIdentity` | the secret half; signs and holds the seed |
| `hide_sign::VerifyingIdentity` | the public half; verifies |
| `hide_sign::SigningIdentity::sign(context, message)` | hybrid sign under a context |
| `hide_sign::VerifyingIdentity::verify(context, message, signature)` | hybrid verify; **both halves must pass** |

The adapter types are `uvo_hide::Identity` (a log + the founder device + the
offline recovery device), `uvo_hide::Device` (a secret that is never printed or
cloned into an economic structure), and `uvo_hide::HybridVerifier` (the
`uvo_crypto::SignatureVerifier` registered under suite 1).

### 2.2 Non-Rust surfaces (available, not used in Genesis)

If a UVO surface is not written in Rust, HIDE exposes the same identity/signature
subset over one C ABI (`hide-ffi`, header `hide.h`; 36 functions) and nine SDK
surfaces (`sdk/{node,python,wasm,go,java,ruby,php,dotnet}`). The identity,
signature and transparency-*verification* subsets are exported
(`hide_identity_verify`, `hide_identity_trusts_device`,
`hide_identity_verify_pinned`, `hide_checkpoint_verify`, …). The Genesis phase is
Rust and uses the crates directly; no SDK is required.

### 2.3 HIDE crates UVO does **not** use in the Genesis phase

`hide-crypto` and `hide-object` (envelope encryption and streaming),
`hide-keyring` (passphrase-sealed key files, public-key armour, epoch keystore),
`hide-epoch` (forward security by erasure), `hide-transparency` (RFC 6962 proofs,
signed checkpoints, C2SP witness-cosignature *verification*) and `hide-mls`
(group messaging). They are named here so no reader assumes UVO's identity layer
carries them. A future UVO profile MAY consume the `hide-transparency`
**verifiers**; it does not operate the service (§5).

---

## 3. The hybrid signature

UVO uses **one** signature suite, HIDE's hybrid scheme, and adds nothing to it.

| Property | Value |
|---|---|
| Suite id | `SUITE_HYBRID_ED25519_ML_DSA_65 = 1` (`uvo_crypto`) |
| Algorithm | **Ed25519 AND ML-DSA-65**, concatenated; **both halves MUST verify** |
| Verifying-key length | `32 + 1952 = 1984` bytes |
| Signature length | `64 + 3309 = 3373` bytes |
| Classical half | Ed25519 — 32-byte public key, 64-byte signature |
| Post-quantum half | ML-DSA-65 (FIPS 204) — 1952-byte public key, 3309-byte signature |
| Seed | one **32-byte** seed; both halves derive from it by HKDF domain separation (`ED25519_INFO` / `ML_DSA_INFO`) |
| Verification rule | evaluate **both** halves; accept only when **both** accept |

### 3.1 Signature validity is HIDE's job

The economic engine never verifies a signature. The caller verifies each declared
signer's hybrid signature and records the result in
`uvo_execution::AuthReport::mark_verified(identity, device)`. The engine then
decides only the **economic** question — *is this signer allowed to do this, here,
now, for this amount* — which is deterministic and needs no cryptography. This
split is what lets an independent implementation reproduce every acceptance and
rejection vector without re-implementing ML-DSA-65.

### 3.2 Reserved contexts

HIDE reserves any context beginning with the bytes `HIDE/`
(`RESERVED_CONTEXT_PREFIX`); application code cannot mint protocol signatures.
UVO's contexts (§4) therefore begin `UVO/`, and callers SHOULD sign through the
`uvo-hide` helpers rather than calling HIDE directly, so the context is not
mistaken.

### 3.3 What is standardised, and what is not

Suite 1 composes two standardised primitives with a combiner that is **not** a
standardised scheme. Stated precisely:

| Component | Source | Standardised? |
|---|---|---|
| Ed25519 | RFC 8032 | yes (signature scheme) |
| ML-DSA-65 | **NIST FIPS 204**, *Module-Lattice-Based Digital Signature Standard*, published **13 August 2024** | yes (signature scheme) |
| The Ed25519 **AND** ML-DSA-65 **signature combiner** (concatenate the two signatures, derive both halves from one seed, require both to verify) | **HIDE / UVO's own construction** | **NO — not standardised** |

There is **no IETF RFC, NIST publication or other standard that defines an
Ed25519 + ML-DSA *signature* combiner.** The standardised hybrids known today
cover **key agreement and KEM**, not signatures:

- **RFC 10024** — *Post-Quantum Traditional (PQ/T) Hybrid Key Agreement Mechanisms
  for TLS 1.3* (Proposed Standard) — defines `X25519MLKEM768`,
  `SecP256r1MLKEM768` and `SecP384r1MLKEM1024` (TLS group `X25519MLKEM768` = 4588,
  Recommended). This is a **key-agreement** hybrid. It builds on the generic
  hybrid framework of **RFC 9954**, which also defines the naming convention the
  `X25519MLKEM768` name deliberately breaks.
- **NIST SP 800-227** — *Recommendations for Key-Encapsulation Mechanisms*,
  published **18 September 2025** — gives guidance on **KEM** design and hybrid
  combiners. It is about KEMs, **not** about a signature combiner.

Consequences UVO MUST NOT overstate:

1. Suite 1's hybrid **signature** combiner is **HIDE/UVO's own construction** — a
   *profile*, not a standard. UVO must not present it in a "standard" register.
2. Suite 1's strength therefore rests on the two standard primitives' own security
   **plus** HIDE's combiner design and review, which is pre-1.0 and unaudited
   (§7, `docs/limitations.md`).
3. The suite-id registry is the **agility path**: a future standardised signature
   combiner becomes a *new* suite id, never a mutation of suite 1.

### 3.4 Hybrid key agreement (consumed transparently, for completeness)

UVO's *signature* path uses only suite 1. HIDE separately uses hybrid **key
agreement** / KEMs, whose standards do exist:

- **X-Wing** — HIDE's hybrid KEM, built on X25519 + ML-KEM-768. Combiner:
  `SHA3-256(ss_M ‖ ss_X ‖ ct_X ‖ pk_X ‖ XWingLabel)`; sizes pk 1216 B, sk 32 B,
  ct 1120 B. **X-Wing is an Internet-Draft (individual submission), not an RFC**,
  and is **not an authenticated KEM**.
- **RFC 10024 / RFC 9954** — the standardised TLS hybrid key agreement
  (`X25519MLKEM768`) named in §3.3.

UVO does not reach into HIDE's KEM path in the Genesis phase. It is named here so
no reader assumes the *signature* combiner enjoys the same standing as the KEM
one. **UVO implements no primitive of its own** (§6): it consumes HIDE's.

### 3.5 FIPS 204 errata

FIPS 204 is **final** but carries a **Planning Note (31 July 2026)** directing
readers to the NIST **errata** spreadsheet for several minor issues to be
corrected in a future revision. UVO's wire format is HIDE's, but the ML-DSA-65
*parameters* must track the FIPS 204 text; the crypto layer **SHOULD** follow the
errata record (`docs/limitations.md`).

---

## 4. Domain separation

UVO signs under two contexts, so a signature made for one purpose can never be
replayed as another:

| Constant | Bytes | Sign / verify | Message |
|---|---|---|---|
| `uvo_hide::TX_CONTEXT` | `UVO/1.0 transaction` | `sign_tx` / `verify_tx` | the 32-byte transaction identifier (`TxId`) |
| `uvo_hide::MANDATE_CONTEXT` | `UVO/1.0 mandate` | `sign_mandate` / `verify_mandate` | the 32-byte mandate identifier (`MandateId`) |

Both are signed with the hybrid scheme and the same device key. The version token
`1.0` is inside the context, so a future scheme can re-label without reusing the
present domain. The transaction identifier itself already binds the domain,
chain, logical time, nonce and body (`spec/execution/determinism.md`), so a
transaction signature cannot be replayed into another domain even though the
context does not name one.

---

## 5. The boundary — what HIDE does **not** provide

HIDE is an identity-and-cryptography layer with a deliberately single answer: *which
device of this identity is trusted right now*. Everything economic is UVO's, and
some things are absent everywhere. Two whole-tree searches of HIDE for
`capability|permission|mandate|delegat|spending|budget|allowance|entitlement` and
for `wallet|payment|transaction|balance|escrow|…` return **empty** (HIDE
inventory §4).

| Concern | HIDE | UVO |
|---|---|---|
| Device membership / authority-at-position | **provides** | consumes as the identity snapshot |
| Device revocation and offline recovery | **provides** | consumes (`spec/identity/identity-and-ownership.md`) |
| Hybrid signatures, both halves required | **provides** | consumes verbatim |
| Envelope encryption, key files, epochs | provides (not used in Genesis) | — |
| **Authorization / capability / permission model** | **absent** | **UVO builds it** — `uvo-authority` |
| **Mandate / delegation of authority** | **absent** | **UVO builds it** (`spec/identity/mandates.md`) |
| **Spending / rate / value limit** | **absent** | **UVO builds it** (INV-09) |
| **"which device of this identity is trusted now"** | **provides** | consumes as the identity snapshot |
| **Key ↔ person binding** | **absent** | **absent in UVO too** — not solved |
| **Transparency *service*** (operated log, witness, gossip) | **absent** | **absent in UVO** — not operated |
| RFC 6962 / checkpoint / cosignature **verifiers** | provides | available; not used in Genesis |

Three consequences are normative:

1. **HIDE has no authorization model.** There is no capability token, permission
   bitmask, role, scope, mandate, delegation or value limit in HIDE. Every grant,
   scope, mandate and limit UVO needs is built on top of "which device is
   trusted" and lives in the economic crates. `spec/identity/mandates.md` is that
   layer.
2. **There is no transparency *service*.** HIDE ships the Merkle/checkpoint/
   witness-cosignature *verifiers*; **nobody operates a log or a witness**, so a
   log without a witness is a promise, not a proof and cannot detect a split
   view. UVO does not run the service.
3. **There is no key-to-person binding.** A valid signature proves a *key*
   signed; nothing ties that key to a human. UVO does not add one.

---

## 6. UVO implements no primitive

> **UVO implements no cryptographic primitive.** It composes HIDE, which composes
> pinned upstream crates.

- No hash, no signature scheme, no KEM, no AEAD, no KDF is written in UVO.
- The only cryptographic call UVO makes in the identity path is HIDE's hybrid
  `sign` / `verify`, and the only hash is SHA-256 as exposed by the platform.
- `#![forbid(unsafe_code)]` holds in every UVO crate except the FFI crate; there
  is no hand-rolled crypto to audit, because there is none.

A change that would add a primitive to UVO is a change to this document first.

---

## 7. What this profile does not claim

- It does **not** claim HIDE is audited. Neither HIDE nor its upstream crates are
  audited; the wire format is pre-1.0 (RC).
- It does **not** claim the pin is stable across a HIDE minor release; the pin is
  exact precisely because it is not.
- It does **not** claim hardware key protection, ratcheted forward secrecy,
  post-quantum group messaging, or a directory — none of these are consumed or
  provided here (HIDE inventory §10).

---

## References

- **NIST FIPS 204** — *Module-Lattice-Based Digital Signature Standard*, published
  13 August 2024 (`https://csrc.nist.gov/pubs/fips/204/final`) — the ML-DSA-65 half
  of suite 1, with its pending **errata** (§3.5).
- **NIST SP 800-227** — *Recommendations for Key-Encapsulation Mechanisms*,
  published 18 September 2025 (`https://csrc.nist.gov/pubs/sp/800/227/final`) — the
  KEM/combiner guidance (§3.3).
- **RFC 10024** — *Post-Quantum Traditional (PQ/T) Hybrid Key Agreement Mechanisms
  for TLS 1.3* — standardises `X25519MLKEM768` (§3.3, §3.4); with **RFC 9954** for
  the generic hybrid framework.
- `draft-connolly-cfrg-xwing-kem` — *X-Wing: general-purpose hybrid post-quantum
  KEM* — **Internet-Draft, not an RFC** (§3.4).
- RFC 8032 — *Edwards-Curve Digital Signature Algorithm (EdDSA)* — the Ed25519
  half of suite 1.
- `spec/identity/identity-and-ownership.md` (UVO-0003) — how the identity log is
  exposed to the engine and why ownership survives recovery.
- `spec/identity/mandates.md` (UVO-0009) — the authorization layer HIDE lacks.
- `spec/execution/determinism.md` (UVO-0005b) — what the signed identifier binds.
- `research/hide-inventory.md` — the read-only inventory of what HIDE implements,
  crate by crate, with file:line evidence.
- `docs/limitations.md` — the honest status of the crypto surface.
