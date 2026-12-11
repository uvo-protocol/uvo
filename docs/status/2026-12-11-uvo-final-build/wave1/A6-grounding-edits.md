# A6 — External-grounding edits (exact per-file old → new)

- **Task:** Done-means check — *"EACH claim in the spec that touches external
  standards MUST cite its source (RFC 8949 §4.2.1 + §4.2.2, FIPS 204, W3C VC 2.0,
  RDFC-1.0, MiCA) and NONE may contradict F-external §(b)."*
- **Input report:** `docs/status/2026-12-11-uvo-final-research/F-external-grounding.md`
- **Repo state at read:** `E:\gh\uvo`, branch `main`, HEAD `86d39297a16e`.
- **Output:** this file is the ONLY file written. Every block below is verbatim
  from the file as read, in the section named, so a later agent can apply it
  mechanically.
- **Tagging:** `VERIFIED` = I read the quoted text in the target file this pass;
  `EXPECTED` = a proposed citation/claim whose external source was not re-fetched
  here (source status taken from F-external, and re-tagged below).

## Honesty / fetch status (from F-external §(a)–(c), carried forward)

- **Fetched, VERIFIED by F-external:** RFC 8949 §4.2.1/§4.2.2/§4.2.3/§4.1/§5.4/
  §10/§5.6.1; NIST FIPS 204 (+errata note 31 Jul 2026); SP 800-227; RFC 10024
  (+RFC 9954); X-Wing draft; W3C VC 2.0 (+§5.9); W3C RDFC-1.0; ISO 20022 home;
  MiCA **ESMA page**; TLA+; AP2. All these URLs are safe to cite.
- **NOT fetched — do not invent text from them:**
  - **MiCA EUR-Lex** text — extraction failed. → cite only the **regulation id
    `(EU) 2023/1114`, CELEX `32023R1114`, URL `https://eur-lex.europa.eu/eli/reg/2023/1114/oj`**
    + the live **ESMA** page (VERIFIED); **no article number is quoted** anywhere
    below (**EXPECTED** that the regulation id resolves; the id itself is
    standard and the ESMA page confirms MiCA is in force).
  - **CNSA 2.0** — HTTP 404 at the cited URL. → **NOT cited anywhere** below.
  - RFC 8610 (CDDL) — not re-fetched (already in `research/web-research.md`).
    → cited only as *optional schema notation*, VERIFIED-as-existing-RFC.
  - CDE draft (`draft-ietf-cbor-cde`) — the **datatracker page was read** and shows
    **Expired & archived (parked WG document)**. → cited only as work-in-progress.
  - RFC 8032, RFC 2099 (self-evident additions) — noted as EXPECTED where used as
    a label only.

---

# 1. `spec/value/binary.md` (UVO-0002)

Fixes F §(b)#1 (the "§4.2.1 = one byte string" overstatement). Adds: §4.2.2
explicit choices, §4.2.3 bytewise-vs-length-first, §4.1 UVO-enforces note,
security framing (§10/§5.4/§5.6.1), CDDL (optional), CDE draft (WIP).

## 1.1 Header "Depends on" row — **VERIFIED**

**CURRENT:**
```
| **Depends on** | RFC 8949 §3.1, §3.4.3, §4.2.1, §10 |
```
**REPLACE WITH:**
```
| **Depends on** | RFC 8949 §3.1, §3.4.3, §4.1, §4.2.1, §4.2.2, §4.2.3, §5.4, §5.6.1, §10 |
```

## 1.2 §1 Scope paragraph — **VERIFIED**

**CURRENT:**
```
The profile is **deterministic CBOR** as defined by RFC 8949 §4.2.1 ("Core
Deterministic Encoding Requirements"). UVO adopts that profile in full and adds
the size limits in §8. The key words **MUST**, **MUST NOT**, **SHOULD** and
**MAY** are to be interpreted as described in RFC 2119.
```
**REPLACE WITH:**
```
The profile is **deterministic CBOR**: the **core deterministic encoding
requirements** of RFC 8949 §4.2.1 ("Core Deterministic Encoding Requirements"),
which UVO adopts in full, **plus** UVO's own explicit answer to every choice that
RFC 8949 §4.2.2 ("Additional Deterministic Encoding Considerations") leaves to the
application (§4.7), **plus** the size limits in §8. The key words **MUST**,
**MUST NOT**, **SHOULD** and **MAY** are to be interpreted as described in RFC
2119.

RFC 8949 §4.2.1 states *requirements a protocol may adopt*; it does **not** by
itself yield one byte string. RFC 8949 §4.1 ("Preferred Serialization") says
*"the present specification does not put the burden of enforcing this preference
on either the encoder or decoder."* **UVO adds that enforcement as its own
normative obligation** (§4.7, §6): a UVO encoder emits only the preferred form and
a UVO decoder **MUST** refuse anything that is not already canonical. The single
canonical byte string is therefore the joint result of §4.2.1 **and** the UVO
decisions in §4.7–§4.9 below — not of §4.2.1 alone.
```

## 1.3 New subsections §4.7–§4.11 — insert after §4.6 (`## 5. Encoding algorithm`) — **VERIFIED**

Locate the end of §4.6 (the last lines before `## 5. Encoding algorithm`):
```
### 4.6 Exactly one top-level value (C-9)

A decoded byte string **MUST** contain exactly one CBOR value and nothing after
it. The decoder tracks its offset and, on completion, requires
`position == input.len()`. Any trailing byte is refused as
`NonCanonical("trailing bytes after the top-level value")`.

## 5. Encoding algorithm
```
**REPLACE WITH** (same text, with the new subsections inserted before `## 5`):
```
### 4.6 Exactly one top-level value (C-9)

A decoded byte string **MUST** contain exactly one CBOR value and nothing after
it. The decoder tracks its offset and, on completion, requires
`position == input.len()`. Any trailing byte is refused as
`NonCanonical("trailing bytes after the top-level value")`.

### 4.7 The RFC 8949 §4.2.2 choices UVO makes explicit (C-10)

RFC 8949 §4.2.2 ("Additional Deterministic Encoding Considerations") states that
several decisions are left to the application to make explicit — §4.2.1 alone
does not settle them, so a protocol that adopted only §4.2.1 could produce more
than one byte string for the same value. UVO fixes **every** one of them:

| RFC 8949 §4.2.2 choice | UVO's decision | Enforced |
|---|---|---|
| Integral-vs-float | **Integers only; no float exists** (`0x01` is the only encoding of one). All three float forms (`0xf9`/`0xfa`/`0xfb`) are refused. | §4.4 |
| Tags present vs absent | **Only tag 2 is permitted**, and only for a value `> u64::MAX` (§4.5); every other tag is refused. | §4.4, §4.5 |
| Negative zero (`−0.0`) | **Cannot arise** — UVO has no float and no signed quantity (major type 1 is forbidden, §3). | §3, §4.4 |
| NaN | **Cannot arise** — no float is permitted; RFC 8949's suggested single NaN (`0xf97e00`) is not relevant. | §4.4 |
| Subnormal numbers | **Cannot arise** — no float is permitted. | §4.4 |
| Bignum-vs-integer | **Forced, one form per value**: `≤ u64::MAX` is a plain unsigned integer; `> u64::MAX` is tag-2 bignum with a minimal big-endian payload and no leading zero. | §4.5 |
| Decimal fractions / bigfloats | **Forbidden** — no float, no tag 4 (decimal fraction), no tag 5 (bigfloat); tags are limited to 2. | §4.4 |

Because every §4.2.2 choice is fixed, the same logical value has **exactly one**
canonical encoding, and a decoder that refuses the non-canonical alternatives is
the only conforming decoder.

### 4.8 Map-key order is bytewise (§4.2.1), not length-first (§4.2.3) (C-3)

RFC 8949 keeps two map-key orders: the **core** requirement of **§4.2.1** (keys
sorted in the bytewise lexicographic order of their deterministic encodings) and
the legacy RFC 7049 order — retained for compatibility as **§4.2.3 "Length-First
Map Key Ordering"** — in which a shorter key precedes a longer one regardless of
content. RFC 8949 *"avoids this term ['Canonical']"* precisely because the two
orders differ.

UVO uses the **§4.2.1 bytewise order only**; the length-first (§4.2.3) order is
**forbidden**. Stated so no two implementers can choose different orders and
produce two byte strings for one map: a map sorted length-first is refused exactly
as any other out-of-order map is (§4.3, C-3).

### 4.9 Security framing (RFC 8949 §10, §5.4, §5.6.1)

The rules above are not cosmetic; each closes a stated security consideration.

- **Malleability.** RFC 8949 §10 notes *"the numeric value … 'one' might be
  expressed as an integer or a bignum … acceptance or rejection can have security
  implications."* UVO's forced bignum-vs-integer choice (§4.5) and shortest-header
  rule (§4.1) remove every such second form, so no integer is malleable. Refusing
  non-canonical input is exactly what makes a signature over bytes meaningful (§2).
- **Duplicate map keys.** RFC 8949 §5.6.1 ("Equivalence of Keys") requires that
  *"A CBOR-based protocol MUST define what to do when a receiving application sees
  multiple identical keys."* UVO's answer is to **refuse** a map whose keys are not
  strictly ascending (§4.3, C-3); a duplicate key is never silently last-wins.
- **Resource limits.** RFC 8949 §10 names decoders a hostile-input surface
  (resource exhaustion from declared-but-absent lengths). UVO bounds reader work
  with `MAX_BYTES`/`MAX_ITEMS` (§8) and refuses a length that runs past the input.
- **Ossification trade-off (deliberate).** RFC 8949 §5.4 warns that treating an
  unrecognised-but-well-formed item as an error *"can cause ossification and is
  thus not encouraged."* UVO **takes that trade knowingly**: a canonical decoder
  refuses every item outside this profile (§4.4) — including future tags and simple
  values — because a signature format must not silently grow extra encodings.
  Extending the format is a **versioned** change (§8), never a lenient decode.

### 4.10 Schema description (optional)

UVO's canonical byte format is fully specified by this document; a machine-readable
*schema* is neither required nor normative. Where a consumer wants one, **CDDL
(RFC 8610)** — the Concise Data Definition Language — is the appropriate notation
to describe a CBOR structure. CDDL describes **shape** and carries no determinism
guarantee of its own, so it never replaces the rules here.

### 4.11 Relationship to the CDE draft (work in progress, not a standard)

The IETF *CBOR Common Deterministic Encoding (CDE)* draft (`draft-ietf-cbor-cde`)
aims at a single cross-application deterministic profile (a BCP), built on §4.2's
"core requirements" plus a definite-length-only constraint. It is **not an RFC**:
at the time of writing it is an **expired, archived (parked) Working-Group draft,
not a published Best Current Practice**. UVO therefore **does not depend on it** and
does not present it as a standard; it is named only as the direction the ecosystem
may take. UVO's profile is self-contained and needs no CDE.

## 5. Encoding algorithm
```

## 1.4 §12 References — **VERIFIED**

**CURRENT:**
```
## 12. References

- RFC 8949, *Concise Binary Object Representation (CBOR)* — §3.1 (major types),
  §3.4.3 (tag 2, positive bignum), §4.2.1 (core deterministic encoding),
  §10 (security considerations).
- RFC 2119 — requirement keywords.
```
**REPLACE WITH:**
```
## 12. References

- RFC 8949, *Concise Binary Object Representation (CBOR)* (STD 94) —
  §3.1 (major types), §3.4.3 (tag 2, positive bignum), §4.1 (preferred
  serialization — *not* enforced by the RFC), §4.2.1 (core deterministic
  encoding), §4.2.2 (additional deterministic encoding considerations — the
  choices UVO fixes in §4.7), §4.2.3 (length-first map key ordering — the
  alternative UVO forbids in §4.8), §5.4 (validity and evolution), §5.6.1
  (equivalence of keys), §10 (security considerations).
- RFC 8610 — *Concise Data Definition Language (CDDL)* — the optional schema
  notation named in §4.10.
- `draft-ietf-cbor-cde` — *CBOR Common Deterministic Encoding (CDE)* — an
  **expired** IETF draft, cited in §4.11 as work in progress, **not** a standard.
- RFC 2119 — requirement keywords.
```

---

# 2. `spec/identity/hide-profile.md` (UVO-0004)

Fixes F §(b)#3 (suite-1 combiner is not standardised). Adds FIPS 204 (+errata),
SP 800-227, RFC 10024 (+RFC 9954), X-Wing draft. **CNSA 2.0 is deliberately not
cited (URL 404s).**

## 2.1 New subsections §3.3–§3.5 — insert after §3.2 (`## 4. Domain separation`) — **VERIFIED**

Locate the end of §3.2:
```
### 3.2 Reserved contexts

HIDE reserves any context beginning with the bytes `HIDE/`
(`RESERVED_CONTEXT_PREFIX`); application code cannot mint protocol signatures.
UVO's contexts (§4) therefore begin `UVO/`, and callers SHOULD sign through the
`uvo-hide` helpers rather than calling HIDE directly, so the context is not
mistaken.

## 4. Domain separation
```
**REPLACE WITH** (same text, new subsections inserted before `## 4`):
```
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

## 4. Domain separation
```

## 2.2 References — **VERIFIED**

**CURRENT:**
```
## References

- `spec/identity/identity-and-ownership.md` (UVO-0003) — how the identity log is
  exposed to the engine and why ownership survives recovery.
- `spec/identity/mandates.md` (UVO-0009) — the authorization layer HIDE lacks.
- `spec/execution/determinism.md` (UVO-0005b) — what the signed identifier binds.
- `research/hide-inventory.md` — the read-only inventory of what HIDE implements,
  crate by crate, with file:line evidence.
- `docs/limitations.md` — the honest status of the crypto surface.
```
**REPLACE WITH:**
```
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
```

---

# 3. `spec/identity/mandates.md` (UVO-0009)

Fixes F §(b)#2 scoping and the VC contrast. Adds W3C VC 2.0 (+§5.9), RDFC-1.0,
and the AP2 / ERC-4337 / x402 differentiation.

## 3.1 New subsections §8.1–§8.2 — insert after the §8 positioning bullets (`## 9. Rejection codes`) — **VERIFIED**

Locate the end of §8:
```
- **Versus ERC-4337 session keys.** ERC-4337 achieves similar *effects* (time
  windows, per-token caps) through **chain-specific smart-contract code**. UVO
  makes the same object **portable, rail-agnostic and deterministic**: the
  decision is a pure function an independent implementation can reproduce, with
  no EVM and no gas, and it is enforced by the economic engine rather than by an
  account contract.

---

## 9. Rejection codes
```
**REPLACE WITH** (same bullets, §8.1/§8.2 inserted before the `---`):
```
- **Versus ERC-4337 session keys.** ERC-4337 achieves similar *effects* (time
  windows, per-token caps) through **chain-specific smart-contract code**. UVO
  makes the same object **portable, rail-agnostic and deterministic**: the
  decision is a pure function an independent implementation can reproduce, with
  no EVM and no gas, and it is enforced by the economic engine rather than by an
  account contract.

### 8.1 The W3C Verifiable Credentials interop profile, and the other canonicalisation

A UVO mandate is **not** a W3C Verifiable Credential, and UVO's authority model is
**not** the VC model. Where UVO must **interoperate** with the W3C ecosystem it
does so through an interop profile, and that profile must be stated precisely
because the two models differ in exactly the way that matters:

- **W3C Verifiable Credentials Data Model v2.0** (W3C Recommendation, 15 May 2025,
  `https://www.w3.org/TR/vc-data-model-2.0/`) defines issuer/holder/subject roles
  and a *claim of truth* secured by Data Integrity 1.0 or VC-JOSE-COSE. **§5.9
  ("Authorization")** is explicit that the specification does *"not provide a
  complete solution for RBAC or ABAC. Authorization is not an appropriate use for
  this specification without an accompanying authorization framework."* A VC
  therefore asserts *that a claim is true*; a UVO **mandate** asserts *authority
  over value* under UVO's own framework — which is precisely the "accompanying
  authorization framework" VC §5.9 says VC does not supply. UVO's mandate **is**
  that framework; a VC, at most, **carries** a mandate's body in the interop
  profile.
- **The other canonicalisation.** If a UVO surface is expressed as a VC/JSON-LD
  graph, that graph is canonicalised and signed with **RDF Dataset Canonicalization
  1.0 (RDFC-1.0)** — the W3C Recommendation of 21 May 2024, successor to URDNA2015,
  `https://www.w3.org/TR/rdf-canon/` — **not** with UVO's deterministic CBOR. "One
  canonical encoding" is true **only inside UVO's CBOR** (`spec/value/binary.md`);
  it is **not** a claim that every UVO-adjacent surface uses one canonical form.
  The interop profile names RDFC-1.0 as *its* canonicalisation and does not pretend
  CBOR applies there.
- **Status lists and unlinkability.** VC 2.0 §4.10 requires that status lists
  *"MUST NOT enable tracking of individuals."* A UVO interop profile that carries
  `credentialStatus` inherits that duty; UVO's own revocation (State, §7) has no
  per-credential "phoning home" and no status-list dependence.

### 8.2 Versus AP2, x402 and ERC-4337 — where the authority lives

The §8 table records the comparison; the two points that must not be lost:

- **Versus AP2 (Google Agent Payments Protocol, 16 September 2025).** AP2's
  *Mandate* is a set of **verifiable credentials** (Intent / Cart / Payment) signed
  through a purchase flow on card rails, bound to A2A/MCP. UVO's mandate is a
  **state-transition authority object**, monetary-neutral and rail-independent,
  enforced by a deterministic ledger; the sub-mandate graph and the cumulative
  spend accumulator are first-class. AP2 is payments-centric; UVO is a value model,
  not a payments flow.
- **Versus x402 / ERC-4337.** x402 (HTTP-402 revival, Coinbase,
  `https://x402.org/`) authorises **one payment per request** with no delegation
  and no delegate identity distinct from the payer; ERC-4337 session keys
  (`https://eips.ethereum.org/EIPS/eip-4337`) achieve time-windows and per-token
  caps through **chain-specific contract code**, with signatures bound to `chainid`
  and the `EntryPoint` against replay. UVO makes the object **portable,
  rail-agnostic and deterministic** (no EVM, no gas), and puts the replay binding
  into the **canonical signed payload itself** (`spec/value/binary.md`, UVO-0012),
  not into an EIP convention layered over a chain. Both x402 and ERC-4337 settle
  *under* a UVO mandate; neither is UVO's authority model.

---

## 9. Rejection codes
```

## 3.2 References — **VERIFIED**

**CURRENT:**
```
## References

- `spec/identity/identity-and-ownership.md` (UVO-0003) — `EntityId`, the identity
  snapshot and the trusted-device test the delegate must pass.
- `spec/identity/hide-profile.md` (UVO-0004) — the hybrid signature and the
  `UVO/1.0 mandate` context.
- `spec/execution/determinism.md` (UVO-0005b) — why `evaluate` is pure.
- `docs/invariants-status.md` — INV-09, INV-16, INV-17 and their tests.
- `docs/related-work.md` — the full prior-art positioning (AP2, x402, ERC-4337,
  and the rest).
```
**REPLACE WITH:**
```
## References

- `spec/identity/identity-and-ownership.md` (UVO-0003) — `EntityId`, the identity
  snapshot and the trusted-device test the delegate must pass.
- `spec/identity/hide-profile.md` (UVO-0004) — the hybrid signature and the
  `UVO/1.0 mandate` context.
- `spec/execution/determinism.md` (UVO-0005b) — why `evaluate` is pure.
- `spec/value/binary.md` (UVO-0002) — the canonical signed payload the replay
  binding lives in.
- W3C **Verifiable Credentials Data Model v2.0** (Recommendation, 15 May 2025,
  `https://www.w3.org/TR/vc-data-model-2.0/`) — the interop profile and the §5.9
  "Authorization" limit (§8.1).
- W3C **RDF Dataset Canonicalization** (RDFC-1.0 / URDNA2015, Recommendation,
  21 May 2024, `https://www.w3.org/TR/rdf-canon/`) — the *other* canonicalisation
  a VC/JSON-LD surface uses (§8.1).
- **Google AP2** — Agent Payments Protocol, 16 September 2025 (§8.2).
- **x402** (`https://x402.org/`) and **ERC-4337**
  (`https://eips.ethereum.org/EIPS/eip-4337`) — the agent-payment and
  account-abstraction neighbours (§8.2).
- `docs/invariants-status.md` — INV-09, INV-16, INV-17 and their tests.
- `docs/related-work.md` — the full prior-art positioning (AP2, x402, ERC-4337,
  and the rest).
```

---

# 4. `spec/interoperability/settlement.md` (UVO-0012)

Fixes the ISO 20022 framing. Adds ISO 20022 as a settlement **vocabulary** UVO can
express *into* (not a state model or a finality mechanism).

## 4.1 §1 "External rail" definition — **VERIFIED**

**CURRENT:**
```
- **External rail** — a payment or settlement system outside UVO (the research
  notes ISO 20022 as the settlement-domain vocabulary such a profile would map to).
```
**REPLACE WITH:**
```
- **External rail** — a payment or settlement system outside UVO. ISO 20022 is
  the settlement-domain vocabulary such a profile would map to (§11) — a message
  scheme to express *into*, not a state model or a finality mechanism.
```

## 4.2 New section §11 — append at end of file — **VERIFIED**

Locate the final paragraph of §10:
```
The replay binding is the one part of this specification that is real today; keep
the two apart when reading the status line.
```
**REPLACE WITH** (same text, new §11 appended):
```
The replay binding is the one part of this specification that is real today; keep
the two apart when reading the status line.

---

## 11. ISO 20022 as a settlement vocabulary (not a state model)

Where a UVO settlement profile touches **real banking rails**, its transfer
semantics should map to **ISO 20022** — the ISO/TC 68 financial-messaging scheme,
*"a common platform for the development of messages"* for payments, securities and
cards, and the vocabulary cross-border and high-value payments are converging on
(for example `pacs.008`, the customer credit transfer).

**What ISO 20022 is, precisely.** It is a **message-semantics and syntax**
standard. It is **not** a state-transition model, and it provides **no finality
mechanism**: a well-formed `pacs.008` message says nothing about whether the value
it describes is final or duplicated. UVO therefore treats ISO 20022 as a
**settlement-domain vocabulary it can express *into*** — one target profile — and
never as UVO's core or as a source of its finality predicate (§2.3). ISO 20022's
applicability to **non-fiat / native** value is not standardised; UVO treats it as
one profile among others, and a settlement that claims an ISO 20022 mapping
**MUST** name that mapping explicitly (SR-12).

ISO 20022 is cited here as the settlement vocabulary. **No ISO 20022 mapping is
implemented** (see §10).
```

---

# 5. `spec/economy/monetary-models.md` (UVO-0011)

Fixes F §(b)#4 (a spec cannot wave MiCA away). Adds MiCA id + ESMA; states the
spec does **not** pre-classify (per-unit, per legal opinion). **No article number
is quoted** (EUR-Lex not fetched).

## 5.1 New subsection §2.7 — insert after §2.6 (`## 3. Refusals`) — **VERIFIED**

Locate the end of §2.6:
```
A deployment **SHOULD** record each monetary choice of §2.1 — issuance policy,
supply cap, decimals, issuer model, and any regulatory classification — as a
**governance input** with its rationale, not as an engineering default. This is a
RECOMMENDED practice, not an enforced rule; the protocol enforces only what the
invariants say.

---

## 3. Refusals
```
**REPLACE WITH** (same text, §2.7 inserted before the `---`):
```
A deployment **SHOULD** record each monetary choice of §2.1 — issuance policy,
supply cap, decimals, issuer model, and any regulatory classification — as a
**governance input** with its rationale, not as an engineering default. This is a
RECOMMENDED practice, not an enforced rule; the protocol enforces only what the
invariants say.

### 2.7 The EU regulatory perimeter (MiCA) — per-unit, never pre-classified

A unit built **on** UVO can be a regulated crypto-asset in the EU, and UVO cannot
and does not decide that. The relevant frame:

- **Regulation (EU) 2023/1114 (MiCA)** — the *Markets in Crypto-Assets
  Regulation* (CELEX `32023R1114`, `https://eur-lex.europa.eu/eli/reg/2023/1114/oj`)
  — sorts crypto-assets into **ART** (asset-referenced tokens), **EMT** (e-money
  tokens) and **other crypto-assets**, and imposes a **CASP** authorisation regime.
  Its duties attach to *offerors, issuers and service providers*.
- **ESMA** — *Markets in Crypto-Assets Regulation (MiCA)*,
  `https://www.esma.europa.eu/esmas-activities/digital-finance-and-innovation/markets-crypto-assets-regulation-mica`
  — the regulation *"entered into force in June 2023"*; ESMA maintains the
  **Interim MiCA Register** and is completing Level 2/3 measures and
  white-paper/order-book **data standards**. ESMA notes the white papers in its
  register *"have not been reviewed or approved by any competent authority."*

**The rule UVO MUST respect.** Being a *specification* does **not** place units
built on it outside MiCA. MiCA's duties attach to *offerors/issuers/CASPs*, and a
neutral format is not itself an offer — but the **classification of any given unit
(ART / EMT / other) is a per-unit legal determination**, not a property of the
specification. UVO therefore **MUST NOT** pre-classify, and **MUST NOT** claim
that "because UVO is a spec, anything on it is outside MiCA." Any unit a
deployment builds on UVO passes through this document (§2.1, §2.6) and a legal
opinion; the spec records the perimeter as a governance input and stops.

**Honesty tag.** The MiCA EUR-Lex text could **not** be fetched during the
research pass (EUR-Lex extraction failed); the regulation id and the ESMA page
*were* verified. No MiCA **article number** is quoted here, and none may be until
the text is read directly.

---

## 3. Refusals
```

## 5.2 References — **VERIFIED**

**CURRENT:**
```
- `research/web-research.md` §8.1 (endogenous money), §8.3 (MiCA, TFR).
- `uvo-value::{AssetClass, AssetClass::derive_id}`,
```
**REPLACE WITH:**
```
- `research/web-research.md` §8.1 (endogenous money), §8.3 (MiCA, TFR).
- **Regulation (EU) 2023/1114 (MiCA)** (CELEX `32023R1114`,
  `https://eur-lex.europa.eu/eli/reg/2023/1114/oj`) and the **ESMA** MiCA page
  (`https://www.esma.europa.eu/esmas-activities/digital-finance-and-innovation/markets-crypto-assets-regulation-mica`)
  — the EU perimeter, per-unit and not pre-classified (§2.7).
- `uvo-value::{AssetClass, AssetClass::derive_id}`,
```

---

# 6. `docs/related-work.md`

Fixes wording implying "§4.2.1 alone yields one byte string" / "our suite is a
standard" / "one canonical encoding everywhere".

## 6.1 RFC 8949 section — **VERIFIED**

**CURRENT:**
```
## RFC 8949 (CBOR) and deterministic encoding

**What it is.** *Concise Binary Object Representation*, Internet Standard STD 94. Its **§4.2.1**
core deterministic encoding requires preferred (shortest) serialisation, forbids indefinite-length
items, and requires map keys sorted by the bytewise order of their encodings; §4.2.2 catalogues the
footguns (NaN, negative zero, bignum-vs-integer). Crucially, the RFC defines *requirements a
protocol must adopt* — it enforces nothing by itself.

**What UVO takes.** Deterministic CBOR §4.2.1 as the canonical binary (UVO-0002), enforced on
decode, with frozen **acceptance *and* rejection** vectors so two implementations agree
byte-for-byte on what was signed.

**What UVO does differently.** RFC 8949 is a format; UVO is the protocol that *declares* the exact
deterministic profile, forbids the non-canonical encodings, and makes "reject non-canonical input"
a normative obligation. Without that declaration, signatures are malleable — the reason UVO-0002
is the interop keystone the spec forbids implementations from improvising.
```
**REPLACE WITH:**
```
## RFC 8949 (CBOR) and deterministic encoding

**What it is.** *Concise Binary Object Representation*, Internet Standard STD 94. Its **§4.2.1**
core deterministic encoding requires preferred (shortest) serialisation, forbids indefinite-length
items, and requires map keys sorted by the bytewise order of their encodings; §4.2.2 catalogues the
decisions left to the application (integral-vs-float, tags, negative zero, NaN, subnormals,
bignum-vs-integer); §4.2.3 keeps the legacy length-first key order as an alternative. Crucially,
the RFC defines *requirements a protocol must adopt* and is explicit (§4.1) that *it does not
enforce preferred serialization itself* — **§4.2.1 alone does not yield one byte string**.

**What UVO takes.** Deterministic CBOR §4.2.1 **plus UVO's own explicit answer to every §4.2.2
choice** (UVO-0002 §4.7) as the canonical binary, enforced on decode, with frozen **acceptance
*and* rejection** vectors so two implementations agree byte-for-byte on what was signed.

**What UVO does differently.** RFC 8949 is a format; UVO is the protocol that *fixes* the §4.2.2
choices, forbids the non-canonical encodings, and makes "reject non-canonical input" a normative
obligation the RFC itself declines to impose. Without that declaration, the same value could have
more than one byte string and signatures would be malleable — the reason UVO-0002 is the interop
keystone the spec forbids implementations from improvising.

**Not the only canonical form.** UVO's "one canonical encoding" is true **only inside its own
CBOR**. A UVO surface expressed through the W3C VC/JSON-LD path instead canonicalises with **RDF
Dataset Canonicalization (RDFC-1.0)**, the W3C Recommendation of 21 May 2024
(`https://www.w3.org/TR/rdf-canon/`) — a different algorithm that UVO names for that profile rather
than pretending CBOR applies.
```

## 6.2 W3C VC 2.0 section — **VERIFIED**

**CURRENT:**
```
**What UVO does differently.** A VC asserts that a claim is *true*; a UVO mandate asserts
*authority to move value* and is bounded by spend, expiry, a recipient allow-list and
revocation, enforced deterministically (UVO-0009, UVO-0005b). VC is an interop profile for UVO,
not its authority model.
```
**REPLACE WITH:**
```
**What UVO does differently.** A VC asserts that a claim is *true*; a UVO mandate asserts
*authority to move value* and is bounded by spend, expiry, a recipient allow-list and
revocation, enforced deterministically (UVO-0009, UVO-0005b). VC 2.0 **§5.9 ("Authorization")**
is explicit that the spec does *not* supply an authorization framework; UVO's mandate **is** that
framework (UVO-0009 §8.1). VC is an interop profile for UVO, not its authority model; a
JSON-LD/VC surface canonicalises with **RDFC-1.0** (`https://www.w3.org/TR/rdf-canon/`), not CBOR.
```

## 6.3 NIST FIPS 203/204/205 section — **VERIFIED**

**CURRENT:**
```
**What UVO does differently.** UVO standardises neither the algorithms nor their hybrid combiner;
it pins the hybrids (X-Wing, X25519MLKEM768) as *profiles* with an agility path, and it states
plainly that current Rust PQC crates are unaudited. Post-quantum agility is a spec obligation,
not a lock-in.
```
**REPLACE WITH:**
```
**What UVO does differently.** UVO standardises neither the algorithms nor their hybrid combiner.
The standardised hybrids known today (RFC 10024 / RFC 9954 → `X25519MLKEM768`, with SP 800-227 for
KEM combiners) cover **key agreement and KEM**, **not** an Ed25519 + ML-DSA *signature* combiner:
suite 1's signature combiner is **HIDE/UVO's own construction**, presented as a profile with an
agility path, never as the standard (UVO-0004 §3.3). UVO states plainly that current Rust PQC
crates are unaudited. Post-quantum agility is a spec obligation, not a lock-in.
```

---

# 7. `docs/limitations.md`

## 7.1 Cryptography — "One suite" bullet — **VERIFIED**

**CURRENT:**
```
- **One suite.** Only signature suite 1 (hybrid Ed25519 + ML-DSA-65) exists. The
  registry supports adding a suite id, but there is no second suite to migrate
  to, so agility is a design property, not a demonstrated migration.
```
**REPLACE WITH:**
```
- **One suite, and its combiner is not standardised.** Only signature suite 1
  (hybrid Ed25519 + ML-DSA-65) exists. The registry supports adding a suite id,
  but there is no second suite to migrate to, so agility is a design property, not
  a demonstrated migration. **The Ed25519 + ML-DSA *signature* combiner is
  HIDE/UVO's own construction, not a standardised scheme** — no IETF/NIST standard
  defines one (the standardised hybrids, RFC 10024/9954 and SP 800-227, cover key
  agreement and KEM), and FIPS 204 carries a pending errata record (UVO-0004
  §3.3, §3.5).
```

## 7.2 Legal and naming — MiCA bullet — **VERIFIED**

**CURRENT:**
```
- **No token, no mainnet, no custody.** The Genesis phase deliberately launches
  none of these. Any monetary asset and its EU regulatory perimeter (MiCA) is an
  owner decision, not an engineering default.
```
**REPLACE WITH:**
```
- **No token, no mainnet, no custody.** The Genesis phase deliberately launches
  none of these. Any monetary asset and its EU regulatory perimeter (**MiCA**,
  Regulation (EU) 2023/1114) is an owner decision, not an engineering default;
  **the classification is per-unit**, and being a specification does not place
  units built on it outside ART/EMT/other (UVO-0011 §2.7; the MiCA EUR-Lex text was
  not fetched, so no article number is quoted).
```

## 7.3 What is demonstrated — **VERIFIED**

**CURRENT:**
```
- the codec produces one canonical encoding and refuses non-canonical input;
```
**REPLACE WITH:**
```
- the codec produces one canonical byte string per value (RFC 8949 §4.2.1 plus
  UVO's own §4.2.2 choices, UVO-0002 §4.7) and refuses non-canonical input;
```

---

# 8. `docs/glossary.md`

Fixes the "§4.2.1 = the one byte string" overstatement.

## 8.1 Canonical encoding entry — **VERIFIED**

**CURRENT:**
```
**Canonical encoding** (`uvo-format`) — the one byte string a value maps to under
deterministic CBOR (RFC 8949 §4.2.1). A decoder refuses anything that is not
already canonical.
```
**REPLACE WITH:**
```
**Canonical encoding** (`uvo-format`) — the one byte string a value maps to under
UVO's deterministic CBOR profile: the core requirements of RFC 8949 §4.2.1
**plus** UVO's own explicit answer to every RFC 8949 §4.2.2 choice (UVO-0002
§4.7). RFC 8949 §4.2.1 alone does **not** yield one byte string — §4.1 leaves the
enforcement to the protocol and UVO adds it — so a decoder refuses anything that
is not already canonical. This "one byte string" holds **only inside UVO's CBOR**;
a UVO surface expressed through the W3C VC/JSON-LD path canonicalises with
**RDFC-1.0** (`https://www.w3.org/TR/rdf-canon/`) instead.
```

---

# 9. Done-means mapping — 5 must-cites

| Must-cite (F §(a)) | Placed in | Where, exactly |
|---|---|---|
| **RFC 8949 §4.2.1 + §4.2.2** (+§4.2.3/§4.1/§5.4/§5.6.1/§10) | `spec/value/binary.md` | header row (1.1), §1 (1.2), new §4.7–§4.11 (1.3), §12 (1.4); also `glossary.md` (8.1), `related-work.md` (6.1) |
| **NIST FIPS 204** (+errata) | `spec/identity/hide-profile.md` | §3.3 table, §3.5, References (2.2); also `limitations.md` (7.1) |
| **W3C VC 2.0** (+§5.9) | `spec/identity/mandates.md` | §8.1, References (3.2); also `related-work.md` (6.2) |
| **W3C RDFC-1.0** | `spec/identity/mandates.md` | §8.1, References (3.2); also `binary.md` §4.7–§4.11 framing, `glossary.md` (8.1), `related-work.md` (6.1/6.2) |
| **Regulation (EU) 2023/1114 (MiCA)** + ESMA | `spec/economy/monetary-models.md` | §2.7, References (5.2); also `limitations.md` (7.2) |

Close runners-up also placed: SP 800-227, RFC 10024 + RFC 9954, X-Wing (all
`hide-profile.md` §3.3–§3.4/References); ISO 20022 (`settlement.md` §11); AP2 /
x402 / ERC-4337 (`mandates.md` §8.2, `related-work.md`); CDDL RFC 8610 + expired
CDE draft (`binary.md` §4.10/§4.11).

# 10. Done-means mapping — the four F §(b) contradictions

| Contradiction | Exact fix |
|---|---|
| **(b)#1** "§4.2.1 alone = one byte string" | `binary.md` §1 (1.2) + new §4.7 (1.3); `glossary.md` (8.1); `related-work.md` (6.1) — all now say §4.2.1 **+ UVO's §4.2.2 choices**, and §4.1 leaves enforcement to the protocol |
| **(b)#2** "one canonical encoding everywhere" | `mandates.md` §8.1 (3.1); `binary.md` §4.11/glossary; `related-work.md` (6.1/6.2) — scoped to **UVO's CBOR only**, RDFC-1.0 named for the VC/JSON-LD path |
| **(b)#3** "our signature suite is a standard" | `hide-profile.md` §3.3 (2.1) + References (2.2); `related-work.md` (6.3); `limitations.md` (7.1) — states the Ed25519+ML-DSA **signature combiner is HIDE/UVO's own, not standardised** |
| **(b)#4** "a spec is outside MiCA" | `monetary-models.md` §2.7 (5.1) + References (5.2); `limitations.md` (7.2) — classification is **per-unit**, no pre-classification, no article number quoted |

# 11. Fix plan / apply order

1. `binary.md` — apply 1.1, 1.2, 1.3, 1.4 (highest-value: 4 of the 5 must-cites
   land here). Then bump `spec/registry.json` if it carries a per-doc hash.
2. `hide-profile.md` — apply 2.1, 2.2.
3. `mandates.md` — apply 3.1, 3.2.
4. `monetary-models.md` — apply 5.1, 5.2.
5. `settlement.md` — apply 4.1, 4.2.
6. `related-work.md` — apply 6.1, 6.2, 6.3.
7. `limitations.md` — apply 7.1, 7.2, 7.3.
8. `glossary.md` — apply 8.1.
9. Run the verifying commands after applying: `cargo test --workspace`,
   `node conformance/harness/run.mjs --require-complete`,
   `node E:\gh\standard\bin\codwen.mjs check --root .` (doc/spec lint). These
   edits are prose-only, so no vector/registry change is expected — but confirm no
   doc-facet check flags the new external URLs.

**Not done here (stated as facts):**
- No **CNSA 2.0** citation (source URL 404s — re-fetch before citing).
- No **MiCA article number** (EUR-Lex not fetched — read the text first).
- No edit to `spec/registry.json`, `docs/invariants-status.md` or any non-target
  file, per the one-output-file constraint.
