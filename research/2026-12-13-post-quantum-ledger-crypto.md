# Post-quantum cryptography for a private digital-cash ledger -- evidence base

- Repository under study: `E:\gh\uvo` (the UVO value-object specification). UVO pins the
  HIDE crate at `=0.10.0`, whose signature suite is a hybrid Ed25519 + ML-DSA-65 construction
  (`spec/identity/hide-profile.md`). This document is the cryptographic evidence base for a new
  programme aiming at a post-quantum digital cash system with strong privacy. It is NOT a
  recommendation; it records what is standardised, what is research, and what is open.
- Author: research pass, 2026-12-13.
- Method: web fetch of primary sources (NIST CSRC pages, FIPS publication metadata, the Open
  Quantum Safe `liboqs` algorithm tables which mirror the FIPS values, IACR ePrint papers, the
  ERC-8441 specification text, Cloudflare engineering writeups, and the Monero CCS / research-lab
  material). Each concrete number carries a URL and an access date.
- Tagging: every claim is **VERIFIED** (the number or statement was read in a page fetched in this
  session, and the page is named) or **ASSUMED/UNCERTAIN** (reasoned, or taken from a secondary
  source, or a value that could not be extracted). No number is invented; where a value could not
  be found it is stated as not found.
- All byte sizes below are the standardised values. Where a size is derived (a sum, or a ratio),
  it is marked "computed from cited sizes" and every input is cited.

Scope note: this is research only; no UVO/HIDE source file was changed. The single artifact written
is this file.

---

## 0. The size tables (the basis for all arithmetic below)

### ML-DSA (FIPS 204, "Module-Lattice-Based Digital Signature Standard", published 2024-08-13)

Source of record: NIST FIPS 204 landing page, https://csrc.nist.gov/pubs/fips/204/final
(accessed 2026-12-13) -- **VERIFIED** that the standard exists, was published on 2024-08-13, and
carries a Planning Note (2026-07-31) pointing to an errata spreadsheet. The PDF body did not
extract in this pass, so the per-parameter byte sizes are taken from the Open Quantum Safe
`liboqs` algorithm documentation, https://openquantumsafe.org/liboqs/algorithms/sig/ml-dsa.html
(accessed 2026-12-13), which states the values below -- **VERIFIED** (library documentation).

| Parameter set | NIST security level | Public key (bytes) | Private key (bytes) | Signature (bytes) |
|---|---|---|---|---|
| ML-DSA-44 | 2 | 1312 | 2560 | 2420 |
| ML-DSA-65 | 3 | 1952 | 4032 | 3309 |
| ML-DSA-87 | 5 | 2592 | 4896 | 4627 |

Cross-check: Cloudflare's engineering writeup of the final standards
(https://blog.cloudflare.com/pq-2024/, published 2024-03-05, accessed 2026-12-13) independently
lists ML-DSA-44 as public key 1312, signature 2420 -- **VERIFIED**. The UVO repository itself
(`spec/identity/hide-profile.md`) records ML-DSA-65 as 1952-byte public key / 3309-byte signature
-- **VERIFIED** (read in-repo).

### SLH-DSA (FIPS 205, "Stateless Hash-Based Digital Signature Standard", published 2024-08-13)

Source of record: NIST FIPS 205 landing page, https://csrc.nist.gov/pubs/fips/205/final
(accessed 2026-12-13) -- **VERIFIED** that the standard exists and was published 2024-08-13. Sizes
from Open Quantum Safe `liboqs`, https://openquantumsafe.org/liboqs/algorithms/sig/slh-dsa.html
(accessed 2026-12-13) -- **VERIFIED**. The SHAKE-256 variants are the same sizes as the SHA-2
variants. The "PURE" and "prehash" variants of the same parameter set have identical sizes.

| Parameter set | NIST security level | Public key (bytes) | Private key (bytes) | Signature (bytes) |
|---|---|---|---|---|
| SLH-DSA-SHA2-128s | 1 | 32 | 64 | 7856 |
| SLH-DSA-SHA2-128f | 1 | 32 | 64 | 17088 |
| SLH-DSA-SHA2-192s | 3 | 48 | 96 | 16224 |
| SLH-DSA-SHA2-192f | 3 | 48 | 96 | 35664 |
| SLH-DSA-SHA2-256s | 5 | 64 | 128 | 29792 |
| SLH-DSA-SHA2-256f | 5 | 64 | 128 | 49856 |

Cross-check: Cloudflare lists SLH-DSA-128s as 7856-byte signature and 128f as 17088-byte signature
(https://blog.cloudflare.com/pq-2024/, 2024-03-05, accessed 2026-12-13) -- **VERIFIED**. tevador's
Monero "Seraphis PQ" gist, https://gist.github.com/tevador/23a84444df2419dd658cba804bf57f1a (draft,
last active 2024, accessed 2026-12-13), lists 128s=7856, 128f=17088, 192s=16224, 192f=35664 --
**VERIFIED**. All three agree.

### ML-KEM (FIPS 203, "Module-Lattice-Based Key-Encapsulation Mechanism Standard", 2024-08-13)

Sizes from Open Quantum Safe, https://openquantumsafe.org/liboqs/algorithms/kem/ml-kem.html
(accessed 2026-12-13) -- **VERIFIED**. ("ek" = encapsulation key / public key, "dk" = decapsulation
key / private key, "ct" = ciphertext, "ss" = shared secret.)

| Parameter set | NIST security level | ek (bytes) | dk (bytes) | ct (bytes) | ss (bytes) |
|---|---|---|---|---|---|
| ML-KEM-512 | 1 | 800 | 1632 | 768 | 32 |
| ML-KEM-768 | 3 | 1184 | 2400 | 1088 | 32 |
| ML-KEM-1024 | 5 | 1568 | 3168 | 1568 | 32 |

Cross-check: Cloudflare lists ML-KEM-768 as 1184-byte client key share / 1088-byte server key share
(https://blog.cloudflare.com/pq-2024/, 2024-03-05) -- **VERIFIED**. ERC-8441 (below) uses the same
1184-byte `ek` and 1088-byte `ct` -- **VERIFIED**.

### Ed25519 (for the baseline comparison)

Ed25519: 32-byte public key, 64-byte signature (RFC 8032). **VERIFIED** via the Cloudflare table
(Ed25519 public key 32, signature 64, https://blog.cloudflare.com/pq-2024/, 2024-03-05, accessed
2026-12-13).

---

## 1. PQ signature reality for a ledger

### 1.1 The byte arithmetic on a transaction

Define the "signature footprint on the wire" of a single-signer transaction as the signer's public
key plus one signature (the verifier needs both). Computed from the cited sizes above:

| Scheme | Public key | Signature | Footprint (pk + sig) | Multiplier vs Ed25519 |
|---|---|---|---|---|
| Ed25519 | 32 | 64 | 96 B | 1x |
| ML-DSA-44 | 1312 | 2420 | 3732 B | ~38.9x |
| ML-DSA-65 | 1952 | 3309 | 5261 B | ~54.8x |
| ML-DSA-87 | 2592 | 4627 | 7219 B | ~75.2x |
| Hybrid Ed25519 + ML-DSA-65 | 32 + 1952 = 1984 | 64 + 3309 = 3373 | 5357 B | ~55.8x |
| SLH-DSA-SHA2-128s | 32 | 7856 | 7888 B | ~82.2x |
| SLH-DSA-SHA2-128f | 32 | 17088 | 17120 B | ~178.3x |

The "footprint" and "multiplier" rows are arithmetic on the cited component sizes; the component
sizes are VERIFIED as above. The hybrid row uses the concatenation rule recorded in the UVO HIDE
profile (`verifying-key length 32+1952=1984`, `signature length 64+3309=3373`,
`spec/identity/hide-profile.md`, read in-repo) -- **VERIFIED** as UVO's own construction.

At the whole-block level the same factor applies to the signature share of a weight budget. If a
ledger budgets bytes the way Bitcoin budgets weight (1 witness byte = 1 unit, a base byte = 4),
then a single-input transfer that carried 96 bytes of Ed25519 signature data becomes roughly 5261
bytes with ML-DSA-65 (a ~55x increase in that component), and the whole transaction grows by the
same absolute amount. For a ring-signature system (Monero-like) the signature footprint is the ring
signature itself, treated in section 2.

Note on the ML-DSA-65 signature size: the UVO repo records 3309 (HIDE profile), the `liboqs` table
records 3309, so 3309 is used throughout. Some older references cite 3293 for the pre-standardisation
"Dilithium3" (tevador's gist lists Dilithium3 signature as 3293,
https://gist.github.com/tevador/23a84444df2419dd658cba804bf57f1a, accessed 2026-12-13); the
standardised FIPS 204 value is 3309. This 16-byte difference is a version artefact, not an
uncertainty in the standard.

### 1.2 Which PQ schemes are cheap enough for a per-transaction signature

Cost, not only size, decides "cheap enough". Cloudflare's table expresses CPU time relative to
Ed25519 (= 1) at AES-128-equivalent security
(https://blog.cloudflare.com/pq-2024/, 2024-03-05, accessed 2026-12-13) -- **VERIFIED**:

| Scheme | Signing (x Ed25519) | Verification (x Ed25519) | Signature (bytes) |
|---|---|---|---|
| Ed25519 | 1 | 1 | 64 |
| ML-DSA-44 | 4.8 | 0.5 | 2420 |
| SLH-DSA-128s | 8000 | 2.8 | 7856 |
| SLH-DSA-128f | 550 | 7 | 17088 |

Interpretation:

- **ML-DSA is the only standardised PQ signature that is comfortably usable for a per-transaction
  signing key.** Verification is ~0.5x Ed25519 (cheaper) and signing ~4.8x (still milliseconds on a
  server); the cost is bytes, not time. -- **VERIFIED** (the 0.5 and 4.8 factors are read; the
  "comfortable" judgement is the author's reading of those factors).
- **SLH-DSA with the "s" (small) parameter sets is not cheap enough for online per-transaction
  signing**: signing is ~550x (128f) to ~8000x (128s) Ed25519, and the signature is 7856-49856
  bytes. SLH-DSA's case is conservative security (it rests only on preimage resistance of a hash
  function), so its role is long-lived, rarely-created signatures, not one-per-payment. --
  **VERIFIED** for the factors and sizes; the "role" statement mirrors Cloudflare's own conclusion
  ("only relies on the preimage resistance of hash functions", "the most conservative choice").
- **FN-DSA (Falcon)** is not in the FIPS set yet (it is a pending standard). Its sizes are small
  (the Cloudflare sample lists FN-DSA-512 public key 897, signature 666) but Cloudflare warns its
  signing needs constant-time floating-point arithmetic or the private key leaks to a timing
  attacker -- **VERIFIED** (https://blog.cloudflare.com/pq-2024/, 2024-03-05). This makes it risky
  for an on-the-fly per-transaction signer. tevador separately notes Falcon is patented and so was
  excluded from the Monero candidates -- **VERIFIED** (gist, accessed 2026-12-13).
- The NIST "signatures onramp" schemes with small signatures (MAYO, UOV, HAWK, SQISign) are not
  yet standardised (first round reviewed from 2023; Cloudflare expected standardisation "unlikely
  before 2027") -- **VERIFIED** (https://blog.cloudflare.com/pq-2024/ and
  https://blog.cloudflare.com/nists-first-post-quantum-standards/, 2024-08-20, both accessed
  2026-12-13). They cannot be relied on today.

### 1.3 Block / weight budget consequence

A ledger that puts one ML-DSA-65 signature per input, with the public key carried per spend, spends
~5.3 KB of the weight budget per input. A ring of `n` members multiplies that (section 2). This is
the structural reason a per-transaction PQ signature forces either a large block, a high fee to
buy that weight, or a signature-aggregation / lattice-ring design that is not yet standardised.

---

## 2. PQ anonymity: lattice ring signatures and PQ private-payment primitives

All of the following are research (papers), not standards. Sizes are the papers' own reported
figures.

- **MatRiCT** (Esgin, Zhao, Steinfeld, Liu, Liu; ACM CCS 2019; ePrint 2019/1287,
  https://eprint.iacr.org/2019/1287, abstract accessed 2026-12-13). The first full implementation
  of a post-quantum RingCT ("RingCT" is Monero's confidential-transaction construction). Reported:
  proof length around two orders of magnitude shorter than the prior PQ proposal; a typical
  transaction generated in "a fraction of a second" and verified in about 23 ms on a standard PC.
  -- **VERIFIED** (abstract read). It scales to large anonymity sets. This is the strongest single
  data point that a Monero-like PQ confidential transaction is implementable today, at a research
  maturity.

- **Raptor** (Lu, Au, Zhang; ePrint 2018/857, https://eprint.iacr.org/2018/857, abstract accessed
  2026-12-13). The first practical lattice-based (linkable) ring signature with an implementation.
  Reported: signature size roughly **1.3 KB per user** (per ring member). Instantiated from NTRU
  lattices; proven secure in the random oracle model. -- **VERIFIED** (abstract). At a ring size of
  16 this is on the order of 20 KB of signature, roughly 1.3 KB times the number of members.

- **Efficient Linkable Ring Signatures** (Xue, Lu, Au, Zhang; ESORICS 2024; ePrint 2024/553,
  https://eprint.iacr.org/2024/553 and the Springer chapter, accessed 2026-12-13). Signature size
  poly-logarithmic in the ring size; short public keys (order of bytes, not kilobytes). Concrete
  reported figure: at 128-bit security and ring size 1024, signature size **29 KB** and amortised
  verification cost **0.3 ms**, "surpassing the state-of-the-art". -- **VERIFIED** (the Springer
  abstract states the 128-bit / ring-1024 / 29 KB / 0.3 ms figures; the ePrint abstract page had the
  LaTeX-rendered numbers stripped, so the concrete figure is cited from the Springer chapter).

- **DualRing-PRF** (Zhang, Steinfeld, Liu, Esgin, Liu, Ruj; ACISP; ePrint 2024/985,
  https://eprint.iacr.org/2024/985, abstract accessed 2026-12-13). Post-quantum (linkable) ring
  signature whose security rests only on symmetric-key primitives (a Legendre PRF and a power
  residue PRF). Reported: for ring size 16, communication overhead 1.4x smaller than the
  state-of-the-art Goel et al. (PETS 2021); supports many-time signing. -- **VERIFIED** (abstract).
  The authors explicitly name privacy-oriented currencies like Monero as the target application.

- **ChipmunkRing** (Gerasimov; arXiv 2510.09617, submitted 2025-09-17,
  https://arxiv.org/abs/2510.09617, accessed 2026-12-13). A practical PQ ring signature for
  blockchains. Reported: signatures **20.5 to 279.7 KB**, signing 1.1-15.1 ms, verification
  0.4-4.5 ms for rings of 2-64 members; NIST Level 1 (112-bit); 96-byte proofs per participant,
  linear O(n) verification. -- **VERIFIED** (abstract). The size range shows the current frontier:
  tens to hundreds of KB, far above the 1.3 KB/user Raptor figure, because NIST-Level-1 soundness
  with these constructions is expensive.

- **Lattice RingCT v1.0 / v2.0** (Torres et al.; ACISP 2018 and 2019). Lattice-based one-time
  linkable ring signatures on Ring-SIS, providing "unconditional anonymity", with application to
  RingCT in blockchain. -- **VERIFIED** that the works exist and their titles/scope (via the Monero
  CCS literature appendix, https://ccs.getmonero.org/proposals/research-post-quantum-monero.html,
  accessed 2026-12-13, and the Springer/ACM listings reachable through search). A survey remark
  (Wiley, "Efficient Linkable Ring Signature Scheme over NTRU Lattice", accessed 2026-12-13) states
  that among lattice LRS only Torres et al. achieves unconditional anonymity and that its signature
  length is "relatively long" -- **VERIFIED** as that paper's claim, not as an independent
  measurement.
  - **LAKE / LAS**: the names "LAKE" and "LAS" as specific published lattice linkable-ring schemes
    were **NOT** located in a primary source in this pass -- **ASSUMED/UNCERTAIN**. The lattice-LRS
    literature located instead is Raptor, DualRing-PRF, MatRiCT, Lattice RingCT v1.0/v2.0, and the
    ePrint 2022/101 "Lattice-Based Linkable Ring Signature in the Standard Model".

- **PQ ZK proofs (the "private payment via a proof system" route).** A ZK proof system can be made
  post-quantum when it is *transparent* (no trusted setup) and rests on hash functions only. zk-STARK
  is that object: transparent and post-quantum; by contrast Groth16 and PLONK-with-KZG rely on
  elliptic-curve pairings that Shor's algorithm breaks. -- **VERIFIED** via StarkWare's own
  description of why its proving layer is post-quantum
  (https://quantum.starkware.co/architecture, accessed 2026-12-13: "Most zero-knowledge systems in
  production, including Groth16 and PLONK with KZG commitments, rely instead on elliptic curves,
  which Shor's algorithm breaks"; STARK proofs rely on hash functions). The cost is proof size and
  prover time: STARK proofs are far larger than pairing-based SNARK proofs. A precise STARK proof
  size for a Monero-scale statement was **not** found in this pass -- **UNCERTAIN** (do not quote a
  number). The ePrint 2024/553 result (section above) is effectively this route: it turns a
  hash-based STARK into a signature of knowledge and reports 29 KB at ring 1024.

- **Monero's own state.** Monero has no deployed post-quantum privacy. A 2020 CCS-funded audit
  ("Research post-quantum strategies for Monero", Insight, https://ccs.getmonero.org/proposals/
  research-post-quantum-monero.html, accessed 2026-12-13, status "Completed") confirmed that today's
  transactions are not private or secure against a quantum adversary, and the proposal itself states
  there are "currently no plausibly post-quantum anonymous currencies in use today" -- **VERIFIED**
  (page text). tevador's gist summarises the 2020 audit's findings in descending severity: a quantum
  adversary could undetectably inflate the money supply, steal funds, and deanonymise the transaction
  graph; it proposes "zero-cost" mitigations that protect soundness and funds but explicitly **not**
  the privacy of past transactions -- **VERIFIED** (gist text). A secondary blog states "post-quantum
  Monero is likely a 2030s project" (moneroswapper.io, accessed 2026-12-13) -- **ASSUMED** (secondary
  opinion, not a project statement).

**Maturity verdict for (2):** lattice ring signatures and lattice RingCT exist and run, but they are
research-grade, unstandardised, and cost multiples of the classical primitives in bytes (Raptor
~1.3 KB/user; MatRiCT verify ~23 ms; the 2024-2025 schemes 20-280 KB at NIST Level 1). A PQ private
payment is buildable in the laboratory today; it is not deployable with the assurance of a FIPS
standard.

---

## 3. PQ stealth addresses and key exchange

### 3.1 The concrete replacement for an ECDH one-time address: ML-KEM-based stealth addresses

The published, specified work is **ERC-8441, "Hybrid post-quantum stealth address scheme"** (Nam,
Pierre, kassandra.eth; draft posted 2025-10-09; text at https://ercs.ethereum.org/ERCS/erc-8441,
accessed 2026-12-13) -- **VERIFIED** by reading the specification. It extends ERC-5564 stealth
addresses with `schemeId` 3, and it is the clearest available answer to "what replaces a
Diffie-Hellman-derived one-time address once ECDH is broken":

- The one-time payment secret is `ss = SHA3-256(DS || ss_ec || ss_pq || epk || ct || viewing_pk_ec
  || ek)`, i.e. an ML-KEM-768 encapsulation **combined with** a secp256k1 ECDH secret. The combiner
  has the shape of `KeyCombineCCA_H` in NIST SP 800-227 section 4.6.3. -- **VERIFIED** (spec text).
- Sizes (all from the spec, **VERIFIED**):
  - meta-address = `spending_pk(33) || viewing_pk_ec(33) || ek(1184)` = **1250 bytes** (registered
    once via ERC-6538).
  - per-payment announcement = `epk || ct` = 33 + 1088 = **1121 bytes**, plus a 1-byte view tag
    (1122 bytes per payment).
  - tracking key = `viewing_ec || d || z` = **96 bytes** (delegable to a scanner).
- Crucial limitation stated by the spec itself: **it protects the announcement layer only.**
  "Spending stays vulnerable to a quantum attacker. Each stealth address is still an ordinary EOA
  controlled by a secp256k1 key." -- **VERIFIED** (abstract and Security Considerations). A CRQC
  recovers `spending_sk` from the registered `spending_pk`, and anyone holding a payment's `ss` (a
  scanner included) can then spend it.
- Cost (Prague hardfork, measured on a local node by the authors, **VERIFIED** from the spec):
  - announcement 28,313 gas (classical `schemeId` 1) -> **69,330 gas** (`schemeId` 3), a 2.45x
    increase; a whole announce/fund/spend payment 111,330 gas.
  - one-time registration 115,310 gas -> **964,737 gas** (18.9x), paid once per recipient.
  - scanning cost about **150 us** per announcement (about 100 us with the expanded decapsulation
    key cached), versus about 55 us for the single ECDH under `schemeId` 1 -- a 2-3x scan cost.
  - The view tag must be derived from `ss` (after the KEM), because a tag derived from the ECDH
    secret alone would let a quantum adversary rule out ~255/256 of candidate recipients -- an
    important design lesson (**VERIFIED**, spec Rationale).
- The spec states as an **assumption** (not a theorem) that ML-KEM-768 is ANO-CCA (anonymous under
  chosen-ciphertext attack); FIPS 203 does not claim anonymity. It cites PQShield's CRYPTREC report
  CRYPTREC-EX-3502-2025 section 4 for the argument. -- **VERIFIED** as the spec's own statement; the
  anonymity property itself is therefore **ASSUMED/UNCERTAIN**.

### 3.2 Other published / claimed ML-KEM stealth work

- **SPECTER** -- "post-quantum stealth addresses for ENS and Sui" using ML-KEM-768 for the discovery
  path (https://docs.specterpq.com/, accessed 2026-12-13) -- **ASSUMED** (vendor site).
- **pq-dksap** (r1do-labs, GitHub) -- "quantum-safe stealth payments: ML-KEM ... with ... ML-DSA
  (Dilithium2)"; funds sit at a stealth account spendable only by a valid ML-DSA signature --
  **ASSUMED** (repository README, accessed 2026-12-13).
- **Adamant** -- uses ML-KEM-768 for the stealth key-agreement layer
  (https://www.adamantprotocol.com/developers/stealth-addresses, accessed 2026-12-13) -- **ASSUMED**
  (vendor site).

These are implementation or product claims; none carries a peer-reviewed anonymity proof that was
located. ERC-8441 is the only one whose scheme is written out field-by-field with test vectors.

### 3.3 What this means for a stealth-address design

A Die-Hellman-derived one-time address cannot survive Shor. The available replacement is a
**KEM-based** one-time address: encapsulate to the recipient's registered KEM key, derive the
one-time key from the shared secret, and post the KEM ciphertext as the "announcement". ML-KEM-768
is the standardised choice (1184-byte public key, 1088-byte ciphertext). The cost is that each
announcement grows by ~1 KB and (for a hybrid scheme) still keeps the classical half for the
spending key. If the spending key is also moved to PQ (ML-DSA), the address/spend path becomes PQ
too, at the signature-size cost of section 1.

---

## 4. The hybrid (classical + PQ) question

### 4.1 What a hybrid signature buys

A hybrid `classical OR/AND PQ` construction (here "AND": both must verify, as in UVO/HIDE suite 1)
provides a **hedge**: the combined scheme is at least as strong as the *harder* of its two halves.
- Against a **classical** adversary: if the PQ half is broken (a lattice cryptanalysis break) but
  the classical half holds, security is preserved. This is the "if one is broken, the other still
  protects" argument, stated explicitly by ERC-8441's Rationale ("recovering `ss` needs both
  secrets, so `ss` is at least as hard to recover as the harder of the two") -- **VERIFIED**.
  Cloudflare deploys hybrid X25519 + ML-KEM-768 for the same reason, including for implementation
  vulnerabilities (the KyberSlash timing class) -- **VERIFIED** (https://blog.cloudflare.com/pq-2024/
  and https://blog.cloudflare.com/nists-first-post-quantum-standards/, 2024-03-05 and 2024-08-20).
- Against a **quantum** adversary: only the PQ half contributes. The classical half gives zero
  quantum security (Shor breaks ECDH and ECDSA outright). -- **VERIFIED** (ERC-8441 Security
  Considerations: "Against a quantum adversary ... `ss`'s security relies entirely on `ss_pq`").

### 4.2 What it costs on a ledger

For a signature, the hybrid adds the classical half on top of the PQ half. On the UVO/HIDE suite the
hybrid is 1984-byte public key + 3373-byte signature, whereas ML-DSA-65 alone is 1952 + 3309; the
hybrid overhead over PQ-only is therefore 32 + 64 = 96 bytes (the Ed25519 half), because Ed25519 is
tiny next to ML-DSA. -- **computed from cited sizes** (all components VERIFIED). So a hybrid is a
cheap hedge against a PQ break *if you are already paying for ML-DSA*. It is not a way to avoid the
~5 KB per-spend cost; it adds to it. For a *KEM*/address, the hybrid adds a 33-byte ephemeral key and
one ECDH per operation (ERC-8441) -- **VERIFIED**.

### 4.3 The verified threat model -- why HNDL is about confidentiality, not signatures

- **Harvest now, decrypt later (HNDL)** is a confidentiality threat: an adversary records today's
  *encrypted* traffic and decrypts it once a CRQC exists. It is decisive for **key agreement**:
  "any communication secured today with Diffie-Hellman, when stored, can be decrypted in the future
  by a quantum computer ... it is urgent to upgrade key agreement today." -- **VERIFIED**
  (Cloudflare, https://blog.cloudflare.com/pq-2024/, 2024-03-05).
- **Signatures have a different threat model.** Forging a signature requires the attacker to *act*
  while the CRQC exists; a signature created and verified today is not retroactively forgeable
  unless the signed value itself is a target that stays sensitive. Cloudflare: "This makes upgrading
  signature schemes for TLS on the face of it less urgent, as we only need to have everyone migrated
  by the time the cryptographically-relevant quantum computer arrives ... This is of course an
  active attack: if the attacker isn't in the middle as the handshake happens, the connection is not
  affected." -- **VERIFIED** (https://blog.cloudflare.com/pq-2024/, 2024-03-05). dadrian.io states
  the same: HNDL "only requires updating the key exchange algorithm to a post-quantum variant"; the
  remaining (signature) uses "will eventually need to transition ... however, the need to do so
  ... is less urgent." -- **VERIFIED** (https://dadrian.io/blog/posts/pqc-signatures-2024/,
  2024-03-22, accessed 2026-12-13).
- **The exception that turns a signature into an HNDL-style problem**: when the signed object is a
  *secret that stays sensitive* (e.g. a stealth-address announcement that reveals the recipient, or
  a key-exchange transcript). ERC-8441 makes exactly this distinction: "As such privacy loss is
  retroactive, post-quantum migration for the anonymity layer matters now ... spending is a
  different problem with a later deadline, as theft needs the CRQC to exist while the funds are
  still in the account." -- **VERIFIED** (spec Motivation).
- **A standardised transition timeline exists but its exact dates were not extracted here.** NIST
  IR 8547, "Transition to Post-Quantum Cryptography Standards" (initial public draft 2024-11-12;
  final 2026-10-27, https://csrc.nist.gov/pubs/ir/8547/final, accessed 2026-12-13) -- **VERIFIED**
  that the report exists, was finalised on 2026-10-27, and that it sets NIST's expected transition
  approach for quantum-vulnerable algorithms. The frequently quoted milestones ("deprecated by 2030,
  disallowed after 2035") come from the IR but the PDF did not extract in this pass, so those two
  dates are recorded as **ASSUMED/UNCERTAIN** (verify against the IR text before relying on them).
  Cloudflare states the same order of magnitude for the wider US government: "the aim is to be done
  by 2035" -- **VERIFIED** (https://blog.cloudflare.com/pq-2024/, 2024-03-05).

**Practical consequence for a ledger:** a hybrid signature is a low-cost, defensible hedge against a
future break of ML-DSA, and it is consistent with UVO's existing HIDE suite. But it does **not**
answer the *privacy* problem: for anonymity (stealth addresses, ring signatures) the classical half
is worthless against a quantum adversary, so a hybrid classical+PQ *signature* does not make a
private payment quantum-private. Privacy needs PQ-native constructions (sections 2 and 3).

---

## 5. What breaks, what does not (per mechanism)

| Privacy / security mechanism | Classical primitive | PQ replacement status | Evidence |
|---|---|---|---|
| One-time stealth address (ECDH-derived) | ECDH on secp256k1/Ed25519 | **Available (specified, unstandardised)**: KEM-based one-time address; ML-KEM-768 is the standardised KEM. Full spec: ERC-8441 (announcement layer only). | VERIFIED (ERC-8441) |
| Ring signature (sender anonymity) | CLSAG / MLSAG on ed25519 | **Experimental**: Raptor, MatRiCT, DualRing-PRF, Lattice RingCT, ChipmunkRing. No standard; sizes 1.3 KB/user up to 280 KB. | VERIFIED (papers) |
| Confidential amounts (Pedersen / bulletproofs) | Pedersen + Bulletproofs | **Open/problem**: switch-commitment mitigations protect *soundness* not *privacy*; a full PQ confidential-amount proof is the hard part (MatRiCT is one research answer). | VERIFIED (tevador gist; MatRiCT) |
| Amount / balance proof via ZK | SNARK (Groth16/PLONK) | **Experimental**: transparent hash-based ZK (STARK) is PQ; pairing-based SNARKs are not. Cost = large proofs, heavy prover. | VERIFIED (StarkWare) |
| Transaction-linkability (double-spend) | Key images / one-time linkable ring sig | **Experimental**: lattice linkable ring signatures exist; tevador's "zero-cost" mitigation binds key images with hash-based commitments. | VERIFIED (tevador gist; papers) |
| Consensus / PoW | RandomX | Out of scope of this file; tevador notes PoW forgery is the lowest priority and can be hardened by concatenating PQ hashes. | VERIFIED (tevador gist) |
| Transaction authentication (sign the tx) | Ed25519 | **Standardised**: ML-DSA (FIPS 204) is usable per-transaction; SLH-DSA (FIPS 205) is too slow/large for per-tx. | VERIFIED (FIPS; Cloudflare) |
| Key establishment (if any) | X25519 | **Standardised**: ML-KEM (FIPS 203); hybrid is the norm. | VERIFIED (FIPS; ERC-8441) |

Reading of the table: the **confidentiality and authentication** layers have standardised PQ
answers, but the **anonymity layers** (ring signatures, confidential amounts, ZK balance proofs)
are research-grade. A PQ digital cash with *strong* privacy is therefore not a matter of picking a
FIPS algorithm; it is a matter of adopting one of the unstandardised lattice/ZK constructions and
accepting their size and maturity.

---

## 6. Address sizes and UX

- **Public-key / address sizes.** Ed25519 keys are 32 bytes, so a modern address is 20-32 bytes
  and a bech32 string is ~26-42 characters. A PQ signing public key is 1312 (ML-DSA-44) to 2592
  (ML-DSA-87) bytes -- **VERIFIED** (section 0). A hybrid stealth meta-address as specified by
  ERC-8441 is **1250 bytes** -- **VERIFIED** (spec). Even if the *on-ledger address* is still a
  32-byte hash, the full public key must be *carried* with each spend to be verified, so the
  user-facing "key" is now ~1.3-2.6 KB (or 1.25 KB for a stealth meta-address).
- **QR codes.** A QR symbol carries a bounded number of bytes; a 1184-1250-byte meta-address or a
  1312-byte public key does not fit comfortably in a single, error-corrected QR symbol, and a
  3309-7856-byte signature certainly does not. The precise QR capacity figure was **not** fetched in
  this pass, so it is **UNCERTAIN** here; the cited key sizes alone show that payments cannot be
  exchanged as one denser-than-usual QR code and would need multiple symbols, an animated/multi-frame
  code, or a short link/URI to the key material. This is a real usability regression versus today's
  33-42 character addresses, but it is a display/transport problem, not a cryptographic one.
- **Hardware wallets.** tevador records the constrained-device cost on an ARM Cortex-M4:
  Dilithium public-key generation needs ~10 KB of RAM and takes ~50 ms; SPHINCS+ public-key
  generation needs ~2 KB of RAM but takes ~0.5 s for the "f-simple" variants and ~10-20 s for the
  "s-simple" variants (twice as slow for "robust"). -- **VERIFIED**
  (https://gist.github.com/tevador/23a84444df2419dd658cba804bf57f1a, accessed 2026-12-13). So ML-DSA
  is within reach of a cheap secure element; SLH-DSA key/signature generation is not interactive on
  such hardware. The published ERC-8441 scanner cost (~150 us/announcement) is measured on a
  server-class core, not a phone -- **VERIFIED** as that measurement, **UNCERTAIN** as a
  phone-class figure.
- **Backup / UX implications.** A 1.3-2.6 KB public key (and a possible 1.25 KB stealth
  meta-address) changes how a wallet shows "your address", how much it must store per recipient, and
  how a paper/steel backup is laid out. The seed stays a normal 32 bytes (ML-DSA and HIDE both
  derive the keys from a seed), so *backup* size does not grow; it is the *displayed and exchanged*
  key material that grows. -- Seed/derivation: **VERIFIED** for HIDE (one 32-byte seed,
  `spec/identity/hide-profile.md`, in-repo) and for ERC-8441 (a 128-byte seed expands to the spending
  key, ECDH viewing key and ML-KEM seed).

---

## 7. The three most decision-relevant numbers

1. **A single PQ signature costs ~54x the bytes of Ed25519.** ML-DSA-65 is 1952-byte public key +
   3309-byte signature = 5261 bytes for one spend, versus 96 bytes for Ed25519 (a ~54.8x footprint
   increase); the hybrid Ed25519+ML-DSA-65 used by UVO/HIDE is 5357 bytes (~55.8x). Source: byte
   sizes from https://openquantumsafe.org/liboqs/algorithms/sig/ml-dsa.html and FIPS 204
   (https://csrc.nist.gov/pubs/fips/204/final), hybrid sizes from `spec/identity/hide-profile.md`
   (in-repo) -- all VERIFIED; the multipliers are arithmetic on them.

2. **SLH-DSA is not usable for a per-transaction signature: its signing cost is ~550-8000x Ed25519
   and its signature is 7856-49856 bytes.** Source: Cloudflare CPU table (signing 8000x for
   SLH-DSA-128s, 550x for 128f; https://blog.cloudflare.com/pq-2024/, 2024-03-05) plus FIPS 205
   sizes (https://csrc.nist.gov/pubs/fips/205/final) -- VERIFIED. ML-DSA is the only standardised PQ
   signature cheap enough to sign every transaction.

3. **A PQ stealth address (ML-KEM-768 based) costs a 1250-byte meta-address and a ~1122-byte
   announcement per payment, and protects the announcement layer only -- spending stays classical
   until migrated.** Source: ERC-8441, https://ercs.ethereum.org/ERCS/erc-8441 (spec text; drafted
   2025-10-09; accessed 2026-12-13) -- VERIFIED. This is the concrete byte and scope cost of
   post-quantum privacy for receiving, and it is the number that most constrains a stealth-address
   design.

---

## Sources (all accessed 2026-12-13)

- NIST FIPS 204 landing page (ML-DSA, published 2024-08-13): https://csrc.nist.gov/pubs/fips/204/final
- NIST FIPS 205 landing page (SLH-DSA, published 2024-08-13): https://csrc.nist.gov/pubs/fips/205/final
- NIST IR 8547 (Transition to PQC; IPD 2024-11-12, Final 2026-10-27): https://csrc.nist.gov/pubs/ir/8547/final
- Open Quantum Safe `liboqs` ML-DSA sizes: https://openquantumsafe.org/liboqs/algorithms/sig/ml-dsa.html
- Open Quantum Safe `liboqs` SLH-DSA sizes: https://openquantumsafe.org/liboqs/algorithms/sig/slh-dsa.html
- Open Quantum Safe `liboqs` ML-KEM sizes: https://openquantumsafe.org/liboqs/algorithms/kem/ml-kem.html
- Cloudflare, "The state of the post-quantum Internet" (2024-03-05): https://blog.cloudflare.com/pq-2024/
- Cloudflare, "NIST's first post-quantum standards" (2024-08-20): https://blog.cloudflare.com/nists-first-post-quantum-standards/
- David Adrian, "Post-quantum cryptography is too damn big" (2024-03-22): https://dadrian.io/blog/posts/pqc-signatures-2024/
- ERC-8441, Hybrid post-quantum stealth address scheme: https://ercs.ethereum.org/ERCS/erc-8441 (discussion: https://ethereum-magicians.org/t/erc-8441-hybrid-post-quantum-stealth-address-scheme/29923)
- Raptor, ePrint 2018/857: https://eprint.iacr.org/2018/857
- MatRiCT, ePrint 2019/1287 (ACM CCS 2019): https://eprint.iacr.org/2019/1287
- Efficient Linkable Ring Signatures, ePrint 2024/553 (ESORICS 2024) and Springer chapter 10.1007/978-3-031-70903-6_22
- DualRing-PRF, ePrint 2024/985 (ACISP): https://eprint.iacr.org/2024/985
- ChipmunkRing, arXiv 2510.09617 (2025-09-17): https://arxiv.org/abs/2510.09617
- tevador, "Zero-cost post-quantum mitigations for Seraphis" (Monero): https://gist.github.com/tevador/23a84444df2419dd658cba804bf57f1a
- Monero CCS, "Research post-quantum strategies for Monero" (Insight, 2020): https://ccs.getmonero.org/proposals/research-post-quantum-monero.html
- StarkWare, "Why Starknet's proving layer is post-quantum": https://quantum.starkware.co/architecture
- In-repo: `spec/identity/hide-profile.md` (UVO's HIDE hybrid suite, pin `=0.10.0`).

## Next step

This file is the evidence base only. The decision it informs -- which PQ signature, which PQ
privacy primitive, and whether a hybrid is kept for the signature path -- requires a separate
design note that weighs (a) ML-DSA per-transaction signing, (b) one lattice ring signature or a
hash-based ZK proof for anonymity, and (c) a KEM-based stealth address as in ERC-8441. The three
numbers in section 7 are the inputs that note must start from.
