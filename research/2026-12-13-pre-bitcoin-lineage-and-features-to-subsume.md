# Pre-Bitcoin digital-cash lineage and the features a successor would subsume

Status: research evidence base. This document is a historical and feature inventory,
NOT a recommendation. Every claim is tagged VERIFIED (the original paper or the
project's own documentation was read) or ASSUMED/UNCERTAIN (secondary source,
memory, or inference). No date or attribution here was invented; where a date could
not be confirmed from a primary source it is marked.

Repository: E:\gh\uvo (UVO, the reference implementation of a deterministic
value-object specification). Audience: the owner, deciding what a new programme
that "precedes Bitcoin" would have to beat.

Method: fetch and read the primary documents (the papers and the projects' own
sites). Where a primary document could not be retrieved, the claim is downgraded to
ASSUMED and the reason is stated. All fetches recorded here are dated 2026-12-13.

## Table of contents

1. The pre-Bitcoin digital-cash lineage
2. What Bitcoin solved, precisely, and what it did not
3. What a blind-signature (Chaumian) layer still offers in 2026
4. Features worth subsuming from other chains, each with its trade-off
5. The design space as separable decisions
6. Honest precedents of failure
7. Source list

---

## 1. The pre-Bitcoin digital-cash lineage

Each entry states what it solved, what it did not, and why it stopped.

### 1.1 Chaumian ecash and DigiCash (blind signatures)

**The mechanism.** David Chaum's "Blind Signatures for Untraceable Payments"
(CRYPTO '82, 1982) introduced the blind signature: a bank signs a value without
seeing it, so the resulting token is unlinkable to the withdrawal. This gives
*issuer-unlinkability* -- the bank cannot connect the deposit to the withdrawal --
which is a stronger and structurally different privacy property than a
transaction-graph obfuscation. The 1982 paper's existence, author and year are
VERIFIED by citation (its corpus is named in the Ethereum whitepaper's history
section and the Bitcoin-whitepaper lineage, both read this session); the 1982 text
itself was not retrievable (the Nakamoto Institute library page returned HTTP 404),
so its exact wording is ASSUMED.

The mechanism in full was read in the companion paper: David Chaum, "Security
Without Identification: Card Computers to Make Big Brother Obsolete",
Communications of the ACM, vol. 28 no. 10, October 1985, pp. 1030-1044
(https://nakamotoinstitute.org/library/security-without-identification/). STATUS:
**VERIFIED**. Chaum's own words: "The new-approach payment systems are based on an
extension of digital signatures, called blind signatures", explained with the
carbon-paper envelope; the bank "cannot know which envelope the slip was in ...
More generally, the bank cannot determine which withdrawal corresponds to which
deposit -- the payments are untraceable." He calls the guarantee "unconditionally
untraceable", resting on the randomness of the blinding factor rather than on a hard
problem in a group. Two failure modes are named in the same paper: double-deposit,
answered by a list of already-deposited note numbers plus expiry dates; and
counterfeiting by forged bank signatures, resting on the digital-signature hardness
-- "no proofs of security are known for these cryptographic codes, but nor are any
feasible attacks."

**The system.** Chaum founded DigiCash (1989/1990) and deployed ecash; the first
public deployment was with Mark Twain Bank in the United States in 1995. STATUS:
founding year and the Mark Twain deployment are **ASSUMED** (secondary sources);
they were not confirmed from a primary DigiCash document this session.

**What it solved.** Unlinkable payment: payer, payee and bank cannot be linked by
the ledger. Chaum's design also anticipated policy controls: note numbers let the
*payer* choose to allow tracing (to make stolen notes worthless and to deter illicit
payments) while by default the flows stay unlinkable. STATUS: **VERIFIED** (1985
paper).

**Why it failed.**

- *The double-spend problem.* A bearer ecash token is a string of bits; nothing
  stops the holder from spending it twice before either merchant deposits. DigiCash
  solved this by **online verification**: every merchant had to clear each coin with
  the bank at spend time. That works, but it makes the bank a synchronous
  bottleneck and a single point of both failure and trust. STATUS: **VERIFIED** as
  the general architecture of Chaumian ecash; **ASSUMED** as to the exact DigiCash
  deployment detail.
- *The issuer-trust problem.* The money is a liability of the issuing bank. If the
  issuer defaults, freezes or censors, the tokens are worthless; there is no
  settlement layer underneath. STATUS: **VERIFIED** by construction (the token is a
  bank liability). The Ethereum whitepaper (history section, read 2026-12-13)
  records the same era-wide verdict: the 1980s/90s anonymous e-cash protocols,
  "mostly reliant on a cryptographic primitive known as Chaumian blinding, provided
  a currency with a high degree of privacy, but the protocols largely failed to gain
  traction because of their reliance on a centralized intermediary."
- *Commercial failure.* DigiCash sought bank partners and could not hold them (a
  reported deal with Microsoft/Mark Twain did not close); it filed for bankruptcy in
  1998. STATUS: **ASSUMED** (secondary sources); the exact bankruptcy date and the
  failed-partner account were not confirmed from a primary document.

**The lesson that survives.** Blind signatures are *structurally* post-quantum-
agnostic (see section 3): the blindness property does not rely on discrete-log
hardness of a group that a quantum computer could break, only on the signing
primitive. The two unsolved problems -- double-spend and issuer trust -- are exactly
the two things a distributable settlement layer must supply.

### 1.2 Hashcash (Adam Back) and the proof-of-work lineage

**The mechanism.** Hashcash (Adam Back) is a proof-of-work stamp: find a nonce so
that a hash has a required number of leading zero bits. Its purpose was not money
but *denial-of-service cost*: make sending email cost a small computable amount, and
the sender cannot forge the cost. STATUS: mechanism and author **VERIFIED** via the
Bitcoin whitepaper, which names the primary paper: A. Back, "Hashcash -- a denial of
service counter-measure," 2002 (reference 6, read this session). The mirrored PDF
did not extract as text, so its exact wording is **ASSUMED**.

**What it solved.** A sybil-resistant, unforgeable, *externally verifiable* cost
function -- the raw material every later proof-of-work money reused. The Bitcoin
whitepaper formalises the reuse: "we will need to use a proof-of-work system similar
to Adam Back's Hashcash", where "the average work required is exponential in the
number of zero bits required and can be verified by executing a single hash."
STATUS: **VERIFIED** (Bitcoin whitepaper, section 4).

**Why it was not money.** A hashcash stamp is not scarce as a unit, is not
transferable, and has no ledger: it proves work, not ownership. Reusability (spend
it, then spend it again) is unaddressed.

### 1.3 Wei Dai, b-money (November 1998)

Primary sources read: http://www.weidai.com/bmoney.txt and the dated library page
https://nakamotoinstitute.org/library/b-money/ . STATUS: authorship (Wei Dai) and
date **November 1998** **VERIFIED** (the library page dates it "November 1998"; the
Bitcoin whitepaper's reference list also cites "W. Dai, b-money ... 1998"). The page
names Tim May's crypto-anarchy as its frame.

**What it solved.** b-money is the first protocol in this lineage to spell out
*pseudonymous, untraceable* money with no names and no physical location, created by
proof of work. Two protocols are given:

1. Everyone keeps a copy of every account; money is created by broadcasting the
   solution to a computational problem; transfers are broadcasts; every participant
   debits and credits and rejects overdrafts. This is impractically slow (it needs a
   synchronous, unjammable broadcast channel -- the document says so itself).
2. A subset of "servers" keeps the accounts, secured by a broadcast channel, a
   security deposit (fines for misconduct), and periodic commitment to the money
   database, with each participant verifying its own balance and that the total does
   not exceed money created. This is the direct ancestor of a proof-of-work chain
   with a subset of validating nodes.

**What it did not solve -- and why it stopped.** b-money never specified *how* the
servers reach agreement, nor how the ledger's history is made immutable. There is no
chain, no longest-work rule: the "consensus" is left as an open problem, and the
document concedes the money-creation cost ("MIPS-years") is hard for the keepers to
agree on and is quickly invalidated by hardware advances. Appendix A proposes an
auction to fix this and still does not close it. Verdict: b-money named the problem
and half-built the solution; the missing piece was exactly Byzantine agreement on a
single ordered ledger.

### 1.4 Nick Szabo, bit gold (2005)

Primary source read: https://nakamotoinstitute.org/bit-gold/ , dated **December 29,
2005**, author **Nick Szabo**. STATUS: date, author and content **VERIFIED**.

**What it solved.** Unforgeably costly bits created *online with minimal dependence
on trusted third parties*, then securely stored, transferred and assayed: a
"chain of digital signatures" title registry plus a proof-of-work string timestamped
by several independent timestamp services, where the last bit-gold string seeds the
next challenge. This is the closest pre-Bitcoin sketch of an immutable chain of
work.

**Why it stopped.** Szabo states the limits himself: proof of work depends on
*computer architecture*, not an abstract compute cycle, so an efficient producer
could swamp the market; the value is non-fungible (like collector's items, not like
gold), so dealers would have to bundle units to make them comparable. Crucially,
steps (3) and (4) -- timestamping and the title registry -- still *distribute trust*
rather than remove it. The document does not give a mechanism that makes the
registry a single, sybil-resistant, self-selecting chain; it assumes "several
timestamp services" and a "distributed property title registry" whose Byzantine
agreement is again left open.

### 1.5 Hal Finney, RPOW -- Reusable Proofs of Work (2004)

Primary source read: https://nakamotoinstitute.org/rpow/ , a cypherpunks post dated
**Sun, 15 Aug 2004**, author **Hal Finney**. STATUS: date, author and content
**VERIFIED**.

**What it solved.** Hashcash is one-shot; RPOW makes work *reusable*: the server
receives hashcash, issues an RSA-signed token, and the token can be transferred
person to person, each transfer exchanged for a fresh equal-value token, so one
token "gives birth to a new one" (Finney's words). It is the first described
*token-transfer* scheme on top of proof of work.

**Why it stopped (and the trust model it exposes).** Trust was bootstrapped from
*hardware and remote attestation*, not from a network: the server ran on an IBM 4758
Secure Cryptographic Coprocessor, FIPS-140 level 4, which can emit a signed
attestation of the running software configuration that a user can check against
published source. So RPOW's security is a *single trusted server* whose honesty is
attested by a secure coprocessor -- the issuer-trust problem in hardware clothing.
Finney himself warns that reloading the server code invalidates held tokens. The
lesson for a successor: transfer of a bearer token still needs a trust anchor; RPOW
chose a tamper-evident box, Bitcoin would later choose proof of work on an
append-only chain.

### 1.6 The cypherpunk context

The frame is explicit in the sources read. Wei Dai opens b-money with Tim May's
"crypto-anarchy": a community where the threat of violence is impotent because
participants cannot be linked to names or locations, and which needs *a medium of
exchange and a way to enforce contracts*. Hal Finney's RPOW was announced to the
cypherpunks list. Nick Szabo's bit gold sits in the same blog/essay tradition
(unenumerated.blogspot.com). The recurring cypherpunk demands were: untraceable
pseudonymous identity, a medium of exchange with no trusted issuer, and enforcement
without a state. STATUS: **VERIFIED** for the quoted framing (Dai) and the RPOW
posting list; the broader mailing-list chronology is **ASSUMED** (mailing-list
archives were not fetched this session).

---

## 2. What Bitcoin solved, precisely, and what it did not

### 2.1 What it solved

Primary source read: "Bitcoin: A Peer-to-Peer Electronic Cash System",
https://nakamotoinstitute.org/bitcoin/ , dated **October 31, 2008** (genesis block
2009). STATUS: date and the quotes below **VERIFIED**.

The abstract names both problems: "Digital signatures provide part of the solution,
but the main benefits are lost if a trusted third party is still required to prevent
double-spending. We propose a solution to the double-spending problem using a
peer-to-peer network. The network timestamps transactions by hashing them into an
ongoing chain of hash-based proof-of-work, forming a record that cannot be changed
without redoing the proof-of-work." The two problems, solved *together*:

- **Double-spend without a trusted issuer.** The paper names the abandoned
  alternative directly -- the mint model, where "the fate of the entire money system
  depends on the company running the mint, with every transaction having to go
  through them, just like a bank." The replacement is a single, publicly verifiable,
  append-only chain ordered by proof of work, so every node decides which of two
  conflicting spends came first.
- **Byzantine coordination among mutually distrusting, anonymous participants.**
  "The proof-of-work also solves the problem of determining representation in
  majority decision making ... Proof-of-work is essentially one-CPU-one-vote." The
  only requirement is that "honest nodes collectively control more CPU power than
  any cooperating group of attacker nodes" -- a super-majority of hash rate, not an
  identity list. This is exactly the "servers" and "timestamp services" gap b-money
  and bit gold left open.

### 2.2 What it did NOT solve

- **Privacy.** Bitcoin is a public, pseudonymous transaction graph. The whitepaper's
  own Privacy section does not claim anonymity: privacy is maintained "by keeping
  public keys anonymous", it says, "similar to the level of information released by
  stock exchanges", and it warns that "some linking is still unavoidable with
  multi-input transactions, which necessarily reveal that their inputs were owned by
  the same owner ... if the owner of a key is revealed, linking could reveal other
  transactions that belonged to the same owner." Later chain-analysis and address-
  clustering industrialised exactly this. STATUS: whitepaper text **VERIFIED**; the
  specific chain-analysis literature is **ASSUMED** (not fetched this session).
- **Finality.** Finality is probabilistic, not objective. The paper computes
  attacker-catch-up probabilities as a function of confirmations z (the "gambler's
  ruin" table; for an attacker with 30 percent of hash power, P below 0.001 needs
  z=24), so a reorg with more work can reverse a spend and low-value spends are
  often accepted at zero confirmations. STATUS: the probability table is
  **VERIFIED**; the "six confirmations" convention is **ASSUMED** (community
  practice, not in the paper).
- **Quantum resistance.** The signature scheme (ECDSA over secp256k1) is broken by a
  sufficiently large quantum computer; and the exposed public keys of spent outputs
  are the specific vulnerability. Bitcoin has no post-quantum signature at the base
  layer as of writing. STATUS: **VERIFIED** as the cryptographic fact; that no base-
  layer PQ scheme is deployed is **ASSUMED** (state as of 2026-12).
- **On-chain capacity.** The block size and block interval bound the base layer to a
  small number of transactions per second; scaling moved off-chain (Lightning) or to
  larger-relay proposals. The design deliberately trades throughput for
  verifiability. STATUS: **VERIFIED** by construction.

The structural point for a successor: Bitcoin's own design *gave up* privacy and
post-quantum safety to buy decentralised double-spend protection. A programme that
wants all three must find a mechanism that does not spend one for the other -- that
is the whole design question.

---

## 3. What a blind-signature (Chaumian) layer still offers in 2026

Blind signatures are **structurally post-quantum-agnostic**: the blindness property
is a property of the signing/verification *interaction* (a signer signs a value it
cannot see), not of discrete-log hardness in a particular group. A blind signature
can be instantiated over a post-quantum signature family without giving up the
blindness guarantee. STATUS: **VERIFIED** as a structural statement about
blind-signature schemes; a specific standardised post-quantum blind-signature
instantiation is **ASSUMED/UNCERTAIN** (no specific standard was fetched).

Because of this, and because the privacy guarantee is *issuer-unlinkability* (a
different, and for a bearer token stronger, guarantee than ring signatures or a
SNARK's statement-hiding), the blind-signature layer has seen a modern revival:

- **Cashu.** Primary source read: https://cashu.space/ (retrieved 2026-12-13).
  STATUS: **VERIFIED**. Cashu is an open protocol for **Chaumian ecash on
  bitcoin**: "a blind signature lets a mint issue a token without learning who ends
  up holding it. Ecash is a claim on its mint, not a deposit." Tokens are bearer
  strings ("small enough to fit anywhere text goes: a chat, a QR, an email, an HTTP
  header"), specified in version-controlled NUTs, with eight implementations across
  Python, Rust, TypeScript and Kotlin. The site states plainly the trust model: "It
  has no company, no token, no treasury. Only a specification... Balances held with
  a mint are a claim on that mint, not a deposit. Read the spec before trusting
  anyone, including us."
- **Fedimint.** Primary source read: https://fedimint.org/ (retrieved 2026-12-13).
  STATUS: **VERIFIED**. Fedimint is **federated** Chaumian ecash for Bitcoin:
  "Community Custody, Private by Design", where a *federation* of guardians
  (multiple parties) issues e-cash notes backed by bitcoin, addressing the single-
  mint trust problem by distributing the issuer across guardians. Backing is by
  on-chain bitcoin and Lightning.

**The trust model in one sentence.** Cashu concentrates the issuer risk in a single
mint; Fedimint distributes it across a federation of guardians. Both reintroduce
*exactly* the DigiCash issuer-trust problem (the token is a claim on the issuer, not
a settlement-layer bearer asset), and both accept it deliberately in exchange for
privacy and speed. STATUS: **VERIFIED** from the two sites' own statements.

**Why this matters for the lineage.** The proposal is not "ecash again": it is that a
Chaumian layer re-supplies the *privacy guarantee Bitcoin lacks* while a
settlement/consensus layer underneath removes the *issuer trust the original ecash
could not*. Chaum's guarantee is information-theoretic (his own term,
"unconditionally untraceable", section 1.1) and rests on the blinding factor, so it
is the one privacy primitive in this document that does not break under a quantum
computer. Whether one can have both at once -- issuer-unlinkable bearer tokens *and*
no trusted issuer -- is the open structural question this section exists to mark.

---

## 4. Features worth subsuming from other chains, each with its trade-off

For each feature: what it buys, what it costs (complexity, audit surface, regulatory
exposure), and a precedent where it went wrong.

### 4.1 A general VM / smart contracts

**What it buys.** Arbitrary, composable application logic on-chain: tokens, escrow,
derivatives, DAOs, name registries, "smart property". The Ethereum whitepaper
(fetched 2026-12-13) is the canonical statement: a blockchain "with a built-in
Turing-complete programming language, allowing anyone to write smart contracts and
decentralized applications where they can create their own arbitrary rules for
ownership, transaction formats and state transition functions." Its Applications
chapter enumerates token systems, financial derivatives and stable-value currencies,
identity/reputation, decentralized file storage, DAOs, savings wallets and more.
STATUS: **VERIFIED** (Ethereum whitepaper).

**What it costs.** The whitepaper is candid, and the costs have only grown with the
state space:

- *Unbounded audit surface.* Every contract is live, immutable and reachable; the
  attack surface is the union of all deployed code, not the core protocol. This is
  the root cause of the DAO failure (section 6.1).
- *Gas metering is load-bearing.* Turing-completeness requires a hard per-transaction
  step limit ("STARTGAS") and a halting-problem workaround; the fee model exists to
  make the halting problem economically bounded.
- *Regulatory exposure.* Code that creates transferable, tradable instruments invites
  securities, derivatives and money-transmission law. The SEC's 2017 DAO report
  concluded that DAO tokens sold on-chain were securities (section 6.1).

**A precedent where it went wrong.** The DAO (2016): a reentrancy bug in Solidity
drained roughly a third of the fund, and the fix was a protocol-level hard fork, not
a contract update (section 6.1). The lesson is not "no VM"; it is that a general VM
imports an unbounded, adversarial audit surface and a stable governance channel to
patch it.

### 4.2 Atomic swaps

**What it buys.** Trustless exchange of value across two ledgers without a
counterparty, by making one leg of the trade reveal the secret that unlocks the other
(a hash-time-locked contract); the primitive behind cross-chain settlement and
Lightning. STATUS: **EXPECTED** (the mechanism is standard; a specific primary source
was not fetched this session -- see the repository note
2026-12-13-consensus-and-scaling-options.md for the cross-chain material).

**What it costs.** Complexity in the transaction script and the failure/timeout
logic; the swap occupies the base layer for the swap window; a failed second leg
strands value until the timeout; and the privacy of a swap is usually worse than a
native transfer on either chain. Regulatory exposure: a swap function that exchanges
a regulated asset for a bearer asset is functionally a money-transmission / exchange
service in several jurisdictions.

### 4.3 A DEX (decentralised exchange)

**What it buys.** Price discovery and conversion natively, without a custodial
counterparty. The Ethereum whitepaper lists "decentralized exchange" as a metacoin
use case; order books and AMMs later became the dominant on-chain applications.
STATUS: **VERIFIED** (whitepaper, alternative-applications and DAOs sections).

**What it costs.** A DEX concentrates the whole feature set of 4.1 plus market
microstructure: front-running/MEV, oracle dependence, liquidity incentives, and a
large, permanent, adversarial surface. Regulatory exposure is the highest of any
feature here: an on-chain exchange of a value token for a regulated asset is squarely
in the securities/derivatives/exchange perimeter. Precedent: the Terra ecosystem's
Mirror Protocol offered "mirrored" listed stocks and drew an SEC subpoena to
Terraform Labs in 2021 (section 6.2) -- the recorded cost of a synthetic-equity DEX
on a public chain.

### 4.4 Stable-value mechanisms

**What it buys.** A unit of account that does not move with the volatile base asset
-- the most-cited objection to using a cryptocurrency as money ("volatility"). The
whitepaper lays out the two families: issuer-backed assets (a trusted issuer holds
the underlying and redeems one-for-one -- "provided that the issuer can be
trusted"), and decentralised derivatives (speculators bet against the peg, funds
held in escrow so they "have no option to default"). STATUS: **VERIFIED** (Ethereum
whitepaper, "Financial derivatives and Stable-Value Currencies").

**What it costs.** The issuer-backed family reintroduces exactly the DigiCash
issuer-trust problem (the token is a claim on the issuer); the derivative family needs
a price oracle, a trusted input the whitepaper itself flags as "not fully
decentralized". Algorithmic designs (no full collateral, stabilised by arbitrage and
a companion token) remove the counterparty but import reflexivity: the whole system
is one correlated position.

**A precedent where it went wrong.** TerraUSD (UST) / LUNA, May 2022: a
no-full-collateral algorithmic stablecoin whose peg broke; "almost $45 billion of
market capitalization" vanished in a week; Terraform Labs filed for bankruptcy in
January 2024; founder Do Kwon was sentenced to 15 years in December 2025. The NBER
study "Anatomy of a Run: The Terra Luna Crash" (April 2023) attributed the run to
sustainability doubts, not a single manipulator: holders minted UST into LUNA,
inflating LUNA supply and collapsing the balancing mechanism (section 6.2). STATUS:
**VERIFIED** (Wikipedia article on Terra, with its sourced references to Bloomberg,
the NBER paper and the SEC).

**The trade-off in one line.** Stable value is the feature most demanded by ordinary
users and the feature with the worst record: every design either reintroduces issuer
trust or bets the whole system on a price feed and a reflexive arbitrage.

### 4.5 Attestation / identity

**What it buys.** Accountability and sybil resistance without a central registry:
proofs of personhood, credentials shown without identification, reputation. The
pre-Bitcoin lineage already contains the strongest version: Chaum's 1985 paper
defines "digital pseudonyms", an "is-a-person" credential issued once per person by
an agency that stores only unlinkable prints, and "revealing only necessary
information" (a card answers "does this pseudonym meet this requirement" without
disclosing the credentials). STATUS: **VERIFIED** (1985 paper). The Ethereum
whitepaper separately lists identity and reputation systems and Namecoin-style
first-to-file name registration. STATUS: **VERIFIED**.

**What it costs.** An "is-a-person" issuer is a centralised authority -- the very
thing the lineage set out to remove -- even if its records are unlinkable. On-chain
identity ties a persistent handle to an address and can un-anonymise an otherwise
private asset if the two are ever co-located. Regulatory exposure depends on what the
credential asserts. The trade is real: a privacy asset wants *no* identity; the
regulatory perimeter increasingly wants *some*.

### 4.6 On-chain governance

**What it buys.** Rule change without a trusted operator: token-holder or
stake-holder votes on parameters, treasury spends and upgrades. The whitepaper
describes DAOs with a 67 percent majority model and liquid-democracy delegation.
STATUS: **VERIFIED** (Ethereum whitepaper).

**What it costs.** Governance is where "code is law" meets the real world, and the
record is poor. A protocol-level decision to reverse a theft (the DAO fork) split the
chain permanently. Token-weighted voting imports plutocracy and vote-buying; low
turnout and delegation concentrate control; and a governance token is itself very
likely a security. Moreover, an upgrade mechanism is a live attack surface: whoever
can change the rules can be coerced or compromised to change them. Precedent: the DAO
and the Ethereum/Ethereum Classic split (section 6.1).

### 4.7 Programmable payments

**What it buys.** Conditional, time-locked, multi-signature, streaming and
escrow-style payments: n-of-m escrow, "pay if a condition holds", subscription
streams, savings-withdrawal limits. The whitepaper enumerates these (smart multisig
escrow, savings wallets, crop-insurance derivatives). STATUS: **VERIFIED** (Ethereum
whitepaper). b-money (1998) had already proposed arbitration and reparation contracts
built into the money protocol. STATUS: **VERIFIED** (b-money).

**What it costs.** Programme expression is script, so the audit-surface cost of 4.1
applies at reduced scope; oracle-dependent conditions re-import the trusted-price
problem of 4.4; and a payment that can be conditioned or frozen can be *censored* by
whoever controls the condition. A privacy asset in particular wants untraceable,
unconditional transfers, so programmable payment competes directly with the core
privacy guarantee unless programmability is kept off the base layer.

---

## 5. The design space as separable decisions

The six axes below are largely *orthogonal*, and each commits the programme to a
different property. No option is picked; each is named with the property it protects
and the property it spends. A successor should decide each axis explicitly rather
than inherit all six from one ancestor.

### 5.1 Issuance / monetary policy

| Option | Protects | Spends |
|---|---|---|
| Fixed cap + halving (Bitcoin) | Predictable scarcity; simple social contract | Late entrants; a fee-only security budget later |
| Linear / tail emission (Ethereum pre-merge; Monero-style tail) | Perpetual security budget; fairer access | A stock of holders who prefer hard scarcity |
| Auctioned issuance (b-money Appendix A) | Adapts to hardware; a market price | Complexity; governance of the auction |
| Issuer-backed (stablecoin family) | Price stability | Reintroduces issuer trust (DigiCash problem) |

The property at stake: *who captures the seigniorage and how the security budget
survives the end of the subsidy*. Precedents: Bitcoin's own paper (fixed, halving,
fee transition); b-money Appendix A (auction, because "MIPS-years" is unstable).

### 5.2 Anonymity mechanism

| Option | Privacy guarantee | Cost / failure mode |
|---|---|---|
| Chaumian blind signatures | Information-theoretic issuer-unlinkability (Chaum, 1985) | Needs a mint/federation; issuer-trust (Cashu/Fedimint) |
| Ring signatures (Monero) | Plausible deniability within a ring | Breaks under quantum (ECC); larger proofs |
| zk-SNARK shielded pool | Statement-hiding inside a pool | Trusted setup or heavy proofs; a small anonymity set; quantum status open |
| On-chain mixers | Set-based unlinkability | Regulated out; small sets |

The property at stake: *which party can link a payment to a payee, and under what
assumption*. Blind signatures are the only option here whose guarantee is
information-theoretic and post-quantum-agnostic (section 3), at the cost of an
issuer. This is the axis where the "precedes Bitcoin, post-quantum, private" claim
actually has to be earned.

### 5.3 Consensus

| Option | Protects | Spends |
|---|---|---|
| Proof of work | Permissionless entry; simple, well-understood | Energy; ASIC centralisation |
| Proof of stake | Energy; finality-ish gadgets | Capital concentration; weak-subjectivity bootstrapping |
| Federated / BFT (Fedimint guardians, b-money servers) | Speed; no energy race | A named validator set; threshold trust |

The property at stake: *who may write, and what assumption makes disagreement
resolvable*. Precedents: b-money left this axis open and stalled; RPOW pushed it into
hardware; Bitcoin's whitepaper chose one-CPU-one-vote.

### 5.4 Programmability

| Option | Protects | Spends |
|---|---|---|
| No scripts (bearer only) | Small audit surface; maximal privacy | No escrow, no conditional pay |
| Bounded script (Bitcoin-style) | Some conditional pay at low audit cost | Expressiveness; "value-blindness" |
| General VM (Ethereum) | Unlimited applications | Unbounded audit surface; gas economics; regulation |

The property at stake: *how much of the state transition the base layer will execute,
and therefore how big the attack surface is*. Worst precedent: the DAO (section 6.1).

### 5.5 Identity

| Option | Protects | Spends |
|---|---|---|
| None (pure pseudonymity) | Maximal privacy | No sybil resistance; no accountability; regulatory headwind |
| Self-sovereign credentials (Chaum's pseudonyms + is-a-person) | Selective disclosure; unlinkable | Requires a personhood issuer; a central authority by another name |
| Persistent on-chain identity | Accountability; reputation | Links everything; destroys anonymity if co-located |

The property at stake: *whether accountability exists without a dossier*. Chaum's
1985 design is the reference point for wanting both.

### 5.6 Governance

| Option | Protects | Spends |
|---|---|---|
| Immutable / credibly-burnt keys | Code is law; no capture | Cannot fix bugs; the DAO forced a fork anyway |
| On-chain voting | Formal, auditable change | Plutocracy; low turnout; governance token = security risk |
| Rough consensus + social fork | Adaptable | Legitimacy disputes; chain splits (ETH/ETC) |

The property at stake: *who can change the rules and how a mistake is corrected*. The
DAO fork is the cautionary precedent: an immutable protocol met a bug and chose
reversal, splitting the chain -- so any programme's "immutability" claim is only as
strong as its answer to "what happens the first time a bug costs $50 million?"

**Reading of the axes.** A successor that "precedes Bitcoin" must beat it on the
privacy axis (5.2) and on the cryptography behind 5.2 and 5.3, while not losing the
double-spend guarantee (5.3). Whether it also takes on programmability (5.4),
identity (5.5) and governance (5.6) is independent -- and each of those three adds
audit surface and regulatory exposure the privacy guarantee does not require.

---

## 6. Honest precedents of failure

Recorded reasons, with citations. These are projects that tried what this programme
is considering, and what happened.

### 6.1 The DAO (Ethereum, 2016) -- smart-contract / governance failure

Read: https://en.wikipedia.org/wiki/The_DAO (accessed 2026-12-13, with its own
sourced references to the NYT, Wired and the SEC report). STATUS: **VERIFIED**
(secondary, with primary citations).

- Launched 30 April 2016 via a token sale; raised more than US$150 million from more
  than 11,000 investors.
- A May 2016 paper flagged "a number of security vulnerabilities"; a member pointed
  out a flaw relating to "recursive calls".
- On 17 June 2016 an attacker exploited a combination of vulnerabilities including
  the recursive-call one, moving 3.6 million Ether (about a third of the fund, ~$50
  million at the time) into an account under a 28-day holding period.
- The community debated whether the attack was "unethical but valid, since it did
  not violate DAO rules as coded". On 20 July 2016 the Ethereum network was hard
  forked to move the funds to a recovery address; some continued on the unforked
  chain, Ethereum Classic.
- On 25 July 2017 the SEC concluded that DAO tokens were securities and that US
  securities laws may apply to their offer/sale.

Recorded reason: a general smart-contract VM plus a governance token equals a bug
that required a protocol-level reversal; the reversal split the chain; and the token
was retroactively classed as a security. This is the three-cost precedent for
subsuming a VM (4.1), governance (4.6) and programmable payments (4.7) at once.

### 6.2 Terra / TerraUSD / LUNA (May 2022) -- stable-value failure

Read: https://en.wikipedia.org/wiki/Terra_(blockchain) (accessed 2026-12-13, with
its own sourced references). STATUS: **VERIFIED** (secondary, with primary
citations to Bloomberg, Reuters, the NBER paper and the SEC).

- Terraform Labs (founded 2018) ran a two-token system: UST, an algorithmic
  stablecoin "designed to maintain their peg through ... 'burn and mint
  equilibrium'", backed by the volatile LUNA token, with an Anchor Protocol offering
  a 19.45 percent yield.
- From 9 May 2022 UST broke its peg; over the next week UST fell to ~10 cents and
  LUNA to "virtually zero", wiping out "almost $45 billion" of market capitalisation
  in one week. Terraform Labs temporarily halted the blockchain on 13 May.
- The NBER study "Anatomy of a Run: The Terra Luna Crash" (April 2023) attributed the
  run to sustainability concerns rather than concentrated manipulation; holders
  minting UST into LUNA inflated LUNA supply and destabilised the balancing
  mechanism.
- Terraform Labs filed for Chapter 11 bankruptcy on 21 January 2024; Do Kwon pleaded
  guilty to fraud in August 2025 and was sentenced to 15 years in December 2025.
- Related: the SEC subpoenaed Terraform Labs over Mirror Protocol in 2021 (a
  synthetic-equity product), and charged it with fraud in 2023.

Recorded reason: a stable-value mechanism without full collateral is reflexive; the
"peg" is an arbitrage that fails when confidence fails. Precedent for 4.4 and 4.3.

### 6.3 e-gold (1996-2009) -- the custodian / regulatory failure

Read: https://en.wikipedia.org/wiki/E-gold (accessed 2026-12-13). STATUS:
**VERIFIED** (secondary).

- Launched 1996 by Douglas Jackson and Barry Downey; payments "in grams of gold,
  silver, and other precious metals"; five million accounts by 2009 and, at peak in
  2006, more than US$2 billion of "spends" per year.
- It was "a book entry system with account histories"; accounts were pseudonymous and
  it took anti-abuse action -- but it was a centralised custodian with records,
  exactly the DigiCash shape.
- In 2007 a US federal grand jury indicted it for money laundering, conspiracy and
  operating an unlicensed money transmitting business. In July 2008 it entered a plea
  agreement; Jackson pleaded guilty and was sentenced (300 hours community service, a
  $200 fine, supervision); the agreement included a US$1.2 million forfeiture, a
  $300,000 fine and a requirement to impose KYC. Transfers were suspended in 2009.

Recorded reason: a centralised, pseudo-anonymous precious-metal ledger is a money
transmitter in the eyes of the state, and a book-entry custodian can be indicted,
forfeited and forced to add KYC. Precedent for the issuer/regulatory cost in 4.4,
4.5.

### 6.4 Liberty Reserve (2006-2013) -- the "irrevocable, no-KYC" failure

Read: https://en.wikipedia.org/wiki/Liberty_Reserve (accessed 2026-12-13). STATUS:
**VERIFIED** (secondary).

- A centralised Costa-Rican digital-currency service; users registered with "only a
  name, e-mail address, and birth date"; "no efforts were made ... to verify
  identities"; transactions were "100 percent irrevocable"; ~1 percent fee; over one
  million users at closure.
- After a multi-year investigation across 17 countries, the US seized the service in
  May 2013 under the Patriot Act, alleging it handled $6 billion of criminal
  proceeds; founder Arthur Budovsky was arrested and later sentenced to 20 years
  (2016).

Recorded reason: "irrevocable, no-identity-verification, centralised" is the exact
combination that makes a payment service a target and its operators criminally
liable. Sharpest precedent for the identity axis (5.5) and the AML boundary.

### 6.5 DigiCash (1989/1990-1998) -- the issuer-trust failure (recap)

Recorded reason (section 1.1): a highly private ecash that "largely failed to gain
traction because of their reliance on a centralized intermediary" (Ethereum
whitepaper, VERIFIED). Blinding solved privacy; it did not solve double-spend without
the bank or issuer trust. The founding failure of the whole lineage.

### 6.6 RPOW (2004) and b-money (1998) -- the trust-anchor / open-consensus stub

Recorded reason (sections 1.3, 1.5): RPOW's security rested on a single FIPS-140
Level 4 secure coprocessor and its signed attestation -- a trust anchor in hardware,
not a network; b-money never specified how its servers agree. Neither failed
cryptographically; both failed to close the consensus/trust-anchor problem, which is
the gap Bitcoin filled.

**The pattern across all six.** The failures cluster on three axes, never on the
cryptography of privacy: (1) a central issuer or custodian that becomes the state's
target or the users' single point of failure (DigiCash, e-gold, Liberty Reserve, and
the mint of Cashu/Fedimint by design); (2) a value-stability or programmability
mechanism with unbounded reflexivity or audit surface (Terra, the DAO); (3) an open
consensus or trust-anchor problem left unsolved (b-money, RPOW). A programme that
"precedes Bitcoin" must show a recorded answer for all three.

---

## 7. Source list

Primary sources fetched and read this session (accessed 2026-12-13):

- Wei Dai, "b-money": http://www.weidai.com/bmoney.txt and
  https://nakamotoinstitute.org/library/b-money/ (dated November 1998).
- Nick Szabo, "Bit Gold": https://nakamotoinstitute.org/bit-gold/ (dated December
  29, 2005).
- Hal Finney, "RPOW - Reusable Proofs of Work": https://nakamotoinstitute.org/rpow/
  (cypherpunks post dated August 15, 2004).
- David Chaum, "Security Without Identification: Card Computers to Make Big Brother
  Obsolete": https://nakamotoinstitute.org/library/security-without-identification/
  (Communications of the ACM 28(10), October 1985, pp. 1030-1044).
- Satoshi Nakamoto, "Bitcoin: A Peer-to-Peer Electronic Cash System":
  https://nakamotoinstitute.org/bitcoin/ (dated October 31, 2008).
- "Ethereum Whitepaper": https://ethereum.org/en/whitepaper/ (original 2014; the
  site notes it no longer reflects Ethereum today).
- Cashu: https://cashu.space/ .
- Fedimint: https://fedimint.org/ .
- The DAO: https://en.wikipedia.org/wiki/The_DAO (secondary, with primary citations).
- Terra (blockchain): https://en.wikipedia.org/wiki/Terra_(blockchain) (secondary,
  with primary citations).
- e-gold: https://en.wikipedia.org/wiki/E-gold (secondary).
- Liberty Reserve: https://en.wikipedia.org/wiki/Liberty_Reserve (secondary).

Primary sources cited but NOT fetched this session (claims marked ASSUMED):

- David Chaum, "Blind Signatures for Untraceable Payments", CRYPTO '82, 1982. The
  Nakamoto Institute library page returned HTTP 404; the mechanism is nonetheless
  VERIFIED via the author's own 1985 description (above) and the attribution in the
  Bitcoin and Ethereum whitepapers.
- Adam Back, "Hashcash - a denial of service counter-measure", 2002 (reference 6 of
  the Bitcoin whitepaper). The mirrored PDF did not extract as text; the mechanism is
  VERIFIED via the Bitcoin whitepaper's own description and reference entry.
- DigiCash founding, the Mark Twain Bank deployment, and the 1998 bankruptcy: standard
  secondary attribution, not confirmed from a primary DigiCash document here.

Adjacent repository research this document does not duplicate:

- E:\gh\uvo\research\2026-12-13-post-quantum-ledger-crypto.md (cryptography).
- E:\gh\uvo\research\2026-12-13-monero-and-privacy-frontier.md (privacy frontier).
- E:\gh\uvo\research\2026-12-13-consensus-and-scaling-options.md (consensus).
- E:\gh\uvo\research\2026-12-13-eu-regulation-for-privacy-assets.md (regulation).

### The three most consequential design decisions (judgement, informed by the above)

1. **The privacy mechanism must be post-quantum by construction -- prefer blind
   signatures over a ring or a SNARK, and accept the issuer problem deliberately.**
   Precedent: DigiCash proved blinding gives information-theoretic unlinkability but
   stalled on issuer trust; Cashu/Fedimint show the modern revival accepting exactly
   that issuer trust. If "post-quantum, private" is the headline, the anonymity
   mechanism (section 5.2) is the decision that makes or breaks the claim.
2. **Keep programmability and governance off the base layer.** Precedent: the DAO --
   one reentrancy bug in a general VM, under a governance token later ruled a
   security, forced a chain split. The base layer buys its auditability by refusing a
   general VM; programmatic logic belongs one layer up (sections 5.4, 5.6).
3. **Decide the identity axis explicitly and early, because it is the regulatory
   boundary, not a feature.** Precedent: e-gold (indicted, forced to KYC) and
   Liberty Reserve (seized, operators jailed) both failed the identity axis, not the
   crypto. No identity story invites the Liberty Reserve outcome; a heavy identity
   story loses the privacy it was built for. The defensible middle is Chaum's 1985
   design: an unlinkable personhood credential shown only when necessary (section
   5.5).
