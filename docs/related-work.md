# UVO — Related work

UVO does **not** claim to invent value, ownership, consensus, identity or payments. Every
mechanism it composes has strong prior art, and this document positions each one: what the
system is, what UVO takes from it, and what UVO does differently. It is **UVO-0011 in
spirit** (the monetary-models and settlement space), extended to the whole composition the
specification assembles.

Sources: `../research/web-research.md` (primary-source dossier, per-claim `VERIFIED` /
`EXPECTED` tags) and `../research/axiom-inventory.md`. The synthesis that draws the decision
out of that evidence is `01-research-synthesis.md`. Where a claim below rests on a source that
was not fetched this pass, the dossier marks it; this document inherits that caution and does
not upgrade an `EXPECTED` claim to a fact.

The through-line: UVO is **monetary-neutral** (no unit is mandated — UVO-0011), **domain-independent**
(no single chain or chain family is mandated — UVO-0010), and **deterministic** (`F(S,T)=S'` reads
no clock, no network and no environment — UVO-0005b). Each system below is either a component UVO
consumes, a component UVO profiles, or a neighbour UVO already lives beside.

---

## Bitcoin

**What it is.** The first working digital-scarcity ledger: an unspent-transaction-output
(UTXO) model secured by proof-of-work, where value lives in immutable outputs that are
consumed whole, and double-spend is prevented by global PoW ordering (Nakamoto, 2008).

**What UVO takes.** The object-centric discipline — value as discrete, once-spendable
outputs rather than a mutable balance — and the premise that authoritative state is the set
of *live objects* (UVO-0006). "A UVO Object is spendable once" is a direct descendant of the
UTXO idea.

**What UVO does differently.** UVO is monetary-neutral (UVO-0011) and standardises neither
proof-of-work nor any single consensus; Bitcoin's PoW ordering is one legal instantiation of
UVO-0007, not the specification. UVO abstracts value across assets and domains (UVO-0010) and
separates the economic instruction set (UVO-0005) from whatever mechanism finalises it.

## Ethereum

**What it is.** The account-based world-state machine: a mutable global key–value state, the
EVM for arbitrary programmable transitions, and global ordering of every transaction.

**What UVO takes.** The demonstration that a small, well-specified transition language enables
general economic applications, and the entire ERC token lineage (below) that grew on top of it.

**What UVO does differently.** UVO mandates no VM and no global account state. It defines a
small **deterministic** instruction set with no floats and no external reads (UVO-0005,
UVO-0005b) and an object model with explicit owned-vs-shared classes (UVO-0006), so
owned-object transitions need no global ordering — closer in spirit to Sui than to Ethereum's
per-account sequencing.

## Sui

**What it is.** An object-centric ledger: every asset is a first-class object with a globally
unique id and explicit ownership (`address-owned`, `immutable`, `shared`, party, wrapped);
object references are `(id, version, digest)` authenticated views; contents serialise under a
deterministic codec (BCS). Its defining split is that **owned** objects execute in parallel
without global consensus while **shared** objects go through consensus (Narwhal/Bullshark,
later Mysticeti).

**What UVO takes.** The owned-vs-shared distinction as a first-class property of an object
class (UVO-0006) and the versioned-object/authenticated-view idea; both map onto UVO's
`ValueObject`/`State`/`Transition` vocabulary.

**What UVO does differently.** Sui mandates its own consensus protocol and its own Move
language; UVO standardises neither. UVO requires *properties* (finality, no double-spend —
UVO-0007) and leaves the consensus open, is monetary-neutral across many domains (UVO-0010)
rather than being one chain, and adds the authority layer (mandates, UVO-0009) Sui leaves to
application code.

## Corda

**What it is.** A permissioned DLT whose **states** are immutable objects consumed and produced
by transactions (a UTXO-like model, not mutable balances); **notaries** provide uniqueness
consensus against double-spends while validation happens only among the parties involved, so
not every participant sees every transaction.

**What UVO takes.** The state/notary separation — validation by the interested parties, finality
(uniqueness) by a notary — and the privacy insight that global broadcast is not necessary for
correctness.

**What UVO does differently.** Corda is a specific permissioned platform with its own stack;
UVO is a transport-neutral specification that treats finality as a property each **domain**
proves (UVO-0007) and then composes across domains (UVO-0015). Corda's notary is one way to
satisfy UVO-0007, not the definition of it.

## Interledger / ILPv4

**What it is.** The closest prior art for connecting independent economic domains: a layered
stack (Application → STREAM transport → ILP → link → ledgers) in which **connectors** route
value across ledgers with **Prepare/Fulfill/Reject** packets and hashed-timelock agreements
(HTLA) give multi-hop atomicity. Settlement itself happens *outside* Interledger; in-flight
balances between peers are settled periodically off-ledger.

**What UVO takes.** The template for interoperability between independent settlement spaces:
conditional forwarding, packet-based exchange, and a clear layering between transport and
settlement.

**What UVO does differently.** Interledger explicitly does **not** enforce finality per packet —
hashlocks are not enforced by the ledger. UVO's P0 is precisely that gap: per-domain finality
proofs and cross-domain duplication prevention with replay binding to
`(domain, chain, entrypoint)` (UVO-0012, UVO-0015). UVO treats ILP-style routing as a transport
profile beneath its settlement guarantees, not as the guarantee itself.

## ERC-20 (fungible tokens)

**What it is.** The Ethereum fungible-token interface — balances of one indivisible unit class,
transferable and comparable.

**What UVO takes.** The fungibility discipline: quantities are comparable only within one asset
class (glossary `AssetClass`, INV-14), and an amount of that class is the unit of transfer.

**What UVO does differently.** ERC-20 is a per-chain contract ABI; UVO is chain-neutral and
standardises no ABI. Asset-class separation is a core spec object (UVO-0001, UVO-0006), not an
application convention, and fungible value is one case of one object model rather than its own
standard.

## ERC-721 (non-fungible tokens)

**What it is.** The Ethereum non-fungible-token standard: individually identified, unique items
with per-token ownership.

**What UVO takes.** The notion that value can be individually identified and not interchangeable
— the `ObjectId` alongside the `Quantity`.

**What UVO does differently.** UVO expresses fungible and non-fungible value in **one** object
model under an asset-class namespace (UVO-0006) that is asset- and domain-neutral, without a
chain-specific interface.

## ERC-3525 (semi-fungible tokens)

**What it is.** A "value object" token with a *slot*: fungible units within a slot that are
also individually identified — the closest existing ERC to the literal phrase "value object".

**What UVO takes.** The insight that a value object can be simultaneously fungible within a
class and individually named, which matches UVO's `(asset class, quantity)` object with an
`ObjectId`.

**What UVO does differently.** ERC-3525 is bound to ERC-721 machinery on Ethereum; UVO defines
the value object independently of any chain and adds what ERC-3525 lacks — signed authority
(mandates, UVO-0009), encumbrance/locks (UVO-0006) and cross-domain settlement (UVO-0012).

## ERC-4626 (tokenised vaults)

**What it is.** The Ethereum standard interface for yield-bearing vault shares: a claim on a
pool of underlying value, with a standard deposit/withdraw surface.

**What UVO takes.** The recognition that value can be a **claim** on a pool and that such claims
need a standard, inspectable interface.

**What UVO does differently.** ERC-4626 is a per-chain ABI for one vault pattern. UVO keeps
accounting abstract (`Assets = Liabilities + Equity`, UVO-0018b) and leaves yield, vaults and
derivatives to domain profiles instead of baking a vault interface into the core.

## W3C DID Core

**What it is.** *Decentralized Identifiers (DIDs) v1.0* — a W3C Recommendation (19 July 2022):
a `did:` URI plus a method-specific id, a document of verification methods, and the
verification relationships `authentication`, `assertionMethod`, `keyAgreement`,
`capabilityInvocation`, `capabilityDelegation`; the spec treats rotation and revocation as the
only universal continuity mechanisms and warns they must be resolved *as of signing time*.

**What UVO takes.** The web-interoperability identity vocabulary and the idea that the *same*
key may carry different authority per relationship (assertion vs capability invocation) — a
useful bridge where UVO must speak to the W3C ecosystem.

**What UVO does differently.** UVO's identity is not a DID document: it is HIDE's hash-linked
log of device events, with authority evaluated **at the log position where an entry appears**
(UVO-0003, UVO-0004). DID/VC are adopted only as an interop profile where real web interop is
needed; UVO deliberately does not re-implement DID key rotation, and it names the key↔person
binding as an open gap rather than claiming it solves it.

## W3C Verifiable Credentials 2.0

**What it is.** *Verifiable Credentials Data Model v2.0* — a W3C Recommendation (15 May 2025):
issuer/holder/subject, `credentialSchema`, `credentialStatus` (BitstringStatusList), secured via
Data Integrity 1.0 or VC-JOSE-COSE (both REC 15 May 2025), with SD-JWT and BBS for selective
disclosure. The specs warn that long-lived identifiers and linkable status lists defeat the
unlinkability the cryptography offers.

**What UVO takes.** Credentials as signed, scoped, revocable statements — the model behind UVO
mandates — plus the lessons on revocation without per-credential "phoning home" and on the
limits of unlinkability.

**What UVO does differently.** A VC asserts that a claim is *true*; a UVO mandate asserts
*authority to move value* and is bounded by spend, expiry, a recipient allow-list and
revocation, enforced deterministically (UVO-0009, UVO-0005b). VC 2.0 **§5.9 ("Authorization")**
is explicit that the spec does *not* supply an authorization framework; UVO's mandate **is** that
framework (UVO-0009 §8.1). VC is an interop profile for UVO, not its authority model; a
JSON-LD/VC surface canonicalises with **RDFC-1.0** (`https://www.w3.org/TR/rdf-canon/`), not CBOR.

## HIDE

**What it is.** The identity and cryptography layer UVO consumes: a hash-linked log of signed
device events, hybrid signatures (Ed25519 + ML-DSA-65), hybrid KEM (X25519 + ML-KEM-768 via
X-Wing), deterministic CBOR, transparency *verifiers*, and a 36-function C ABI with nine SDKs —
pinned at **0.10.0**.

**What UVO takes.** HIDE is reused **verbatim** as UVO's identity and primitive layer
(UVO-0004): the identity log, hybrid signatures, the crypto container, deterministic CBOR and
the transparency verifiers. UVO adds **no** cryptographic primitive.

**What UVO does differently.** HIDE has no authorization, capability, mandate or spending model,
no transparency *service/operator/witness* (only verifiers), and no key↔person binding
(`../research/hide-inventory.md`). UVO adds exactly those: mandates (UVO-0009), economic objects
(UVO-0006), the instruction set (UVO-0005) and domains (UVO-0010). Identity is device-keyed and
log-ordered; value ownership is derived on top.

## ISO 20022

**What it is.** The ISO standard for financial-messaging semantics (payments, securities, cards)
— the vocabulary the global banking system is converging on for cross-border and high-value
payments.

**What UVO takes.** The settlement-domain vocabulary: where UVO value touches real banking rails,
UVO transfer semantics should map to ISO 20022 message meaning (for example `pacs.008`), not
merely to bytes on a ledger.

**What UVO does differently.** ISO 20022 is message syntax/semantics, not a state model or a
finality mechanism. UVO is a state-transition specification and treats ISO 20022 as a
settlement-domain profile — one target it can express into — rather than its core.

## Hyperledger

**What it is.** The umbrella of permissioned DLT frameworks and identity tooling (Fabric, Besu
for platforms; Aries and AnonCreds for credentials and selective disclosure).

**What UVO takes.** Practical permissioned-deployment experience (Fabric's channels and
private data inform UVO's domain separation — UVO-0010), and Aries/AnonCreds as prior art for
credential and selective-disclosure handling.

**What UVO does differently.** Hyperledger is a set of platforms; UVO is an
implementation-neutral specification that any of them could implement. Hyperledger projects are
candidate **profiles/targets** for UVO, not competitors.

## Fnality

**What it is.** A system for wholesale settlement in central-bank money across distributed
ledgers (synchronised RTGS), settling peer ledgers in a genuinely final asset.

**What UVO takes.** The model of settling across ledgers in a **final** settlement asset, and
the payoff of a settlement-domain profile whose underlying asset is central-bank money.

**What UVO does differently.** Fnality is a specific permissioned wholesale-settlement system
in a specific asset; UVO is monetary-neutral (UVO-0011) and defines how *any* domain —
Fnality-style or not — proves finality and prevents cross-domain duplication (UVO-0015). A
Fnality-like system is one place UVO's settlement rules could be instantiated.

## AP2 — Google Agent Payments Protocol

**What it is.** An open agent-payments protocol announced 16 September 2025 with 60+ partners.
Its trust primitive is the **Mandate** — a tamper-proof, cryptographically signed digital
contract signed via verifiable credentials — with an **Intent Mandate** (human-present) and a
**Cart Mandate** (delegated), producing a non-repudiable intent→cart→payment audit trail. It
extends the A2A and MCP protocols.

**What UVO takes.** The mandate-as-signed-contract model and the human-present vs delegated
distinction — UVO-0009 profiles exactly this and compares itself to it.

**What UVO does differently.** AP2 is payments-centric and bound to the A2A/MCP trajectories and
specific payment rails. UVO's mandate is a general authority object over *any* value transition
(UVO-0009), monetary-neutral and domain-independent. UVO either profiles AP2 or bridges to it;
UVO-0009 must justify any divergence rather than reinvent silently.

## x402 (Coinbase)

**What it is.** An open, HTTP-native payments standard that revives the HTTP **402 Payment
Required** status: a server adds middleware, an unpaid request receives `402`, the client pays
(stablecoins first) and retries. It is network-neutral, charges zero protocol fees, and is now
hosted by a Linux Foundation–backed x402 Foundation.

**What UVO takes.** The inspectable, transport-level pay-per-request pattern as a candidate
transport for agent-to-agent micropayments beneath a UVO settlement profile.

**What UVO does differently.** x402 is a request/pay substrate, not a value, authority or
finality model. UVO composes x402 *underneath* a mandate (UVO-0009) and cross-domain finality
(UVO-0015), so "the request paid" is not confused with "the value settled".

## ERC-4337 (account abstraction)

**What it is.** Ethereum account abstraction (Final): a `UserOperation` in a separate mempool,
bundlers calling `handleOps` on a singleton `EntryPoint`, paymasters, factories, and
`validAfter`/`validUntil` validity ranges plus arbitrary validation logic — the substrate for
scoped, time-bounded, session-key-like authority, with signatures bound to `chainid` and the
`EntryPoint` to prevent cross-chain replay.

**What UVO takes.** Scoped, time-bounded authority as the shape of an agent mandate (validity
ranges, spend limits) and the discipline of binding a signature to the domain/entrypoint to
defeat replay.

**What UVO does differently.** ERC-4337 lives on Ethereum and grants authority through contract
validation. UVO defines mandates **natively and deterministically** (UVO-0009, UVO-0005b) and
makes domain-binding part of the **canonical signed payload** (UVO-0002) rather than an EIP
convention layered on a chain.

## NIST FIPS 203 / 204 / 205

**What it is.** The first three finalised post-quantum standards, all published 13 August 2024:
**FIPS 203** ML-KEM (key encapsulation), **FIPS 204** ML-DSA (digital signature) and **FIPS 205**
SLH-DSA (hash-based signature). HIDE uses ML-KEM-768 and ML-DSA-65.

**What UVO takes.** The post-quantum primitives — consumed **through HIDE**, not reimplemented —
with an explicit signature-suite/algorithm registry and a version field so a scheme can be added
or retired without a wire-format break (suite 1 = hybrid Ed25519 + ML-DSA-65).

**What UVO does differently.** UVO standardises neither the algorithms nor their hybrid combiner;
The standardised hybrids known today (RFC 10024 / RFC 9954 → `X25519MLKEM768`, with SP 800-227 for
KEM combiners) cover **key agreement and KEM**, **not** an Ed25519 + ML-DSA *signature* combiner:
suite 1's signature combiner is **HIDE/UVO's own construction**, presented as a profile with an
agility path, never as the standard (UVO-0004 §3.3). UVO states plainly that current Rust PQC
crates are unaudited. Post-quantum agility is a spec obligation, not a lock-in.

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

## MiCA (Regulation (EU) 2023/1114) — with TFR

**What it is.** The EU *Markets in Crypto-Assets Regulation*, whose taxonomy splits crypto-assets
into **ART** (asset-referenced tokens), **EMT** (e-money tokens) and other crypto-assets, with a
CASP authorisation regime; the **Transfer of Funds Regulation (EU) 2023/1113** ("travel rule")
adds originator/beneficiary information duties on transfers.

**What UVO takes.** The regulatory perimeter as an explicit **governance input**: a UVO unit aimed
at EU users could fall inside EMT/ART or the "other crypto-assets" perimeter with transfer
information duties. That is why UVO stays monetary-neutral and states **no** monetary policy chosen
(UVO-0011).

**What UVO does differently.** MiCA regulates issuers, issuance and CASPs; UVO issues nothing and
references no value, mandating no unit by design (decision D9: no token, no mainnet, no custody in
Genesis). Any unit built *on* UVO must pass through UVO-0011 and governance, not the core spec.

---

## Axiom as prior art, NOT a dependency

**What it is.** Axiom is the transactional write gate for coding agents: a per-tool-call **gate**
(allow/deny/ask/warn, deterministic, no LLM in the decision path) plus a per-change-set
**pipeline** — `Plan → content-addressed Manifest → deterministic checks → hash-gated two-phase
apply → journal/attestation`.

**Why UVO cites it.** Axiom's abstractions map directly onto UVO's "verified state transition":
**content-addressed commitments** (a `Manifest` is `sha256(JCS(body))`), **fail-closed
deterministic authorization**, a **hash-gated two-phase apply** with a pre-image check, a
**hash-chained journal**, and DSSE/in-toto attestation. These are the same ideas UVO needs for
`Valid(S,T)` and for an auditable apply.

**Why it is prior art and not a dependency.**

- **The code is not portable.** Axiom is TypeScript/Node (the only Rust is a std-only native side
  client for the gate daemon, with no FFI and no reusable core); UVO is a Rust reference
  implementation. `../research/axiom-inventory.md` §5 `VERIFIED`.
- **No economic semantics.** Axiom gates *file writes and shell commands*; it has no notion of
  value, ownership, assets or settlement.
- **Single-operator and local.** Axiom has no replication, no multi-party trust model and no
  consensus; UVO's domain/finality questions (UVO-0007, UVO-0010, UVO-0015) are outside its scope.
- **Licence differs.** Axiom is **MIT**; UVO is **Apache-2.0**. Citing the ideas is unaffected;
  reusing text or code would be a licence question UVO does not need to raise.

UVO therefore credits Axiom's ideas and adopts none of its code. It also notes, from the
inventory, that Axiom's own `AGENTS.md` is an unfilled stub and its ADR process is brand new
(`docs/adr/` holds a single file) — UVO must not depend on artefacts that are themselves
incomplete.

---

## The UVO niche

The ecosystem is rich but **partitioned**: there is transport (**Interledger**), identity and
credentials (**W3C DID/VC**, **HIDE**), object ledgers (**Sui**, **Corda**), agent payments
(**AP2**, **x402**, **ERC-4337**), token standards (**ERC-20/721/3525/4626**) and settlement
systems (**Fnality**, **ISO 20022**). Each solves its slice well — and none of them composes the
others under a single neutral standard.

What does **not** yet exist is a single, **monetary-neutral, domain-independent specification**
that composes (1) identity, (2) an object/value model, (3) an economic instruction set,
(4) cross-domain finality proofs and (5) agent mandates into one coherent whole. That composition
is **UVO's contribution** — and every one of those five components has strong prior art it must
cite and profile rather than reinvent. The bet is not a new primitive; it is the *interface
between* primitives that today do not meet: an identity that owns value (HIDE + UVO-0003/0004),
an object model with a decided owned-vs-shared split (Sui, Corda → UVO-0006), a deterministic
instruction set (UVO-0005/0005b), finality that survives crossing a domain boundary (Interledger's
gap → UVO-0012/0015), and authority that a model cannot hold implicitly (AP2/ERC-4337 → UVO-0009),
all under a specification that mandates no currency (UVO-0011).

If UVO is to be accused of anything, let it be of *composition*, not of reinvention — and the
list above is the citation set that keeps that true.
