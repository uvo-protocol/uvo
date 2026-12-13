# Owner decisions OWN-5 and OWN-6 — decision input

- **Prepared:** 2026-12-13.
- **Feeds:** `governance/DECISIONS.md` **OWN-5** (commission the cryptographic
  audit; choose the platform whose secure element holds a signing key) and
  **OWN-6** (operate the key-transparency log with a co-signing witness).
- **Criteria these decisions close:** `docs/audit-scope.md` § *Condition (2):
  hardware key protection* and § *Condition (3): an operated key-transparency
  log*.
- **Standing:** this is **decision input, not a decision**. It endorses no vendor
  and no product, it commissions nothing, and it satisfies no criterion. The
  owner decides; the choice is then recorded in `governance/DECISIONS.md`.

## What is being decided, in one line each

- **OWN-5.** A signing key must be held by a device that cannot export it, and the
  audit must be commissioned with the scope in `docs/audit-scope.md`. Two
  sub-decisions: **which platform** carries the key, and **who audits**.
- **OWN-6.** A key-transparency log with a co-signing witness must be **operated**
  — run as a service with an owner and an availability claim.

## The owner's answer, 2026-12-13

**OWN-5 (a), the platform, was decided** the day after this input was written and is recorded as
**GD-0017** (`docs/decisions/0017-hardware-key-platform.md`): one secure element per key, holding
**both** halves of the hybrid signature — a device secure element of the Android Keystore class for keys
a person holds, and a cloud HSM or KMS supporting both Ed25519 and ML-DSA-65 for the keys a service or a
node holds. The **class** was chosen and no **vendor** was: the vendor, the attestation story and the key
ceremony are settled with the auditor's opinion.

What that changes in this document: the candidate designs below are no longer equally open — the first is
the chosen class, and the other two are refused on the measured ground worked out in
`docs/status/2026-12-13-hybrid-split-designs.md`. What it does **not** change: no key has been generated
inside such an element, the software seed stays exportable through `Device::seed`, condition (2) of
`docs/audit-scope.md` stays **not met**, and **OWN-5 (b) — commissioning the audit — is still open**,
because signing an engagement is not something on this machine can do.

## OWN-5 (a) — the platform: the constraint that decides it

**The signature is hybrid.** A UVO signature is Ed25519 **and** ML-DSA-65 under a
single context, and verification accepts neither half alone. So the first question
is not "which device is convenient", it is **"which device can hold or produce
the post-quantum half"**. A keystore that supports only the classical half cannot
satisfy the criterion by itself.

**Where the key is today, measured 2026-12-13.** The private key lives in a
concrete struct (`Device`, holding `secret: SigningIdentity` in
`crates/uvo-hide/src/lib.rs`), and that struct **exports the raw seed**
(`Device::seed`); the CLI builds a device from a seed (`Device::from_seed`). That
is still true: the seam below changes where a signer is plugged in, not where the
key lives. What changed the same day is the seam itself — it was **delivered**
(`pub trait DeviceSigner`, see the next paragraph), so the signing entries
`sign_tx`, `sign_mandate` and `crates/uvo-net`'s `Envelope::sign` now take the
abstraction rather than `&Device`. Verification, unlike signing, was already
behind a trait (`SignatureVerifier`, implemented by `HybridVerifier`).

**The seam a device-backed signer requires — delivered 2026-12-13**, because it
is the same shape whichever platform is chosen:

1. **Delivered.** `pub trait DeviceSigner` in `crates/uvo-hide/src/lib.rs`,
  implemented by today's software `Device`; a device-backed type implements the
  same trait. It is deliberately narrow — the public half, a signing operation
  and a device id — and carries **no key-material accessor**: `Device::seed` is
  not on it.
2. **Delivered.** `sign_tx`, `sign_mandate` and `Envelope::sign` take
  `&dyn DeviceSigner` instead of `&Device`; the software path is unchanged
  behind it.
3. **In part.** Negative tests exist beside the frozen-vector test in
  `crates/uvo-hide/tests/uvo_signature_vector.rs`:
  `crates/uvo-hide/tests/signer_abstraction.rs` (a signer that is not a `Device`
  signs every entry point; the hybrid blob carries both halves and neither half
  alone verifies) and `crates/uvo-net/tests/signer_seam.rs` (the envelope path).
  What they cannot do is fail on the software-seed path, because there is no
  device-backed path to prefer: the test the criterion names arrives with the
  mechanism, and it must assert which implementation produced the signature —
  and, per `docs/status/2026-12-13-hybrid-split-designs.md`, which half the
  device holds.

Delivering the seam does **not** satisfy condition (2) — it is the extension
point the platform plugs into, and it must not be reported as the criterion met.
Two source-level guards now keep that honest in CI: a new place that materialises
key material must carry an explicit `key-material-ok: <reason>`
(`scripts/check-key-material-sites.mjs`), and every path and symbol named in
`docs/audit-scope.md` must still exist (`scripts/check-audit-scope-symbols.mjs`).

**Candidate platform classes, and the question each must answer.** These are
classes to evaluate, not endorsements; each was chosen because it can hold a
non-exportable key, and the decisive question differs per class.

| Candidate class | The question it must answer |
|---|---|
| **Android Keystore / StrongBox** | Can this device produce ML-DSA **and** Ed25519 signatures under one context, hardware-backed, with the key non-exportable? Hardware-backed ML-DSA in Android Keystore exists since Android 17 (March 2026) and ships on Pixel 11 (Tensor G6 + Titan M3); availability elsewhere is "on supported hardware", so a device matrix is required [S1]. |
| **Apple Secure Enclave / CryptoKit** | Does it hold and sign ML-DSA-65, or only the classical curve keys? If only the classical half, the hybrid must be split (see below). |
| **TPM 2.0** | Does the platform TPM's firmware expose ML-DSA, or only RSA/ECC, and does it sign an arbitrary payload or only a digest with a restricted key? |
| **FIDO2 / CTAP authenticator** | Does it sign an arbitrary application payload, or only WebAuthn assertions over a challenge — i.e. can it carry a UVO transaction at all? |
| **An HSM (PKCS#11)** | For a server-side issuer (not an end-user device): does it hold ML-DSA-65, and what is the attestation and cost model? |

**The three designs to weigh.** Whichever platform is chosen, one of these splits
is the shape of the answer, and each must be stated in the record:

1. **Both halves in one device** — strongest, and it depends entirely on the
   first table row's answer;
2. **Classical half in the device, ML-DSA half in software** — achievable sooner
   on today's hardware, but the criterion is then met only for the half the
   device holds, and the record must say so plainly rather than implying the
   whole signature is hardware-backed;
3. **Both halves in software but non-exportable on the platform** — only counts
   if the platform genuinely prevents export; `Device::seed` is the counterexample
   that must not remain.

**Sources.** [S1] *Post-quantum security on Android: From hardware to
applications*, Google Security Blog, published 2026-12-10 —
<https://blog.google/security/post-quantum-security-on-android>. It states that
Android 17 introduced hardware-backed ML-DSA keys in Android Keystore and a
hybrid signing scheme in Play App Signing, that these ship on Pixel 11 (Tensor
G6 + Titan M3), and that developers should "use ML-DSA for digital signatures
backed by Android Keystore keys on supported hardware". Every other row of the
table above is an **open question** — no capability is asserted for those
platforms in this document, because none was verified here.

## OWN-5 (b) — the audit: what the engagement needs before it can be priced

The scope, the out-of-scope list, the inputs handed over and the report contents
are already written in `docs/audit-scope.md`. What the owner supplies is the two
things no document can: **an auditor** (a firm with experience of hybrid signature
combiners and canonical encodings) and **the engagement terms**. The artifact is
ready to send as it stands.

## OWN-6 — operating the log and the witness

**What "operated" requires**, from `docs/audit-scope.md` § *Condition (3)*: a
running log with append-only semantics; a **co-signing witness** that detects a
split view; published checkpoints; and a consumer that verifies them. The
repository already contains the Merkle/checkpoint/witness-cosignature
**verifiers** in HIDE; what does not exist is anyone running the service, and a
log without a witness cannot detect a split view.

**Classes of implementation to evaluate.** The landscape of transparency logs
includes RFC 6962-style (Certificate Transparency) logs, Sigsum, and Trillian.
This document asserts **no** capability for any of them: each candidate must be
checked for the property the criterion names — a **witnessed** checkpoint that
makes two divergent views of the log detectable by a third party.

**The questions the operator must answer**, which are what OWN-6 actually decides:

1. **Who operates it** — the owner as a service, or a third party with an
   availability claim? The criterion says *operated*, not *deployed once*.
2. **Who witnesses** — a witness that shares the operator's failure domain is not
   a witness; a second, independent party is the point of the condition.
3. **Where checkpoints are published**, and how a consumer pins one.
4. **What the consumer is** — the HIDE verifier the repository already has, used
   by whom.
5. **The availability and cost claim** the operator takes on.

## What is tractable without either decision, and what is not

- **Tractable now:** the signer seam (three call sites, one abstraction), because
  it is the same shape whatever platform is chosen, and the software path keeps
  working behind it.
- **Not tractable here:** the platform choice, the audit engagement, and the
  operator role. Each is a spend, a procurement or an operated service — the
  class of decision recorded as an `OWN-*` row rather than an engineering default.

## Ground rules

- This is input. It makes **no** decision, commissions **no** audit and names
  **no** winner among the candidates.
- **No criterion is met**: no audit is commissioned, no hardware-backed key
  exists, and no log is operated (`docs/limitations.md`, *Cryptography* and
  *Identity*).
- Capability claims are sourced or marked as open questions. The one cited source
  is dated 2026-12-10; platform support changes, so the matrix must be re-checked
  at decision time.
