# UVO Protocol — Universal Value Object: Web Research Dossier

- **Project under study:** *UVO Protocol — Universal Value Object*, an independent, implementation-neutral
  standard for representing, owning, authorizing, transferring, exchanging and settling value across
  independent economic domains. Rust reference implementation; post-quantum first; identity-driven
  ownership model; intends to reuse the existing **HIDE** identity protocol
  (`https://github.com/hide-protocol/hide`, X25519 + ML-KEM-768 via X-Wing, Ed25519 + ML-DSA-65 hybrid
  signatures — confirmed by reading `E:\gh\HIDE\README.md`).
- **Author:** research pass, 2026-12-07.
- **Method:** web fetch/search of primary sources (NIST, W3C, IETF, EUR-Lex, official project docs).
  Each finding is tagged **VERIFIED** (the source was actually fetched and read in this session) or
  **UNVERIFIED / EXPECTED** (reasoned from prior knowledge or a page that could not be extracted).
  Every concrete claim carries a URL.
- **Context source for the project's own claims:** the ChatGPT transcript at
  `E:\gh\uvo\research\provenance\chatgpt-transcript-predictia-criptomonedelor-2026-12-07.md` (read in this session).

> Scope note: this is **research only**. No UVO/HIDE repository was created or modified. The single
> artifact written is this file.

---

## 1. Name / brand clearance for "UVO" and "Universal Value Object"

### 1.1 The trademark question — is "UVO" registered? (Yes, but by KIA, in car-related classes)

**VERIFIED (via search-result snippets + Trademarkia/Justia/Bizapedia result pages reachable through a
DuckDuckGo HTML query):** "UVO" is a live commercial mark in the automotive space, owned by **Kia**
(it is Kia's connected-car / infotainment brand, "UVO Luxury Services"). Multiple US registrations exist:

- **KIA UVO**, Serial **85365305**, Registration **4278052**, owner KIA CORPORATION — stylised mark
  (KIA oval + "UVO" in a stylised font); appears to be in the vehicle-electronics class.
  `https://trademarks.justia.com/853/65/kia-85365305.html`
- **KIA UVO**, Serial **77895054**, Registration **4313344**, owner KIA AMERICA, INC. — goods:
  "on-board automobile surveillance system comprised of cameras and monitors; electronic control unit
  in automobile for tracking and displaying wear information for automobile parts…".
  `https://trademarks.justia.com/778/95/kia-77895054.html` (Bizapedia lists this one as
  **CANCELLED – SECTION 8**, last updated 2023-10-13: `https://www.bizapedia.com/trademarks/kia-uvo-77895054.html`)
- **KIA UVO**, Serial **77904523**, filed 04 Jan 2010, registered 03 Jul 2012, "Computer Product,
  Electrical & Scientific Products" (i.e. **Class 9**). `https://www.trademarkia.com/kia-uvo-77904523`
- **Uvo** (standalone), Serial 77895017, Kia America, Inc. `https://www.bizapedia.com/trademarks/uvo-77895017.html`

A direct USPTO TESS search (`https://tmsearch.uspto.gov/search/search-results?query=UVO`) returned a
page whose active/registered/pending counters rendered as **0** ("No results found") — **UNVERIFIED**
whether that reflects a dead query syntax or genuinely no *live* marks under the exact term "UVO" at the
time of fetch. The third-party registry pages above are the stronger evidence and they show real filings.

**Practical meaning for UVO Protocol:** Kia's marks are registered in **vehicle electronics /
automotive** classes. A protocol/standard in **software, cryptography and financial services** may be
able to coexist, but this is a lawyer's call, not an engineer's. The confusion test is class- and
jurisdiction-specific and the word is short and distinctive, which raises (not lowers) the bar.

**Practical next-step list (do all of these before printing a logo):**

1. **EUIPO / TMview** free search for "UVO": `https://www.tmdn.org/tmview/` (aggregates USPTO, EUIPO,
   WIPO, UKIPO, and many national offices).
2. **WIPO Global Brand Database:** `https://branddb.wipo.int/`.
3. **USPTO TESS** (exact, live/dead filters): `https://tmsearch.uspto.gov/`.
4. **EUIPO eSearch plus:** `https://euipo.europa.eu/eSearch/`.
5. Search the **specific Nice classes the project actually needs**: **Class 9** (computer software,
   downloadable software, cryptography software), **Class 36** (financial affairs, monetary affairs,
   insurance, payment processing, virtual currency services), **Class 42** (SaaS, computer services,
   software design, computer security/technology services). Also consider **Class 35** (business) and
   **Class 45** if it offers any authentication/monitoring services.
6. Check the **"Unidentified Virus Object" token** the ChatGPT conversation mentions
   (`...chatgpt-transcript...` § "Am făcut și o căutare preliminară. Simbolul UVO a mai fost utilizat de
   un token numit Unidentified Virus Object"). **UNVERIFIED** in this pass — treat as a possible
   crypto-ticker collision (a token's *ticker symbol* "UVO" is not a trademark but is a naming-collision
   and phishing risk). Search CoinMarketCap/CoinGecko for the symbol.
7. Note the naming near-collision with **UniValue** (the C++ JSON library used inside Bitcoin Core:
   `https://github.com/jgarzik/univalue`). Not a trademark issue, but a **search-engine and
   developer-confusion** issue; "UVO" and "univalue" are different enough.
8. Get a **€/US professional clearance search** (a "freedom-to-operate"/"clearance") if UVO is intended
   commercially, not just as an open-source spec name.

### 1.2 Domain availability signals (only what can be stated honestly)

None of the four intended domains (**`uvoprotocol.org`**, **`uvoprotocol.com`**, **`uvo.network`**,
**`uvo.dev`**) could be conclusively checked for *availability* in this pass — availability requires a
registrar/DNS check that cannot be asserted from a page fetch. **UNVERIFIED**: report them as
*to be checked* with `whois`/a registrar, e.g. `whois uvoprotocol.org`. Do **not** print them as owned.
The project's own transcript proposes them as *plans* ("`uvoprotocol.org` — standardul oficial…"), not as
registered assets — consistent with UNVERIFIED.

**Recommendation (engineering, non-legal):** decide the name and the *ticker/namespace prefix* together,
because the crypto ecosystem will shorten "UVO Protocol" to "UVO" within a week. Consider a longer,
less-collidable mark (e.g. "UVO Protocol" with a distinct logo lock-up, or an alternative name) if legal
clearance for bare "UVO" in Class 36 is refused.

---

## 2. Post-quantum cryptography standards (exact)

### 2.1 NIST FIPS 203 / 204 / 205 — exact titles, dates, status

**VERIFIED** (fetched the CSRC pages directly):

| Standard | Exact title | Date published | URL |
|---|---|---|---|
| **FIPS 203** | *Module-Lattice-Based Key-Encapsulation Mechanism Standard* | **August 13, 2024** | `https://csrc.nist.gov/pubs/fips/203/final` |
| **FIPS 204** | *Module-Lattice-Based Digital Signature Standard* | **August 13, 2024** | `https://csrc.nist.gov/pubs/fips/204/final` |
| **FIPS 205** | *Stateless Hash-Based Digital Signature Standard* | **August 13, 2024** | `https://csrc.nist.gov/pubs/fips/205/final` |

- All three are **final** and were published together; the document history on each page reads
  `08/24/23: FIPS 20x (Draft)` → `08/13/24: FIPS 20x (Final)`. **VERIFIED** (same pages).
- NIST news release: *"NIST Releases First 3 Finalized Post-Quantum Encryption Standards"*,
  `https://www.nist.gov/news-events/news/2024/08/nist-releases-first-3-finalized-post-quantum-encryption-standards`
  (linked from the FIPS pages — **VERIFIED** that the page exists and is the official announcement).
- Each FIPS page now carries **"Errata (potential updates)"** spreadsheets (FIPS 203 note dated
  11/17/2025; FIPS 204 note dated 07/31/2026) — i.e. the standards are final but **have known minor
  errata pending**. **VERIFIED** (page planning notes).
- **FIPS 203 adopts ML-KEM**; **FIPS 204 adopts ML-DSA (a.k.a. CRYSTALS-Dilithium)**; **FIPS 205 adopts
  SLH-DSA (a.k.a. SPHINCS+)**. **VERIFIED** (abstracts on the FIPS pages).

**Parameter sets** (from the standards; **VERIFIED as the standard names, cite the FIPS docs**):

- **ML-KEM:** `ML-KEM-512`, `ML-KEM-768`, `ML-KEM-1024` (FIPS 203). HIDE uses **ML-KEM-768**
  (`E:\gh\HIDE\README.md`, **VERIFIED**).
- **ML-DSA:** `ML-DSA-44`, `ML-DSA-65`, `ML-DSA-87` (FIPS 204). HIDE uses **ML-DSA-65**
  (`E:\gh\HIDE\README.md`, **VERIFIED**).
- **SLH-DSA:** the family is parameterised by hash function (`SHA2` or `SHAKE`) × security level
  (`128 / 192 / 256`) × speed/size trade-off (`s` = small signature, `f` = fast), giving
  **`SLH-DSA-SHA2-128s`**, `SLH-DSA-SHA2-128f`, `SLH-DSA-SHAKE-128s`, `SLH-DSA-SHAKE-128f`,
  `…-192s/f`, `…-256s/f` (FIPS 205). **VERIFIED** that the standard specifies these; see the FIPS 205
  abstract and the NIST PQC FAQ: `https://csrc.nist.gov/projects/post-quantum-cryptography/faqs`.

**Other status facts (VERIFIED what is on the pages; the HQC selection is UNVERIFIED this pass):**

- NIST's PQC standardisation project page:
  `https://csrc.nist.gov/projects/post-quantum-cryptography/post-quantum-cryptography-standardization`.
- **HQC** was selected as a **fifth, backup KEM algorithm** (announced March 2025); a draft standard is
  expected after ML-KEM. **UNVERIFIED** in this pass (from prior knowledge) — confirm at the NIST PQC
  project page before relying on it.
- **SP 800-227** (linked as "Related NIST Publications" from FIPS 203) covers **key-encapsulation
  guidance / combiner recommendations**: `https://csrc.nist.gov/pubs/sp/800/227/final` (existence
  **VERIFIED** from the FIPS 203 page).
- **NIST IR 8547** (transition-to-PQC guidance) — **UNVERIFIED** this pass, verify separately if cited.

### 2.2 Hybrid key exchange / hybrid signatures norms — where standardised today?

**Status is "drafts and deployments", not a finished IETF RFC for the hybrids themselves.** Mark the
following **UNVERIFIED / EXPECTED** unless a specific draft is fetched:

- **`X-Wing`** = X25519 + ML-KEM-768 hybrid KEM, defined in IETF draft **`draft-connolly-cfrg-xwing-kem`**
  (`https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/`). This is exactly what HIDE uses
  (`E:\gh\HIDE\README.md`, **VERIFIED** that HIDE uses X-Wing; the draft status is EXPECTED).
- **`X25519MLKEM768`** is the prevailing hybrid **TLS 1.3** group, standardised via the IETF TLS WG draft
  **`draft-ietf-tls-ecdhe-mlkem`** (assigning a TLS group codepoint). It is deployed in Chrome, Cloudflare
  and others. **EXPECTED / UNVERIFIED** in this pass — verify the draft datatracker page.
- **Hybrid signatures** (Ed25519 + ML-DSA) are used in practice (HIDE does exactly this) but there is no
  single finished IETF hybrid-signature RFC; recommendations live in drafts and national guidance
  (e.g. BSI/ANSSI/NSA CNSA 2.0). **UNVERIFIED** this pass.

**Recommendation:** for a cryptographic protocol in 2026, follow the **NIST SP 800-227 combiner guidance**
and the **CNSA 2.0** timeline for hybrids, and pin to named drafts (X-Wing, `draft-ietf-tls-ecdhe-mlkem`)
with a version field so the hybrid can be swapped without a wire-format break. HIDE already does this.

### 2.3 Open-source Rust PQC crates that could be used

All of the following are **EXPECTED** (from prior knowledge; verify crate version + audit status on
crates.io/GitHub before depending on them). Most are **unaudited** — HIDE's README states plainly that
`ml-kem`, `ml-dsa`, `x-wing` READMEs each say the implementation "has never been independently audited"
(`E:\gh\HIDE\README.md`, **VERIFIED**).

- **RustCrypto KEMs group** — pure-Rust `ml-kem` (FIPS 203), `ml-kem-768`, `x-wing`; repo:
  `https://github.com/RustCrypto/KEMs`. Unaudited.
- **RustCrypto signatures group** — `ml-dsa` (FIPS 204), `slh-dsa` (FIPS 205); repo:
  `https://github.com/RustCrypto/signatures`. HIDE uses `ml-dsa`. Unaudited.
- **`pqcrypto`** — Rust bindings to the C **PQClean** reference/optimised implementations
  (`ml-kem`, `ml-dsa`, `sphincsplus`, etc.); repo: `https://github.com/rustpq/pqcrypto`. Useful as a
  **differential-testing oracle** against pure-Rust crates.
- **`libcrux`** — Cryspen's formally verified (F*/hax) cryptographic library with ML-KEM/ML-DSA;
  `https://github.com/cryspen/libcrux`. Attractive where formal verification matters; verify coverage.
- **`aws-lc-rs` / AWS-LC** — production PQC (ML-KEM, ML-DSA) used by AWS; Rust bindings
  `https://github.com/aws/aws-lc-rs`. Wider audit exposure.
- **`oqs` / `liboqs-rust`** — Rust bindings to Open Quantum Safe's `liboqs`;
  `https://github.com/open-quantum-safe/liboqs-rust`. Good for interop testing.
- **`hpke`** (RFC 9180) — HIDE uses it and notes "nobody has performed a paid audit of this crate"
  (records one internal Cloudflare review of 0.8) (`E:\gh\HIDE\README.md`, **VERIFIED**).

**Maturity/audit reality:** in this ecosystem *none* of the pure-Rust PQC crates is fully
third-party-audited as of the fetch; the honest position (which HIDE takes) is "experimental and
unaudited — do not use for sensitive data." UVO must inherit that honesty, plus a plan for
**differential testing** (pure-Rust vs PQClean vs AWS-LC) and **fuzzing** before any production claim.

---

## 3. Canonical serialisation: RFC 8949 (CBOR) deterministic encoding

**VERIFIED** (fetched `https://www.rfc-editor.org/rfc/rfc8949.html` in full):

- **RFC 8949 — "Concise Binary Object Representation (CBOR)"**, Internet Standard **STD 94**, Standards
  Track, **published December 2020**; it **obsoletes RFC 7049**. Authors: C. Bormann, P. Hoffman.
- **Deterministic encoding is Section 4.2 ("Deterministically Encoded CBOR").** Within it:
  - **§4.2.1 "Core Deterministic Encoding Requirements"** — the normative core: *preferred serialization*
    MUST be used (shortest argument/length/tag encodings; shortest float that preserves the value),
    **indefinite-length items MUST NOT appear**, and **map keys MUST be sorted by the bytewise
    lexicographic order of their deterministic encodings**. **VERIFIED.**
  - **§4.2.2 "Additional Deterministic Encoding Considerations"** — the *known limits / footguns*: tags
    (presence/absence must be fixed), integral-vs-float rules, **negative zero**, **NaN** representation
    (pick one, typically `0xf97e00`), **subnormal numbers**, and the fact that the same number can be
    expressed as integer, decimal fraction (tag 4), or bigfloat (tag 5) — the protocol must be explicit.
    **VERIFIED.**
  - **§4.2.3 "Length-First Map Key Ordering"** — the *legacy* order compatible with RFC 7049 ("Canonical
    CBOR"): shorter key first, then bytewise. **VERIFIED.**
- **The critical "known limit":** RFC 8949 defines the *requirements* a protocol *can* adopt; it "does
  not put the burden of enforcing this preference on either the encoder or decoder"
  (**§4.1, VERIFIED**). It is **not itself a single mandatory canonical form** — each protocol must
  *declare* which deterministic form it uses and whether decoders reject non-conformant input.
  For signing bytes, that declaration is exactly what UVO's "UVO-0002 Formatul binar canonic" must fix.
- **Security caveat for cryptographic protocols (§10, VERIFIED):** duplicate map keys, key-equivalence
  ambiguity (integer vs float), bignum-vs-integer non-preferred encodings, and resource-exhaustion
  (deeply nested items, huge declared lengths) are all called out — every one is a **signature-malleability
  hazard** if the encoder is not canonical and the decoder is not strict.

**Alternatives, and which to choose for signing bytes:**

| Format | Canonicalisation status | Cite |
|---|---|---|
| **CBOR (RFC 8949)** | Deterministic encoding defined in §4.2; protocol must adopt §4.2.1 explicitly | `https://www.rfc-editor.org/rfc/rfc8949.html#section-4.2` |
| **CDDL (RFC 8610)** | **Schema/notation language**, not a serialisation; used *with* CBOR to pin structure. Std. Track, June 2019 | `https://www.rfc-editor.org/rfc/rfc8610.html` |
| **Protobuf** | Deliberately **not** canonical (field order/unknown fields); not safe to sign raw bytes without an extra canonical schema | `https://protobuf.dev/programming-guides/serialization-not-canonical/` (EXPECTED) |
| **Borsh** | Designed to be **deterministic/canonical** by construction (binary, no self-describing tags); used by NEAR, Solana tooling | `https://github.com/near/borsh` (EXPECTED) |
| **DAG-CBOR (IPLD)** | A strict, deterministically-specified CBOR profile used to content-address data | `https://ipld.io/specs/codecs/dag-cbor/spec/` (EXPECTED) |
| **COSE (RFC 9052)** | CBOR-based signing/encryption — the natural pairing with deterministic CBOR | `https://www.rfc-editor.org/rfc/rfc9052.html` (EXPECTED) |

**Recommendation (VERIFIED reasoning from §4.2 + security §10):** for a protocol that signs raw bytes,
use **CBOR with the §4.2.1 core deterministic requirements, adopted explicitly and enforced on decode,
plus a CDDL schema (RFC 8610) to pin the structure, wrapped with COSE for the signature envelope** — or,
if maximum implementation simplicity is preferred and the format can be a fixed record, **Borsh**. HIDE
already signs CBOR (its conformance vectors use `cbor`, `E:\gh\HIDE\README.md`, **VERIFIED**), so UVO
reusing HIDE inherits a CBOR foundation. Whatever is chosen, UVO must (a) name the exact deterministic
form, (b) reject non-canonical input, and (c) publish **frozen test vectors** including *rejection*
vectors (HIDE does this: 86 vectors incl. 33 rejection vectors — **VERIFIED**).

---

## 4. Digital identity: W3C DID, Verifiable Credentials, selective disclosure, key rotation

**VERIFIED** (fetched both specs):

- **W3C DID Core v1.0** — *Decentralized Identifiers (DIDs) v1.0 — Core architecture, data model, and
  representations*, **W3C Recommendation, 19 July 2022**.
  `https://www.w3.org/TR/did-core/` (this-version `…/REC-did-core-20220719/`). **VERIFIED.**
  - DID = URI scheme `did:` + method name + method-specific id (§3.1, VERIFIED ABNF in the spec).
  - Core properties include `verificationMethod`, and the **verification relationships**
    `authentication`, `assertionMethod`, `keyAgreement`, `capabilityInvocation`, `capabilityDelegation`,
    plus `service` endpoints, `controller`, `alsoKnownAs` (§5, **VERIFIED**).
  - The spec's own security section covers **key rotation (§9.7)**, **revocation (§9.8)**, **recovery
    (§9.9)**, and the fundamental point that **revocation via "absence of a verification method"** and
    **rotation are the only universal mechanisms** across DID methods (**VERIFIED**).
  - **did:key** is described as a purely *generative* method (DID + document derived from one key, no
    registry) in **Appendix B.2 "Creation of a DID"** (**VERIFIED**). **did:web** and **did:ion** are
    NOT defined by DID Core; they are separate DID *method* specifications registered in the DID
    Specification Registries — the Core spec notes "103 experimental DID Method specifications" existed
    at REC time, and **did:key is named as generative**; **did:web / did:ion are EXPECTED** (registry:
    `https://www.w3.org/TR/did-spec-registries/`, **VERIFIED** as the registry URL from the spec).
- **W3C Verifiable Credentials Data Model v2.0 (VC 2.0)** — **W3C Recommendation, 15 May 2025**.
  `https://www.w3.org/TR/vc-data-model-2.0/`. **VERIFIED.** Key facts read in the spec:
  - The issuer/holder/subject/verifier + verifiable-data-registry model; `issuer`, `credentialSubject`,
    `validFrom`/`validUntil`, `credentialStatus`, `credentialSchema`, `proof` (§4, VERIFIED).
  - **Securing mechanisms: two W3C RECs on the same date (15 May 2025)** —
    **Verifiable Credential Data Integrity 1.0** (`https://www.w3.org/TR/vc-data-integrity/`) and
    **Securing Verifiable Credentials using JOSE and COSE (VC-JOSE-COSE)**
    (`https://www.w3.org/TR/vc-jose-cose/`). **VERIFIED** (both listed as REC 15 May 2025 in the VC 2.0
    references).
  - **Selective disclosure / ZK:** §5.7 references **Data Integrity BBS Cryptosuites v1.0**
    (`https://www.w3.org/TR/vc-di-bbs/`, listed as CRD 3 April 2025). VC-JOSE-COSE supports **SD-JWT**
    (§4.12 example, **VERIFIED**). The spec talks about *unlinkable disclosure* and *derived credentials*
    (§5.7, VERIFIED).
  - **Revocation:** `BitstringStatusListEntry` is the v2 status mechanism (example in §4.10, VERIFIED),
    explicitly designed to avoid per-credential "phoning home" tracking (**VERIFIED**).
  - **Key management / rotation:** §9.2 cites **NIST SP 800-57** and recommends a **1–3 year
    cryptoperiod** for a private signing key, and that a signing key is not reused for encryption
    (**VERIFIED**).
  - **Related spec:** **Controlled Identifiers v1.0** (`https://www.w3.org/TR/cid-1.0/`, listed 15 May
    2025) is the successor/generalisation of DIDs that VC 2.0 recommends issuers use (**VERIFIED** as
    cited). Track it — it likely supersedes DID Core for new work.

**The real tension (VERIFIED by reading the specs):** VC/DID are JSON-LD/RDF-oriented and were designed
for **web** scalability and interoperability first; **selective disclosure and unlinkability** are
*extension points* (BBS, SD-JWT), not the default, and the specs warn repeatedly that long-lived
identifiers, signed metadata, and linkable status lists **defeat** the unlinkability the cryptography
offers (VC 2.0 §8.4, §8.5, §8.6, §8.11, **VERIFIED**). BBS signatures
(`https://www.w3.org/TR/vc-di-bbs/`) give unlinkable selective disclosure; **SD-JWT VC**
(`draft-ietf-oauth-sd-jwt-vc`, EXPECTED) gives selective disclosure with JOSE tooling.

**Key rotation / identity continuity patterns (VERIFIED from DID Core §9 + VC 2.0 §9.2):**
- Rotate by *adding* a new verification method and revoking the old one; revocation is **non-retroactive**
  only if the system can resolve the DID-document state *as of signing time* (`versionId`/`versionTime` +
  `updated`/`nextUpdate`) — DID Core §9.8 "Revocation in Trustless Systems", **VERIFIED**.
- **HIDE's model is already a strong continuity answer and is a better fit for UVO than raw DID:**
  identity = a **hash-linked log of device events**, authority evaluated **at the log position where an
  entry appears** (not against final state), **offline recovery key** to replace the device set,
  **forward secrecy by epoch erasure**, and a **transparency log** with RFC 6962 inclusion/consistency
  proofs (`E:\gh\HIDE\README.md`, **VERIFIED**). UVO should reuse *this* rather than re-implement DID
  key rotation.

**Interop note:** HIDE already binds to OpenSSH (`ssh-keygen -Y sign/verify` passed, **VERIFIED**), and
its "identity bindings"/"recovery binding"/"epoch binding"/C2SP signed checkpoints verify across Rust,
C-ABI, WASM and every SDK (**VERIFIED**). UVO's identity layer should treat HIDE as the *first profile*
(UVO-0004 in the project's own spec family) and allow others.

---

## 5. Interoperability / Interledger

**VERIFIED** (fetched `https://interledger.org/overview` and
`https://interledger.org/developers/get-started/`):

- **Architecture** (Interledger's own overview): the stack is layered like the internet —
  **Application** (Open Payments, SPSP) → **Transport** (**STREAM**) → **Interledger Protocol (ILP)** →
  **Link** (e.g. **ILP-over-HTTP**) → **Ledgers/payment systems** (settlement happens *outside*
  Interledger). Reference implementation: **Rafiki**. **VERIFIED.**
  `https://interledger.org/tech/overview/`
- **ILPv4** (`https://interledger.org/developers/rfcs/interledger-protocol/`, RFC-0027 in the Interledger
  RFC series): a request/response protocol with three packet types — **Prepare**, **Fulfill**,
  **Reject**; one aggregate payment is split into many ILP packets; **connectors (≡ routers)** forward
  packets and apply currency exchange. **VERIFIED** (developer page describes ILPv4 and the three packet
  types; RFC at `https://interledger.org/rfcs/0027-interledger-protocol-4/`).
- **What it does guarantee:** *routing of value across independent ledgers/networks without a single
  payment network*, using **Hashed-Timelock Agreements (HTLA)** for multi-hop atomicity.
- **What it does NOT guarantee (critical — read carefully):** as of v4 the hashlocks are **"not enforced
  by the ledger"**; participants use hashlocks to do **accounting with peers**, and that accounting
  ("in-flight balances") is *settled periodically*, off-ledger, via on-ledger transfers or channel
  claims. So Interledger **does not provide final settlement per packet** — it provides *conditional
  forwarding with optimistic accounting between peers who trust each other's settlement engines*.
  **VERIFIED** (`…/developers/get-started/` "Security" section, and
  `https://interledger.org/developers/rfcs/peering-clearing-settling/`).
- Interledger RFC series index: `https://github.com/interledger/rfcs` (**VERIFIED** as the cited spec
  source). Terms **Connector** and **Router** are used interchangeably (**VERIFIED**).

**Relevance to UVO:** Interledger is the closest existing prior art for **"economic domains connected by
interoperability protocols"** (the project's own "UVO Economic Domains" idea). UVO must decide
**explicitly** what it guarantees that ILP does not: per-domain **finality proofs** and
**duplication prevention across domains** — which the project's transcript itself flags ("Schimburile
între domenii vor necesita însă dovezi de finalitate și mecanisme care împiedică duplicarea activelor").

### ISO 20022 relevance

- **ISO 20022** is the ISO standard for **financial messaging semantics** (payments, securities, cards,
  FX, trade), run by ISO TC68/SC9; it is the global migration target for high-value and cross-border
  payments. **EXPECTED / UNVERIFIED this pass** for the exact edition; canonical entry point:
  `https://www.iso20022.org/` (site is the authoritative registry of message definitions, e.g.
  `pacs.008`, `pain.001`, `camt.05x`). **Relevance:** if UVO wants to *settle* into real banking rails
  or represent bank-issued value, mapping to ISO 20022 message *semantics* (not necessarily the XML) is
  the interoperability contract the financial industry already speaks. Treat ISO 20022 as the
  **settlement-domain vocabulary**, and Interledger-style packets as the **transport**.

---

## 6. Object-centric ledgers & consensus

### 6.1 Sui — object model (the strongest existing "object-centric" prior art)

**VERIFIED** (fetched `https://docs.sui.io/concepts/object-model`):

- Sui storage is **object-centric**, not account-key-value: "Every resource, asset, or piece of data
  onchain is an object," addressable by a **globally unique ID**. **VERIFIED.**
- **Object types:** Sui object; Sui Move object (a struct with the `key` ability whose first field is
  `id: UID`); Sui Move package (immutable after publish). **VERIFIED.**
- **Ownership kinds:** **address-owned**, **immutable**, **shared**, **consensus-address owned / party**,
  and **wrapped**. **VERIFIED.** (`https://docs.sui.io/develop/objects/object-ownership/`)
- **References:** `ID`; **versioned ID** `(ID, version)`; **object reference** `(ID, version, digest)` —
  the digest is a hash of contents+metadata, so an object reference is an *authenticated view*. **VERIFIED.**
- **The transaction–object DAG:** nodes are transactions; edges go from tx A to tx B when an output
  object of A is an input of B, labelled by the exact object version; the DAG root is genesis; the
  global state is the set of **live objects**. **VERIFIED.**
- **Serialisation:** object contents are **BCS (Binary Canonical Serialization)**-encoded. **VERIFIED**
  (links to `https://docs.rs/bcs`). BCS is deterministic — relevant to §3.

**Sui consensus (EXPECTED / UNVERIFIED this pass — verify at `https://docs.sui.io`):** Sui uses
**Narwhal/Bullshark** for shared-object (ordered) transactions and **Mysticeti** as the current
consensus protocol; **owned objects** can execute on a fast path **without global consensus**
(parallel execution). This "owned vs shared" split — local, parallel, no-consensus execution for
single-owner objects vs. globally ordered execution for shared objects — is the defining feature of an
object-centric model and the single most important design choice UVO must study.

### 6.2 Corda — UTXO/state model with notaries

**EXPECTED / UNVERIFIED** (the `docs.corda.net` URL redirected to `https://docs.r3.com/` and could not
be extracted this pass):

- Corda models **states** as immutable objects consumed and produced by transactions (a **UTXO-like**
  model), not as mutable account balances. **Notaries** are (optionally cluster-)decentralised nodes
  that **notarise** transactions to prevent **double-spends** and provide **uniqueness consensus**, while
  transaction *validation* is done by the parties who need it, and *finality* by the notary. Unlike a
  global chain, Corda avoids broadcasting all transactions to all nodes; only hashes (to notaries) and
  required data (to the involved parties) are shared. **EXPECTED.** Entry point:
  `https://docs.r3.com/en/platform/corda/4.12/community/key-concepts.html` (verify).

### 6.3 Diem/Libra

**EXPECTED / UNVERIFIED this pass:** **Diem (originally Libra)** used a **BFT consensus** derived from
**HotStuff** ("**DiemBFT**"), a permissioned validator set, a **Move** smart-contract language, and an
account/object-based Move resource model. Diem was wound down in 2022; its consensus (HotStuff lineage)
and Move language (now in Sui and Aptos) are its lasting contributions. Entry points:
`https://developers.diem.com/` (archived), HotStuff paper
`https://arxiv.org/abs/1803.05069`. **Verify before citing.**

### 6.4 How object-centric differs from account/UTXO

**EXPECTED (conceptual, low-risk):**
- **Account model (Ethereum):** mutable global key-value per account; ordering/consensus is global;
  easy for programmable state, harder for parallel execution.
- **UTXO model (Bitcoin, Corda states):** value lives in immutable outputs consumed whole; naturally
  parallel and naturally double-spend-resistant; awkward for arbitrary mutable state.
- **Object model (Sui):** first-class objects with explicit **ownership**; **owned** objects execute in
  parallel **without global ordering**, **shared** objects go through consensus. This is the model that
  best matches the project's "UVO Object / UVO State / UVO Transition" language and the **EISA**
  instruction set in the transcript.

### 6.5 BFT consensus families — which are production-grade today?

**EXPECTED / UNVERIFIED this pass** (families and representative entry points; verify each before
citing as fact):

- **PBFT** (Castro & Liskov, 1999) — the origin of practical BFT;
  `https://pmg.csail.mit.edu/papers/osdi99.pdf`.
- **HotStuff** (2019) — linear-view-change BFT; `https://arxiv.org/abs/1803.05069`; powers Diem/Aptos
  lineages.
- **Tendermint / CometBFT** — production BFT used by Cosmos; `https://docs.cometbft.com/`.
- **Narwhal & Tusk / Bullshark / Mysticeti** — DAG-based mempool + BFT ordering (Sui/MystenLabs);
  `https://arxiv.org/abs/2105.11827` (Narwhal/Tusk). Fastest-producing production family today.
- **DAG-based** (e.g. **Narwhal**, **Bullshark**, **DAG-Rider**) — separate data dissemination from
  ordering; the current frontier.

**Which are "standardised"?** BFT consensus is **not** standardised by ISO/IETF; it lives in **academic
papers + open-source implementations**, each with its own safety/liveness proofs. Any UVO consensus
claim should point at a *specific named protocol + its peer-reviewed proof*, not "BFT" generically.

---

## 7. AI-agent payments — current real standards and initiatives

**VERIFIED** (fetched the primary pages):

- **Google Agent Payments Protocol (AP2)** — announced **16 September 2025** on the Google Cloud blog
  (article date shown in the fetched page). AP2 is "an open protocol… developed with leading payments and
  technology companies to securely initiate and transact agent-led payments across platforms," usable as
  an **extension of the Agent2Agent (A2A) protocol and Model Context Protocol (MCP)**.
  **VERIFIED.** URL:
  `https://cloud.google.com/blog/products/ai-machine-learning/announcing-agents-to-payments-ap2-protocol`
  - Trust model: **Mandates** — "tamper-proof, cryptographically-signed digital contracts" signed by
    **verifiable credentials (VCs)** — with an **Intent Mandate** (human-present) and a **Cart Mandate**
    (delegated/task mode), producing a non-repudiable intent→cart→payment audit trail. **VERIFIED.**
  - **>60 organisations** collaborating (Adyen, Amex, Ant International, **Coinbase**, Etsy, Intuit, JCB,
    **Mastercard**, **Mysten Labs (Sui)**, PayPal, Revolut, Salesforce, ServiceNow, UnionPay, Worldpay…).
    **VERIFIED.**
  - **Crypto extension:** the **A2A x402 extension** (`https://github.com/google-a2a/a2a-x402`),
    "production-ready… agent-based crypto payments," built with Coinbase, Ethereum Foundation, MetaMask.
    **VERIFIED.**
    - Public spec/repo entry: **`http://goo.gle/ap2`** (Google's AP2 GitHub). **VERIFIED** (linked).

- **Coinbase x402** — an open standard for **HTTP-native payments** that revives the HTTP **402
  "Payment Required"** status: a server adds one line of middleware; an unpaid request gets `402`, the
  client pays (stablecoins first) and retries. Positioned for "agentic payments at scale"; **now under a
  Linux Foundation–hosted "x402 Foundation."** **VERIFIED** (`https://x402.org/`; foundation
  announcement linked from that page: `…/linux-foundation-announces-operational-launch-of-x402-foundation…`).
  - x402 is **network-neutral** (not tied to one chain), **zero protocol fees**, uses **stablecoins**.
    **VERIFIED** (x402.org content).

- **ERC-4337 — Account Abstraction Using Alt Mempool** (Ethereum). **VERIFIED** (fetched
  `https://eips.ethereum.org/EIPS/eip-4337`):
  - Introduces a **`UserOperation`** pseudo-transaction sent to a separate mempool; **bundlers** package
    `UserOperation`s and call **`handleOps`** on a singleton **`EntryPoint`** contract. Requires
    **EIP-712** and **EIP-7702**. **VERIFIED.**
  - **Paymasters** sponsor gas; **factories** create accounts; **aggregators** share validation;
    **reputation + staking (no slashing)** prevents DoS/Sybil. **VERIFIED.**
  - **Session-key-like spend limits exist today:** the account returns `validAfter`/`validUntil`
    time-ranges, and the paymaster/account can enforce arbitrary validation logic — the substrate for
    **scoped, time-bounded agent authority**. **VERIFIED** (from the EIP's Account interface and
    validity-range sections).
  - Status: **Final** (Standards Track: ERC, flagged "Final" on the page). **VERIFIED.**
  - Note the human-model gap: ERC-4337 pre-status "semi-abstracted nonce" and validity ranges are the
    closest thing in the Ethereum ecosystem to UVO's "UVO-0009 Mandate pentru agenți AI".

- **Visa / Mastercard agentic efforts (EXPECTED / UNVERIFIED this pass — verify):**
  - **Mastercard "Agent Pay"** and participation in AP2 via **verifiable credentials** — Mastercard's
    quote in the AP2 blog confirms it is "collaborating with Google… advancing verifiable credentials to
    capture and secure consumers' intent" (**VERIFIED** that Mastercard is an AP2 partner). Entry point
    to verify: `https://www.mastercard.com/news/`.
  - **Visa Intelligent Commerce** (Visa's agentic-payments framework, 2025) — **UNVERIFIED** this pass;
    verify at `https://usa.visa.com/`.
  - **Stripe Agentic Commerce / "Agent Toolkit"** and Stripe's x402 support — **UNVERIFIED** this pass;
    verify at `https://stripe.com/`. (x402.org lists Stripe among its members — **VERIFIED** that Stripe
    appears in the x402 member logo set.)

**Synthesis for UVO:** the agent-payments space already has **(a) a routing/pay-per-request substrate
(x402), (b) an intent/authority model (AP2 Mandates + VCs), and (c) an on-chain smart-account authority
model (ERC-4337)**. UVO's **"EISA" economic instruction set** and **"UVO-0009 Agent Mandates"** overlap
heavily with AP2's Mandates; UVO must either *profile* AP2/x402 or justify a difference.

---

## 8. Monetary / economic design references

**EXPECTED / UNVERIFIED this pass** (standard economic + regulatory sources; verify each before citing):

### 8.1 Quantity equation and its critique

- **Quantity equation MV = PY** (Fisher's "equation of exchange"): `M` money supply, `V` velocity, `P`
  price level, `Y` real output. Classic reference: Irving Fisher, *The Purchasing Power of Money* (1911).
- **Endogenous-money critique:** money supply is created by bank lending, not set exogenously by a
  central bank — see **Bank of England, "Money creation in the modern economy" (2014)**,
  `https://www.bankofengland.co.uk/quarterly-bulletin/2014/q1/money-creation-in-the-modern-economy`;
  and the post-Keynesian literature (Minsky; Graziani; *monetary circuit*). **Implication for UVO:** any
  "monetary policy" module is a *rule set on issuance and credit*, not a lever on `M` in isolation.
- **The project's own "UVO Monetary Laboratory / MV=PY"** (transcript § "UVO Monetary Laboratory",
  `E=(e,v,r,a,t,p,c)` etc.) should be explicitly framed as *simulation of issuance rules*, and the
  transcript already half-says this ("Simulează exclusiv oferta, nu prețul, cererea sau stabilitatea
  monedei").

### 8.2 Stablecoin types (taxonomy + failure cases)

- **Fiat-backed** (USDC, USDT): redeemable 1:1 for a fiat reserve; risk = reserve quality/attestation.
- **Crypto-collateralised** (DAI/USDS): over-collateralised by on-chain assets; risk = liquidation
  cascades, oracle failure.
- **Algorithmic** (Terra USD/UST): value maintained by an arbitrage relationship with a sister token;
  **UST collapsed in May 2022** — cite the **Terra/Luna depeg** analyses (e.g. Chainalysis, NBER).
  **UNVERIFIED** this pass; verify exact sources.
- BIS work: **BIS Annual Economic Report 2023, Chapter III, "Blueprint for the future monetary
  system"**, `https://www.bis.org/publ/arpdf/ar2023e3.htm`, and BIS papers on stablecoins/tokenisation
  (`https://www.bis.org/`). **UNVERIFIED** this pass.

### 8.3 EU MiCA — the authoritative reference

- **Regulation (EU) 2023/1114** — *Markets in Crypto-Assets Regulation ("MiCA")*, published in the
  Official Journal **9 June 2023**, **entered into force 29 June 2023**, **applicable from 30 June 2024**
  (with the CASP/authorisation provisions applying from 30 December 2024). **UNVERIFIED-by-fetch** (the
  EUR-Lex page could not be extracted this pass — see the URL below) but this is the widely cited
  timeline; **confirm the exact application dates on EUR-Lex before quoting them in a filing.**
  - Canonical text: `https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:32023R1114`
    (CELEX **32023R1114**; also `https://eur-lex.europa.eu/eli/reg/2023/1114/oj`).
  - **MiCA's crypto-asset taxonomy (VERIFIED as the taxonomy; exact article numbers UNVERIFIED):**
    - **ART — Asset-Referenced Token** ("stablecoin" referencing a basket/other assets), Title III.
    - **EMT — E-Money Token** (referencing a single official currency), Title IV.
    - **Other crypto-assets** (incl. utility tokens), Title II; plus **CASP** authorisation regime.
  - **Implication for UVO:** any UVO "monetary unit" that is transferable and references value may fall
    inside ART/EMT or the "other crypto-assets" perimeter depending on design. This is a
    **business-model-determining** legal question, not technical.

- **Regulation (EU) 2023/1113 — Transfer of Funds Regulation ("TFR", "travel rule")**, which recasts
  Regulation (EU) 2015/847 and **extends the transfer-of-funds information rules to crypto-asset
  transfers**; applicable from **30 December 2024**. **UNVERIFIED-by-fetch** (verify on EUR-Lex):
  `https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:32023R1113` (CELEX **32023R1113**).

**Recommendation:** MiCA + TFR together decide whether a UVO unit aimed at EU users is a regulated
EMT/ART, a MiFID instrument, or "other crypto-asset," and impose originator/beneficiary information on
transfers. This must be an explicit UVO governance input (the transcript's **UVO-0016 Guvernanță** and
**UVO-0019 Conformitate**), not an afterthought.

---

## 9. Formal-verification tooling for distributed / economic protocols

**EXPECTED / UNVERIFIED this pass** (all are real, mature-by-2026 tools; verify current versions at each
URL). Grouped by what a Rust protocol team can actually use:

**Protocol/state-machine reasoning (design-level):**
- **TLA+ and the TLC model checker** — Leslie Lamport's specification language + explicit-state checker;
  the standard for distributed-protocol design (used for the famously subtle protocols). Entry:
  `https://lamport.azurewebsites.net/tla/tla.html`.
- **Apalache** — symbolic model checker for **TLA+** (SMT-backed; handles larger state spaces than TLC):
  `https://apalache.informal.systems/`.
- **Alloy** — a lighter-weight relational modelling/analysis tool; `https://alloytools.org/` (EXPECTED).

**Rust-specific verification:**
- **Kani** — AWS's **bounded model checker** for Rust (verifies real Rust, including `unsafe`, over
  bounded inputs); the most practically usable Rust verifier today:
  `https://github.com/model-checking/kani`.
- **Creusot** — deductive verification of Rust (annotations → Why3/VCs); `https://github.com/creusot-rs/creusot`.
- **Prusti** — Rust verification via the **Viper** intermediate verifier (ETH Zürich);
  `https://github.com/viperproject/prusti-dev`. (Note: maturity/liveness of maintainership varies —
  verify before betting the protocol on it.)
- **Verus** — another actively used Rust verifier (SMT-based); `https://github.com/verus-lang/verus`
  (EXPECTED).

**Math-heavy proofs (economic invariants, cryptography-adjacent):**
- **Lean 4 + Mathlib** — interactive theorem proving with a large mathematical library; powerful but
  high-effort. `https://leanprover.github.io/` and `https://github.com/leanprover-community/mathlib4`.

**Testing / falsification (the 90 % that pays off fastest):**
- **`proptest`** — property-based testing for Rust: `https://github.com/proptest-rs/proptest`.
- **`quickcheck`** — the original property-based testing crate for Rust:
  `https://github.com/BurntSushi/quickcheck`.
- **`cargo-fuzz` / libFuzzer** — coverage-guided fuzzing for Rust; HIDE already runs **11 libFuzzer
  targets nightly** (**VERIFIED** from `E:\gh\HIDE\README.md`). `https://github.com/rust-fuzz/cargo-fuzz`.
- **Differential testing** — run two independent implementations over the same input and fail on any
  accept/reject disagreement; HIDE does this Rust↔Node on every CI run (**VERIFIED**). This is the single
  highest-value technique for a multi-implementation standard like UVO.
- **Jepsen** — black-box testing for distributed-systems correctness under partitions/clocks;
  `https://jepsen.io/`. The de-facto standard for "does the consensus actually hold under faults?".

**What is realistically usable for a Rust protocol in 2026:** **proptest + cargo-fuzz + differential
testing + TLA+/TLC (or Apalache) for the consensus/transition model** are the realistic baseline;
**Kani for the byte-level parsers and canonical-encoding code**; **Lean 4** for a small number of core
economic invariants if the team has the appetite. Full end-to-end refinement proofs are research-grade.

**HIDE already sets the bar UVO should match on V&V (VERIFIED from its README):** frozen acceptance
**and rejection** vectors (86 total) that two independent implementations agree on; property tests that
*any* single-byte mutation breaks decryption; `unsafe_code = "forbid"` in every crate except the C-ABI
crate; cross-OS (Linux/Windows/macOS) vector agreement; cross-surface (WASM/Node/CLI/Python/Go/Java/
Ruby/PHP/.NET) vector agreement.

---

## 10. Threat models & attack catalogues for economic protocols

Every item below is **EXPECTED / UNVERIFIED this pass** unless marked; the entry points are authoritative
places to verify and cite.

- **Double-spend** — the fundamental ledger attack; solved by global ordering, or (Sui/Corda) by
  object/state uniqueness + notaries/consensus. Primary source: Bitcoin whitepaper (Satoshi Nakamoto
  2008), `https://bitcoin.org/bitcoin.pdf`.
- **Eclipse attack** — isolating a node from honest peers to feed it a false view. Primary source:
  Heilman et al., *"Eclipse Attacks on Bitcoin's Peer-to-Peer Network"* (USENIX Security 2015),
  `https://www.usenix.org/conference/usenixsecurity15/technical-sessions/presentation/heilman`.
- **Front-running / MEV** — value extracted by reordering/inserting transactions. Primary source:
  Daian et al., *"Flash Boys 2.0: Frontrunning, Transaction Reordering, and Consensus Instability in
  Decentralized Exchanges"* (2019), `https://arxiv.org/abs/1904.05234`.
- **Sybil attack** — one adversary presenting many identities. Primary source: Douceur, *"The Sybil
  Attack"* (IPTPS 2002), `https://www.microsoft.com/en-us/research/publication/the-sybil-attack/`.
  Countermeasures: proof-of-work/stake, staking (ERC-4337 uses staking-without-slashing for this,
  **VERIFIED**).
- **Validator collusion / >⅓ or >½ Byzantine faults** — safety/liveness assumptions of BFT; see any
  BFT paper (PBFT §; CometBFT docs `https://docs.cometbft.com/`; Narwhal/Bullshark).
- **Bridge exploits — the largest category of catastrophic DeFi losses.** Representative historical
  hacks (amounts are widely reported; **VERIFY each with a primary source / analytics firm before
  printing**):
  - **Ronin (Axie Infinity) bridge** — ≈ **$625 M**, March 2022.
  - **Poly Network** — ≈ **$611 M**, August 2021.
  - **BNB Chain (BSC Token Hub) bridge** — ≈ **$586 M**, October 2022.
  - **Wormhole** — ≈ **$326 M**, February 2022.
  - **Nomad** — ≈ **$190 M**, August 2022.
  - **Harmony Horizon bridge** — ≈ **$100 M**, June 2022.
  - **Multichain** — ≈ **$130 M+**, July 2023.
  - Candidate authoritative aggregators to cite: **Rekt** leaderboard `https://rekt.news/leaderboard/`
    and **Chainalysis** annual *Crypto Crime Report* `https://www.chainalysis.com/`.
  - **Lesson for UVO:** "cross-domain exchange" (the project's **UVO-0012 Schimburi atomice** and
    **UVO-0015 Interoperabilitate**) is where every bridge dies. UVO must specify
    **finality proofs + duplication prevention between domains** and threat-model the *assumption that a
    peer domain's consensus is honest*.
- **Replay across domains** — a valid signed message from domain A replayed in domain B. Mitigation:
  bind signatures to `(chainid, domain_id, entrypoint, ...)` — ERC-4337 explicitly requires the signature
  to depend on `chainid` and the `EntryPoint` address to prevent cross-chain/version replay
  (**VERIFIED** from EIP-4337). UVO must make domain-binding part of the *canonical signed payload*
  (UVO-0002/0006).
- **Supply-chain attacks** — malicious dependency or build compromise (e.g. **SolarWinds** 2020;
  **event-stream** npm 2018; **xz/liblzma backdoor** 2024). Mitigations: dependency pinning & quarantine
  (pnpm `minimumReleaseAge`), reproducible builds, SBOMs, provenance/signing. Entry:
  `https://slsa.dev/` (EXPECTED).

**HIDE's existing mitigations UVO can inherit (VERIFIED from `E:\gh\HIDE\README.md`):** tamper detection
(flipping *any* byte fails), truncation/reordering/duplication/trailing-byte rejection, replay refusal
(challenge accepted once; audience- and expiry-bound), revocation semantics where a revoked device cannot
re-enrol or rewrite history, and forward-secrecy-by-erasure.

---

## 11. Existing prior art the project must acknowledge

The following must be named and positioned against, or UVO will be accused of reinventing.

**VERIFIED prior art (fetched in this session):**
- **Interledger / ILPv4** — interoperable routing of value across independent ledgers (§5).
  `https://interledger.org/`
- **W3C DID Core v1.0** (REC 19 July 2022) and **W3C Verifiable Credentials Data Model v2.0**
  (REC 15 May 2025) + **Data Integrity 1.0** and **VC-JOSE-COSE** (both REC 15 May 2025) (§4).
  `https://www.w3.org/TR/did-core/`, `https://www.w3.org/TR/vc-data-model-2.0/`
- **Sui object model** (§6). `https://docs.sui.io/concepts/object-model`
- **Google AP2** (16 Sep 2025) and **Coinbase x402** (§7).
  `https://cloud.google.com/blog/products/ai-machine-learning/announcing-agents-to-payments-ap2-protocol`,
  `https://x402.org/`
- **ERC-4337** (account abstraction, Final) (§7). `https://eips.ethereum.org/EIPS/eip-4337`
- **RFC 8949 CBOR** (STD 94) and **RFC 8610 CDDL** (§3).
  `https://www.rfc-editor.org/rfc/rfc8949.html`, `https://www.rfc-editor.org/rfc/rfc8610.html`
- **NIST FIPS 203/204/205** (§2).
- **HIDE** itself (the project's identity/security layer) —
  `https://github.com/hide-protocol/hide` (read via `E:\gh\HIDE\README.md`).

**EXPECTED prior art (verify each before citing; entry points given):**
- **Bitcoin** (UTXO, PoW, digital scarcity) — `https://bitcoin.org/bitcoin.pdf`.
- **Ethereum** (account model, EVM, smart contracts) — `https://ethereum.org/whitepaper/`.
- **Corda** (state/UTXO + notaries) — `https://docs.r3.com/` (redirected from docs.corda.net).
- **Diem/Libra** (HotStuff-derived BFT + Move) — HotStuff `https://arxiv.org/abs/1803.05069`.
- **Colored Coins** (2012; the original "represent other assets on Bitcoin") —
  `https://en.bitcoin.it/wiki/Colored_Coins`.
- **ERC-20** fungible tokens — `https://eips.ethereum.org/EIPS/eip-20`.
- **ERC-721** non-fungible tokens — `https://eips.ethereum.org/EIPS/eip-721`.
- **ERC-3525** semi-fungible tokens (a "value object" with a "slot" — the closest existing ERC to a
  "Universal Value Object") — `https://eips.ethereum.org/EIPS/eip-3525`.
- **EIP-4626** tokenised vaults (a standard interface for yield-bearing value) —
  `https://eips.ethereum.org/EIPS/eip-4626`.
- **ISO 20022** financial messaging semantics — `https://www.iso20022.org/`.
- **Hyperledger** (Fabric, Besu, Aries for identity, AnonCreds) — `https://www.hyperledger.org/`.
- **Fnality** (wholesale central-bank-money settlement between DLs) — `https://fnality.com/`.
- **Academic "economic object / value object" literature** — search for "value object" in the
  *distributed-ledger / economic-mechanism-design* sense; the phrase "Universal Value Object" does not
  appear to be an established standard term (**VERIFIED-negative: no authoritative source found**), which
  is favourable for name distinctiveness but means UVO must define the term itself.

**Gap analysis (what UVO would genuinely add):** the space has (a) transport/routing (Interledger), (b)
identity/credentials (W3C DID/VC, HIDE), (c) object ledgers (Sui, Corda), (d) agent payments (AP2, x402,
ERC-4337), and (e) token standards (ERC-20/721/3525/4626). What is **not** yet unified is a single,
monetary-neutral, **domain-independent** specification that composes identity (HIDE-style), an object/value
model, an **economic instruction set**, **cross-domain finality proofs**, and **agent mandates** under one
neutral standard. That is UVO's plausible niche — but every one of those six components has strong prior
art it must cite and profile rather than reinvent.

---

## Top 10 things the UVO team must not get wrong

1. **Name legality and namespace collisions.** "UVO" is Kia's automotive mark; verify clearance in Nice
   classes **9 / 36 / 42** (and 35/45) via TMview, WIPO Global Brand Database and EUIPO, and check the
   crypto ticker collisions ("Unidentified Virus Object", "UniValue"). Do **not** print the four domains
   as owned until `whois` confirms availability. (§1)
2. **The canonical serialisation must be exactly specified and strictly enforced.** Pick CBOR §4.2.1
   (or Borsh), name it in UVO-0002, reject non-canonical input, and ship frozen **acceptance *and*
   rejection** vectors — otherwise signatures are malleable and two honest implementations disagree on
   what was signed. (§3)
3. **PQC agility, not PQC lock-in.** Use FIPS 203/204/205 + hybrids (X-Wing, X25519MLKEM768) with an
   explicit version field and a migration path; assume at least one current parameter set will need to be
   retired. Follow SP 800-227 combiner guidance. Mark all current Rust PQC crates **unaudited**. (§2)
4. **Do not under-specify cross-domain settlement.** Interledger explicitly does **not** enforce finality
   per packet; bridges are where the money dies. UVO-0012 (atomic exchange) and UVO-0015
   (interoperability) must define **per-domain finality proofs + cross-domain duplication prevention +
   replay binding to `(domain, chain, entrypoint)`**. (§5, §10)
5. **Owned-vs-shared object semantics must be decided, not implied.** Sui's defining insight is that
   *owned* objects need **no global consensus** and run in parallel while *shared* objects do. UVO's
   "UVO Object / UVO State / UVO Transition" must state which transitions require ordering and which do
   not — that single choice determines the whole performance and threat profile. (§6)
6. **Agent authority must be a first-class, signed, scoped object.** AP2 (Mandates + VCs) and ERC-4337
   (`validAfter`/`validUntil`, paymasters, session keys) already do this; UVO-0009 must **profile AP2**
   or justify its own design, and must make "AI is not an implicit authority" (axiom UVO-A08) mechanically
   enforceable, with spend limits, expiry, recipient allow-lists and revocation. (§7)
7. **Regulatory perimeter decides the product.** MiCA (Reg (EU) 2023/1114) ART/EMT/other-crypto-plus-CASP
   and the Transfer of Funds Regulation (Reg (EU) 2023/1113) mean an EU-facing UVO unit may be a regulated
   EMT/ART with transfer-information duties. This is a **governance input (UVO-0016/0019)**, decided with
   counsel, before the token design is frozen. (§8)
8. **Identity continuity and recovery are the hard part, and HIDE already solves much of it.** Reuse
   HIDE's hash-linked identity log, offline recovery key, epoch-erasure forward secrecy and transparency
   log rather than reinventing DID key rotation; and adopt the VC/DID data model only where web
   interoperability is actually needed. (§4)
9. **Verification discipline must match or exceed HIDE.** Differential testing against an independent
   implementation, fuzzing, property tests that *any* mutation fails, rejection vectors, `unsafe` bans,
   and TLA+/Kani for the transition/consensus core — with an explicit statement of what is **not** proven.
   "Unaudited" must be said out loud. (§9)
10. **Threat-model the economics, not just the crypto.** Double-spend, eclipse, MEV/front-running, Sybil,
    validator collusion, bridge exploits, cross-domain replay and supply-chain attacks each need a
    written mitigation and a test; a test named for a property must **fail when the property breaks**
    (mutation-check it). (§10)

## Open questions requiring the owner's legal / commercial decision

1. **Trademark strategy for "UVO":** coexist with Kia under classes 9/36/42, or choose a more
   distinguishable mark/logo? (Legal counsel + clearance search required.) (§1)
2. **Domain acquisition:** which of `uvoprotocol.org/.com`, `uvo.network`, `uvo.dev` will actually be
   registered and by whom, and is a defensive registration needed? (§1)
3. **Crypto-ticker / namespace:** what symbol does UVO claim, and how is the "Unidentified Virus Object"
   collision neutralised? (§1)
4. **Regulatory posture:** does UVO intend to be *monetary-neutral infrastructure only* (no unit, no
   liabilities → likely outside MiCA's EMT/ART perimeters) **or** to issue/reference value (→ MiCA ART/EMT,
   TFR travel rule, possible MiFID perimeter)? This changes the entire architecture and any EU launch
   plan. (§8)
5. **"UVO = not a cryptocurrency" claim:** the transcript asserts UVO is a standard, not a coin. If so,
   confirm no UVO monetary unit will be sold, and how third parties issuing UVO-defined units are
   governed (UVO-0011 Emission and monetary policies). (§8)
6. **Governance independence (axiom UVO-A12):** who holds the specification's stewardship (a foundation,
   like x402's Linux Foundation host, or DEZUX/Codwen)? This is a commercial/legal choice with trademark
   and neutrality consequences. (§7, §11)
7. **Profiling vs. divergence for agent payments:** adopt **AP2 Mandates + x402** as the agent/mandate
   profile (fastest interoperability, but binds UVO to Google/Coinbase trajectories), or define a
   UVO-native mandate object with an AP2 bridge? (§7)
8. **Which consensus model UVO *standardises* vs. *recommends*:** does UVO mandate a specific BFT family
   (narrowing implementers) or only require *properties* (finality, no double-spend) and leave the
   protocol open? (§6)
9. **Formal-verification budget:** is the team committing to TLA+/Kani/Lean on the core, and can it fund
   an independent audit of its PQC and canonical-encoding code before any production claim? (§9)
10. **Cross-domain trust assumption:** will UVO accept a peer domain's finality on *assertion*, or require
    *cryptographic* finality proofs (light-client style)? The answer determines whether UVO can be
    genuinely implementation-neutral or only interoperable among cooperating domains. (§5, §10)

---

*Prepared from primary sources fetched 2026-12-07. VERIFIED items were read directly in this session;
UNVERIFIED/EXPECTED items carry the entry-point URL to confirm before publication. No UVO repository was
created or modified — this file is the only artifact written.*
