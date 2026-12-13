# The private-cash programme -- decision input

- **Prepared:** 2026-12-13, at the owner's request: a digital cash system that is
  better than Bitcoin, post-quantum by design, and private beyond Monero, with
  client applications on every desktop and mobile platform, published in the
  stores.
- **Standing:** this is **decision input, not a decision**. It endorses no
  mechanism, commissions nothing, and satisfies no legal step. The owner decides;
  each decision is then recorded as a `GD-` row with a record under
  `docs/decisions/` (the convention in `governance/README.md`).
- **Evidence:** six research files, each with its sources and its
  VERIFIED/UNCERTAIN tags. This document does not repeat their citations; it
  states what they measured and what follows.

| File | What it settles |
|---|---|
| `research/2026-12-13-monero-and-privacy-frontier.md` | what Monero does today, how strong it really is, what it is replacing the ring with, and what "superior" would have to mean |
| `research/2026-12-13-post-quantum-ledger-crypto.md` | PQ signature sizes and costs, PQ anonymity's real maturity, PQ stealth addresses, and what a hybrid signature does and does not buy |
| `research/2026-12-13-consensus-and-scaling-options.md` | what Bitcoin commits to, the alternatives and their costs, and the throughput arithmetic under heavy signatures |
| `research/2026-12-13-eu-regulation-for-privacy-assets.md` | the article-level EU rules, the enforcement record, and the developer/issuer/operator line |
| `research/2026-12-13-client-app-surface-and-stores.md` | the client components, per-platform constraints, and each store's crypto and wallet policy |
| `research/2026-12-13-pre-bitcoin-lineage-and-features-to-subsume.md` | the pre-Bitcoin lineage, what Bitcoin did and did not solve, ecash in 2026, and the failure precedents |

## The three goals pull against one another

This is the honest core of the request, and it is the first thing to decide,
because the answer to it constrains everything else.

1. **Privacy beyond Monero** means no observer can link a payment, which in the
   EU collides with the rule that makes the asset unlistable.
2. **Distribution in the stores** means a company account, store review, and a
   wallet that talks to a user's own node - all of which are possible, but only
   for software that does not itself break the store's own rules.
3. **A currency people can use** means access to an exchange or a payment
   service, which is where the EU rules bite hardest.

**Measured, not assumed.** Monero's own research lab published in 2025 that at
ring size 16 an adversary's best guess at the real spend is about **1 in 4.2**
rather than 1 in 16, and the project's plan of record is to replace rings
entirely with full-chain membership proofs (anonymity set "from 16 to
100,000,000", Curve Trees, no trusted setup). "Superior to Monero" therefore
means beating a moving target, not today's ring - and the file that says so is
the project's own.

## The decisions, as separable axes

Each axis can be chosen on its own; they are not one bundle. For each: the
options that exist, the property each protects, and what it costs.

### 1. Where the programme lives

- **A separate programme that consumes UVO's specification** (a new repository).
  UVO stays a specification and keeps issuing nothing, which its own `AGENTS.md`
  requires; the cash system is the deployment programme.
- **Inside UVO as a new specification series plus a reference implementation.**
  Faster to start, but it puts issuance-shaped work inside a repository whose own
  rules forbid it, and the separation is what keeps UVO auditable as a spec.
- Cost of the first: one more repository to maintain. Cost of the second: the
  repo's own invariant has to be rewritten, and a reviewer can no longer tell the
  standard from a deployment.

### 2. The anonymity mechanism -- the central technical choice

| Option | Property it protects | What it costs |
|---|---|---|
| **Blind-signature ecash** (Chaumian: Cashu, Fedimint and relatives) | Unlinkability by construction, and it is **structurally post-quantum-agnostic** - blinding does not depend on a hardness assumption that a quantum computer breaks | The mint sees the spent coins; users must trust the issuer (or a federation of them) not to link and not to inflate. This is DigiCash's problem, deliberately reintroduced |
| **Ring signatures** (Monero's design) | No issuer, no trusted setup, battle-tested | The realised anonymity set is what the attacks above measure; and **post-quantum ring/linkable ring signatures are research-grade**, so a PQ version is not available today at practical size |
| **Shielded pool with a transparent ZK proof** (hash-based/STARK) | Strong anonymity set, no trusted setup, and a PQ-viable proof system exists | Proving cost and transaction size are large; the engineering surface (circuits, witnesses) is the biggest of the three |
| **A hybrid: ecash for payments, a shielded or ring layer for settlement** | Best privacy for the common case, a trustless fallback for large settlement | Two mechanisms to build and audit, and the boundary between them leaks if it is not uniform |

The post-quantum requirement is what makes this a real choice rather than a
preference: **a hybrid classical+PQ signature buys quantum resistance for
authentication and nothing at all for privacy** - the anonymity mechanisms that
rest on Diffie-Hellman or on pairings break under a quantum adversary, and the
research file measures that explicitly.

### 3. The settlement and consensus layer

- **Proof of work, Bitcoin-shaped**: proven, permissionless, no bootstrapping
  trust; costs energy, and the arithmetic says a hybrid PQ signature per input
  lands a Bitcoin-shaped block near **1 transaction per second** (the limit is
  4,000,000 weight units, and the signature is ~5.3 KB).
- **Proof of stake or BFT finality**: fast finality, negligible energy; adds
  slashing, a quorum assumption, and a weak-subjectivity bootstrap step.
- **No new chain at all**: the ecash federation *is* the ledger, and settlement
  between federations uses existing chains. Cheapest to build, weakest claim to
  be "a currency".

### 4. The privacy-versus-listability fork

This is the decision with the highest legal consequence, and it is a design
choice, not a legal opinion:

- **Absolute privacy**: nobody, ever, can link a payment. Measured consequence:
  a MiCA trading platform may not admit an asset with an "inbuilt anonymisation
  function" unless holders and their transaction history can be identified
  (Regulation (EU) 2023/1114, Article 76(3)), and from 10 July 2027 banks and
  crypto-asset service providers are barred from accounts that anonymise
  transactions "including through anonymity-enhancing coins" (Regulation (EU)
  2024/1624, Article 79). Access would come only from self-custody and
  peer-to-peer exchange.
- **Recoverable privacy**: the same privacy by default, plus a way for a holder
  to disclose their own history voluntarily (a view key, or an "exchange
  address" of the kind Lelantus Spark added). This is what keeps a path to
  listing and to ordinary users, and it is strictly weaker than the first option
  against a determined observer with the disclosure.
- **The middle**: absolute privacy for small amounts and a disclosable path above
  a threshold. More design work, and the threshold itself becomes the attack.

### 5. Identity

- **Self-custody only, no accounts of any kind**: maximum privacy; the failure
  precedents (e-gold, Liberty Reserve) both died on the identity axis rather than
  on cryptography.
- **An opt-in unlinkable credential**: prove an attribute once, spend
  pseudonymously afterwards (Chaum's own 1985 construction). Keeps the door open
  to regulated venues without an account graph.
- **Full KYC**: incompatible with the stated goal; it is listed only to be
  explicit that it is the third option.

### 6. The client surface and the order of shipping

Measured: a non-custodial wallet may be **an individual developer's app on
Google Play** (the Financial Features Declaration has a "non-custodial software
wallet" option), but Apple requires an **organisation** account for anything
storing virtual currency (Guideline 3.1.5(i)), and the Microsoft Store requires a
**Company** account for an app handling private keys (policy 10.8.3). A
Monero-only non-custodial wallet is live on the App Store today, so this is
possible - it is a matter of the account structure and of the app's own
behaviour, not of a ban on privacy coins in the store policies.

Order options: desktop (Tauri) + Android first; iOS first; a node and CLI first.
The hardest platform is iOS (organisation-only, App Transport Security against a
user-run node, no background daemons, encryption-export declaration).

## What is not settled by the research

- The size and cost of a **post-quantum** anonymity primitive at production
  parameters: the published lattice ring signatures are research-grade, and the
  transparent-proof route is viable but unmeasured on our side.
- Whether a federation of mints can be made accountable without reintroducing a
  single point of linking.
- What a Romanian/EU lawyer answers on the developer/issuer/operator line, and
  whether any of the designs above can be offered at all.

## What can be built before any of these decisions

Honest and useful: the **specification and the cryptographic core** are decidable
now, because they are the same work under every option above - a PQ signature
profile, a canonical encoding, a blind-signature core with verifiable issuance,
and a testnet. What must wait: issuing anything, offering any service, or
promising any store listing.

## Done-means for the programme

1. Each axis above is decided and recorded as a `GD-` row with a record file.
2. The chosen anonymity mechanism has a written specification with its threat
   model, including an explicit statement of what it does not hide.
3. A testnet runs the chosen design end to end, with the post-quantum profile in
   place and the measured transaction size and cost published.
4. Counsel's answer on the developer/issuer/operator line is on file before
   anything is issued, offered or listed.
5. Client applications exist per platform in the agreed order, with the store
   account structure that platform requires.
