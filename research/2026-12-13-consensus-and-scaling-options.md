# Consensus and scaling options -- evidence base

- Repository: `E:\gh\uvo` (the UVO reference implementation of an open value-object specification).
- Purpose: an evidence base for a future post-quantum, privacy-first digital cash system. This is
  NOT a recommendation and NOT a design. It records what other systems commit to, what each
  alternative costs, and the published numbers around heavy post-quantum (PQ) signatures and
  privacy proofs.
- Author: research pass, 2026-12-13.
- Method: web fetch of primary sources (protocol specifications, BIPs, arXiv papers, a project's own
  documentation and issue tracker). Every concrete claim carries a URL and a date.
- Evidence tags, used strictly below:
  - **VERIFIED** = the page was fetched in this session and the claim is read from it (a protocol
    spec, a peer-reviewed paper, a project's own documentation, or a project's governance/issue
    record).
  - **ASSUMED/UNCERTAIN** = reasoned from prior knowledge, or a figure I did not fetch, or an
    arithmetic result that depends on an ASSUMED constant. Arithmetic in section 3 is labelled
    component by component so the reader can see which inputs are measured and which are assumed.
- Currency of the page-level facts: each source below states its own date; several Monero figures
  are the project's own "as of" snapshots (June 2026 and 2026-10-05).

Scope note: the single artifact written is this file. No repository outside `E:\gh\uvo\research`
was modified.

---

## 1. What Bitcoin actually commits to

**PoW + longest chain.** Bitcoin forms a distributed timestamp server by requiring each block to
commit to the block before it and to carry a proof of work, and it defines the accepted history as
the longest chain (the one with the greatest proof-of-work). To change a past block an attacker must
redo that block's work and every block after it and then surpass the honest chain; the success
probability falls exponentially with each later block. (Satoshi Nakamoto, *Bitcoin: A Peer-to-Peer
Electronic Cash System*, 2008, archived PDF `https://web.archive.org/web/20100704213649/https://bitcoin.org/bitcoin.pdf`.)
**VERIFIED** (structure), read via the whitepaper citation trail in Wikipedia's Bitcoin protocol
page (`https://en.wikipedia.org/wiki/Bitcoin_protocol`, last edited 2026-12-04).

**UTXO.** Coins exist as unspent transaction outputs that are consumed whole and recreated; validity
is a property of a set of outputs consumed and created, not of an account balance. This is the
model Bitcoin's script evaluates. **VERIFIED** (Wikipedia, as above; the whitepaper defines
transactions as chains of digital signatures over previous transactions).

**~10-minute blocks and the difficulty retarget.** Block creation is adjusted every 2016 blocks to
aim for a constant two-week adjustment period (six blocks per hour, i.e. one per ~10 minutes), and
the reward reduces geometrically every 210,000 blocks. (Bitcoin Wiki, *Controlled supply*,
`https://en.bitcoin.it/wiki/Controlled_supply`, last edited 2026-04-15.) **VERIFIED.** The
whitepaper does not fix the exact 2016-block constant; that is the reference implementation's
rule. The retarget compensates for rising hash rate and network participation so the average
interval stays near 10 minutes. **VERIFIED** (Wikipedia, as above).

**Finality is probabilistic.** There is no point at which a Bitcoin transaction is irreversibly
final; a transaction gains confidence with each subsequent block, and a merchant waits for "at
least a few confirmations". Reversal requires redoing work, and the probability of a slower
attacker catching up diminishes exponentially -- which is a probability statement, not a guarantee.
(Wikipedia, as above; whitepaper section on the gambler's-ruin catch-up probability.) **VERIFIED.**
The practical consequence: a Bitcoin payment is settled in expectation, not by a threshold
certificate.

**Light clients (SPV) and their assumptions.** SPV clients keep only block headers of the longest
chain, obtain a Merkle branch linking a transaction to its block, and treat the presence of the
header chain plus later blocks as evidence of acceptance. The whitepaper's stated assumption is
that honest nodes hold the majority of hash power; SPV verifies the *publication* of a transaction,
not the full validity of every block, and it accepts alerts from full nodes about invalid blocks --
an approach later recognised as a denial-of-service risk because a false alarm is nearly free.
(Nakamoto 2008; BIP 141 `https://github.com/bitcoin/bips/blob/master/bip-0141.mediawiki`, which
discusses compact fraud proofs for SPV nodes.) **VERIFIED.** In short: SPV trades validation for
bandwidth and inherits the honest-majority-hash-rate assumption at header level.

---

## 2. The credible alternatives, each with its real cost

### 2.a Proof of stake and its finality mechanisms

**Casper FFG.** A proof-of-stake finality *overlay* on a proof-of-work chain: validators vote and,
after a two-round protocol, blocks become final; the paper proves defences against long-range
revisions and catastrophic crashes. (Buterin, Griffith, *Casper the Friendly Finality Gadget*,
arXiv:1710.09437, submitted 2017-10-25.) **VERIFIED.**

**Gasper = Casper FFG + LMD GHOST.** An idealised Ethereum 2.0 beacon chain combines Casper FFG (a
finality tool) with LMD GHOST (a fork-choice rule); the authors prove safety, plausible liveness,
and probabilistic liveness under different assumption sets. (Buterin et al., *Combining GHOST and
Casper*, arXiv:2003.03052, submitted 2020-03-06.) **VERIFIED.**

- What it buys: economic finality (a block justified and finalised by a supermajority of stake),
  near-zero marginal energy versus PoW, and a fork-choice that does not need the longest chain.
- What it costs: added trust and mechanism complexity. Slashing is what converts a signed vote into
  a costly one (a validator that double-votes or surrounds loses stake), and it must hold across the
  validator withdrawal period. Byzantine tolerance in the FFG finality gadget is one third of
  stake; the safety/liveness proofs rest on synchrony and participation assumptions.

**Weak subjectivity and long-range attacks.** Subjectivity is inherent to PoS because chain choice
is made by counting historical votes. Long-range attacks: nodes that participated early keep an
alternative fork and release it later; or validators that have withdrawn their stake keep attesting
and build a conflicting fork that a new or long-offline node cannot tell is invalid. Ethereum
constrains this with *weak subjectivity checkpoints*: state roots that nodes accept from a trusted
source and treat as "revert limits", separated by a distance smaller than the validator withdrawal
period, so that a forking validator is slashed before it can withdraw. The page states the trust
required is "low" but not zero -- a checkpoint comes from block explorers, other nodes, or the
client software itself. (ethereum.org, *Weak subjectivity*,
`https://ethereum.org/en/developers/docs/consensus-mechanisms/pos/weak-subjectivity/`, page last
updated 2026-02-26.) **VERIFIED.** This is the single most important coupling for a new system: a
PoS finality design adds a bootstrapping trust step that a pure proof-of-work design does not have.

### 2.b BFT finality layers

**Tendermint.** A BFT atomic-broadcast protocol over a peer-to-peer gossip network, modernising
classical BFT for public blockchains. (Buchman, Kwon, Milosevic, *The latest gossip on BFT
consensus*, arXiv:1807.04938, submitted 2018-07-13.) **VERIFIED.** BFT finality is immediate (a
committed block is final) rather than probabilistic, at the cost of the classic BFT bound: it needs
more than two thirds of voting power honest for safety, and it can *stall* (lose liveness) if more
than one third is offline or faulty.

**HotStuff.** A leader-based BFT protocol for the partially synchronous model with *responsiveness*
(it advances at the actual network delay once synchrony holds) and *linear* communication in the
number of replicas; deployment over 100+ replicas achieves throughput and latency comparable to
BFT-SMaRt while keeping leader-failover communication linear instead of quadratic. (Yin, Malkhi,
Reiter, Gueta, Abraham, *HotStuff: BFT Consensus in the Lens of Blockchain*, arXiv:1803.05069,
submitted 2018-03-13, PODC'19.) **VERIFIED.**

**Narwhal and Tusk (DAG-based BFT).** Separating reliable dissemination from ordering: Narwhal is a
DAG-based mempool that tolerates an asynchronous network, and composing it with a partially
synchronous consensus (Narwhal-HotStuff) or with Tusk (zero-message-overhead asynchronous
consensus) gives high throughput. Reported results: on a WAN, Narwhal-HotStuff reaches over
**130,000 tx/sec at less than 2-second latency** (versus 1,800 tx/sec at 1 second for plain
HotStuff); additional workers scale throughput linearly to **600,000 tx/sec** without latency
increase; Tusk reaches **160,000 tx/sec at about 3 seconds**. Under faults throughput holds but
Narwhal-HotStuff latency grows. (Danezis, Kokoris-Kogias, Sonnino, Spiegelman, arXiv:2105.11827,
submitted 2021-05-25.) **VERIFIED** (numbers read from the abstract).

- What DAG-BFT buys: throughput that is decoupled from ordering, tolerance of asynchrony in the
  mempool layer, and explicit finality.
- What it costs: a quorum of validators (permissioned or staked) is assumed; the properties are
  argued under a fraction-of-validators-honest bound; and the numbers above are on a WAN testbed
  with a validator set, not a permissionless open network.

### 2.c DAG / lattice-based ordering on a Nakamoto base

**PHANTOM and GHOSTDAG.** A generalisation of Nakamoto's chain to a directed acyclic graph of
blocks (blockDAG) with a parameter *k* that controls how much concurrency the protocol tolerates,
allowing faster block generation and larger blocks without the security-scalability trade-off of
a single chain. (Sompolinsky, Wyborski, Zohar, IACR ePrint 2018/104
`https://eprint.iacr.org/2018/104`; published ACM AFT 2021, DOI 10.1145/3479722.3480990.) **VERIFIED**
(the abstract text was read from the search index; the parameter *k* and the blockDAG claim are
quoted from it). Note: the recorded claim that "PHANTOM degrades with conflicting blocks" comes from
a third-party paper (arXiv:1910.08547), so the *degree* of degradation is **UNCERTAIN** here.

- What it buys: higher block rate without the fork-loss penalty.
- What it costs: increased block-propagation and storage pressure, a more complex ordering rule, and
  a tolerance parameter that must be tuned to the network's latency.

### 2.d Bitcoin's own soft-fork lineage

**SegWit (BIP 141).** Introduces a `witness` structure committed to blocks separately. Consensus
limits change as follows: **block weight <= 4,000,000**, where *weight = base size * 3 + total
size*; the sigops limit is quadrupled to **<= 80,000**; and a P2WSH witnessScript is capped at
**10,000 bytes**. Assigning a separate weight to witness bytes was a deliberate soft fork that made
transmission of signature data optional and allowed future systems (the BIP explicitly names
Schnorr signatures and "Lamport signatures, which are quantum computing resistant") to be added
without a hard fork. (BIP 141, assigned 2015-12-21, Status: Deployed.) **VERIFIED.**

**Taproot (BIP 340/341/342).** A new SegWit v1 output type with spending rules based on Taproot,
Schnorr signatures, and Merkle branches. A key-path spend is a single **64-byte Schnorr signature**
(the sighash byte is optional; BIP relates the typed signature-message length as at most 206 bytes).
Motivations are privacy, efficiency, and flexibility "without adding new security assumptions". The
BIP's own rationale states that hiding a key behind a hash "is very weak at best" against quantum
attack because transactions are unprotected while being confirmed, and it deliberately does **not**
change the security model. (BIP 341, assigned 2020-01-19, deployed at mainnet height 709632.)
**VERIFIED.**

**The blocksize / sigops debates.** The 1 MB base limit and the 20,000-sigops limit were the
original consensus caps; SegWit replaced the base-size limit with the composite weight limit above
and quadrupled the sigops limit precisely because two separate limits would create freeloading and
make fee estimation and mining a non-linear optimisation problem (BIP 141 rationale). **VERIFIED.**
The lineage matters for a new system because Bitcoin repeatedly chose *soft* forks and
weight-discounting rather than raising raw byte capacity, and because Taproot shows the ecosystem's
preferred privacy tool (Schnorr key aggregation) is a signature-level, not consensus-level, change.

---

## 3. Scaling with heavy PQ signatures and privacy proofs

All quantities below use the VERIFIED consensus limits:
block weight = 4,000,000 WU; weight = base size * 3 + total size, so base bytes cost 4 WU and
witness bytes cost 1 WU (BIP 141). One decoded block is therefore 1,000,000 vbytes when all data is
base data. The component sizes marked ASSUMED are standard published constants I did not fetch in
this session; the arithmetic is transparent so any constant can be swapped.

### 3.a A hybrid PQ signature per input

| Component | Bytes | Tag |
|---|---|---|
| Ed25519 signature | 64 | ASSUMED (well-known constant) |
| Ed25519 public key | 32 | ASSUMED |
| ML-DSA-65 signature | 3,309 | ASSUMED (FIPS 204 published size; not fetched here) |
| ML-DSA-65 public key | 1,952 | ASSUMED (FIPS 204 published size; not fetched here) |
| non-witness base per 1-in-2-out tx | ~113 | ASSUMED (standard P2WPKH layout) |

Two worked cases on a Bitcoin-shaped chain (10-minute target blocks):

- **Baseline P2WPKH, 1-in-2-out.** witness ~ 108 B, base ~ 113 B, weight ~ 4*113 + 108 = **560 WU**;
  a 4,000,000 WU block holds ~ **7,100** such transactions, i.e. ~ **12 tx/s** at 600 s/block. For
  typical mixed blocks Bitcoin's throughput is quoted as **3.3 to 7 tx/s** (Wikipedia, *Bitcoin
  protocol*, citing *On Scaling Decentralized Blockchains* and *Mastering Bitcoin*). **ASSUMED**
  (arithmetic) with **VERIFIED** baseline citation.
- **Hybrid Ed25519 + ML-DSA-65, 1-in-2-out.** witness ~ 64 + 32 + 3,309 + 1,952 plus length
  prefixes ~ **5,364 B**; base ~ 113 B; weight ~ 4*113 + 5,364 = **5,816 WU**; a block holds
  ~ **690** such transactions, i.e. ~ **1.15 tx/s** at 600 s/block.

Sensitivity: the result is dominated by the PQ signature and public key, so it is not sensitive to
the small base-layout assumptions. A single hybrid-signed input reduces Bitcoin-shaped throughput
by roughly **6x to 10x** versus the figures above. A system that wants to keep a 10-minute block and
carry hybrid signatures therefore either (a) discounts signature bytes from weight (a policy choice
that changes the spam equation), (b) batches or aggregates signatures, or (c) accepts the lower
rate. The ML-DSA-65 sizes are the largest single lever and should be re-verified against FIPS 204
before any decision turns on them.

### 3.b A ring or SNARK proof per transaction

**Monero (ring signatures + Bulletproofs).** Monero's sender privacy is ring signatures with ring
size **16 (15 decoys)**, amount privacy is RingCT with Bulletproofs range proofs, and the
difficulty retargets every block over the last 720 blocks. Block time is **2 minutes** (was 1 before
hard fork v1). Block size is **dynamic**: the maximum is two times the median size of the last 100
blocks (2 * M100), quoted as ~ **90 KB** as of June 2026; a pruned node was ~105 GiB and a full node
~265 GiB as of 2026-10-05. (docs.getmonero.org, *Technical specs*,
`https://docs.getmonero.org/technical-specs/`.) **VERIFIED.** After the Bulletproofs deployment in
the October 2018 network upgrade, the average transaction size fell by at least **80%**. (Monero
Moneropedia, *Bulletproofs*, `https://www.getmonero.org/resources/moneropedia/bulletproofs.html`.)
**VERIFIED.** The dynamic-size rule is spelled out in the protocol reference: from hard fork 5 the
minimum "penalty free zone" is **300,000 bytes**; the long-term median is taken over the last
100,000 blocks and the short-term median over the last 100; the effective median used to limit
block size is `min(max(penalty_free_zone, short_term_median), 50 * long_term_median)` for
hard-forks 10 to 14. (The Monero Book, Cuprate protocol reference,
`https://monero-book.cuprate.org/consensus_rules/blocks/weights.html`.) **VERIFIED.**

- Arithmetic: at a ~90 KB block and ~1.5-2 KB per transaction (typical size **ASSUMED**), a
  Monero block carries roughly **45-60** transactions, i.e. ~ **0.4-0.5 tx/s**. The dynamic rule
  lets that rise with demand, but the penalty (blocks above the effective median cost the miner
  reward) makes sustained growth a governance question, which is exactly the "Monero weight debate".

**Zcash (shielded transaction size evolution).** A Sprout shielded transaction with two spends and
two outputs is **9,160 bytes**; the corresponding Sapling transaction would be **2,756 bytes**. The
figure is from the Zcash repository's own issue tracker (zcash/zcash issue 4946,
`https://github.com/zcash/zcash/issues/4946`). **VERIFIED** (as the project's own recorded number).
Orchard (ZIP 224) moves the shielded pool to the Pallas/Vesta curve cycle and the Halo 2 proving
system with PLONKish arithmetisation, removing the trusted setup that Groth16 required; a bundle of
actions is covered by a single Halo 2 proof, and the protocol is "arity-hiding", which grows the
anonymity set faster than Sapling. (ZIP 224, *Orchard Shielded Protocol*, Status: Final, created
2021-02-27, `https://zips.z.cash/zip-0224`.) **VERIFIED** (architecture); an exact Orchard byte
figure was not fetched, so its transaction size is **UNCERTAIN** here (it is expected to be below
Sapling's, but do not quote a number without a source).

- Arithmetic on a Bitcoin-shaped chain (1,000,000 vbytes, 10-minute blocks, proof bytes charged at
  full weight, 4 WU/byte as base data): a 2,756-byte Sapling 2-in-2-out transaction weighs
  ~ 11,024 WU, so a block holds ~ **360** of them, i.e. ~ **0.6 tx/s**. If the same bytes were
  witness-discounted to 1 WU/byte they would weigh 2,756 WU and allow ~ **1,450** per block, i.e.
  ~ **2.4 tx/s**. **ASSUMED** (arithmetic; the 2,756-byte input is VERIFIED).

Take-away for the arithmetic, stated plainly: **a privacy proof is typically kilobytes, and a
post-quantum hybrid signature is also kilobytes.** On a Bitcoin-shaped chain both push base-layer
throughput from single-digit tx/s toward roughly one tx/s or below, and the only levers that move it
are proof/signature size, weight discounting, and aggregation or layer-2 batching. There is no
published design in the sources above that carries a per-transaction hybrid PQ signature AND a
per-transaction zero-knowledge proof on a 10-minute base layer and still sustains Bitcoin-level
throughput. That inverse relation is the central scaling finding.

---

## 4. Conflicts between privacy and consensus

The privacy mechanisms a cash system would want impose concrete demands on whatever orders
transactions:

- **Uniform transaction sizes / fixed denominations.** Privacy is best where all transactions look
  alike. Zcash documents this explicitly: the shielded pools form **separate anonymity sets**, spend
  authority is being migrated to a recursion-friendly curve to enable scalability, and the pool
  should hold the majority of activity so transparent transactions become a minority; spending to a
  non-shielded address reveals the value. (ZIP 224, as above.) **VERIFIED.** A consensus layer that
  rewards packing many small transactions (or that lets fees vary by size) directly erodes the
  uniformity privacy needs.
- **Decoy requirements.** Monero's sender privacy is ring signatures with a fixed ring size of 16
  and decoys selected from the blockchain by a gamma distribution, so the network cannot tell which
  ring member is the signer. (docs.getmonero.org, as above; Monero Moneropedia, *Ring Signature*,
  `https://www.getmonero.org/resources/moneropedia/ringsignatures.html`.) **VERIFIED.** This adds
  per-input bytes (the ring) and makes transaction size a function of ring size -- a privacy knob
  that is also a throughput knob.
- **Propagation privacy.** Even a private transaction leaks if the network links it to the origin's
  IP address. Dandelion++ is a lightweight, interoperable networking defence providing formal
  anonymity guarantees against large-scale deanonymisation, and it defends against stronger
  adversaries than the original Dandelion by not assuming participants obey the protocol.
  (Fanti et al., arXiv:1805.11060, submitted 2018-05-28.) **VERIFIED.** Monero ships Dandelion++ but
  its own documentation states it does not protect against an ISP/VPN provider or the first remote
  node in the stem, and that a wallet on a remote node has no IP protection by default -- the user
  must wrap it in Tor or I2P. (docs.getmonero.org, as above.) **VERIFIED.**

Which consensus designs make these easier or harder:

- **Leader-based ordering (PoS/BFT) concentrates the privacy-critical decisions in one proposer.**
  The leader chooses what to include and in what order, and holds the shared mempool. That is a
  censorship and front-running surface, and it means propagation privacy (Dandelion++) can be
  undone at the proposer. HotStuff and Narwhal are explicitly leader-based and orderly
  (arXiv:1803.05069; arXiv:2105.11827). A BFT design also needs a fixed validator set, which is a
  natural deanonymisation target.
- **Nakamoto-style PoW spreads ordering across miners and offers no privileged sequencer**, which is
  friendlier to propagation privacy, but it retains probabilistic finality and (per section 3) low
  base-layer throughput once proofs and PQ signatures are large.
- **Uniform-size and uniform-fee policy is a consensus-level choice.** The SegWit witness discount
  and the Monero dynamic-block-weight penalty are two opposite answers to "how do we price
  bytes so that privacy transactions are not penalised out of existence"; both are governance
  decisions recorded in a specification (BIP 141; the Monero Book).

---

## 5. Post-quantum impact on consensus itself

**PoW under a quantum adversary.** The canonical analysis (Aggarwal, Brennen, Lee, Santha,
Tomamichel, *Quantum attacks on Bitcoin, and how to protect against them*, arXiv:1710.10377,
submitted 2017-10-28; journal *Ledger* vol. 3, 2018-10) finds that Bitcoin's proof of work is
"relatively resistant to substantial speedup by quantum computers in the next 10 years, mainly
because specialized ASIC miners are extremely fast compared to the estimated clock speed of
near-term quantum computers". Grover's algorithm gives only a quadratic speedup on the hash search,
and that does not overcome the ASIC gap on the stated horizon. The paper also analyses Momentum, a
collision-based proof of work, as *more* resistant to quantum speedup, and reviews which
post-quantum signature schemes best fit blockchain efficiency requirements. **VERIFIED.** Wikipedia's
summary of the same point is that Grover could "quadratically reduce the time to find a valid
nonce" and would *very likely* enable a 51% attack if such machines existed -- which is the honest
caveat: the risk is real in principle and muted in the near term by hardware asymmetry.
(**VERIFIED** as a summary; the grading is the paper's, not mine.)

**Signatures, which both PoW and PoS rely on, are the acute risk.** ECDSA (and BIP 340 Schnorr)
rest on the discrete-logarithm problem, which Shor's algorithm breaks; the same paper estimates the
elliptic-curve signatures used by Bitcoin "could be completely broken by a quantum computer as early
as 2027, by the most optimistic estimates". **VERIFIED.** Taproot's own rationale concedes the
hash-hiding defence is weak because a transaction is unprotected while it is being confirmed and
because much of the supply is not under such protection. (BIP 341.) **VERIFIED.**

**Implication for finality and unique ownership.** This is where I must separate the sourced from the
reasoned:

- PoS *finality* is a signed-vote system, so a quantum break of the signature scheme removes the
  authentication of votes; a forge-capable adversary still needs to command stake weight to finalise
  a conflicting chain, but the "one validator, one signature" assumption no longer holds. I did not
  find a peer-reviewed analysis of quantum attacks on a specific PoS finality gadget in this pass,
  so the strength of that attack is **UNCERTAIN**.
- The assumption of **unique ownership** -- that a coin can be spent only by its holder -- is an
  unforgeability assumption over the owner's signing key. A signature-break quantum adversary can
  spend an output whose public key is exposed. BIP 341's rationale states that keeping the key
  hidden behind a hash is only very weakly protective. **VERIFIED** (as a statement about the
  protection being weak); the consequence for a given system's exposure is **ASSUMED**.
- The design conclusion follows directly: **PQ signatures are a consensus-relevant choice, not just
  a wallet choice.** A hybrid (classical + PQ) signing key must be part of the transaction format,
  and section 3 shows that decision drives base-layer throughput.

---

## 6. Light clients in a private system

**The tension.** A private system wants a wallet to learn about its own coins without revealing
which coins are its. Conventional SPV works the opposite way:

- **BIP 37 (bloom filters).** A client uploads a Bloom filter of the data it cares about to a full
  node, which then sends matching transactions. The BIP text is explicit that Bloom filters "offer
  virtually zero privacy" in most implementations and that malicious full nodes can omit critical
  data with little risk of detection, while honest nodes face a DoS vector from crafted filters.
  (BIP 37, assigned 2012-10-24, Status: Deployed,
  `https://github.com/bitcoin/bips/blob/master/bip-0037.mediawiki`.) **VERIFIED.** For a private
  system, telling a server your watch-set is exactly the leak to avoid.
- **BIP 157/158 (client-side block filtering, "Neutrino").** Instead of the client sending a filter,
  full nodes generate deterministic per-block filters; the client downloads filters, matches
  locally, and requests full blocks only on a match. Because filters are deterministic and blocks
  can be fetched from any peer, the client no longer hands its addresses to one server, and it can
  verify filter correctness against a filter-header chain. The BIP itself notes that "extremely
  privacy conscious light clients may opt to anonymously fetch blocks using advanced techniques such
  as Private Information Retrieval". (BIP 157, assigned 2017-05-24, Status: Deployed.) **VERIFIED.**

**Published PIR designs for light clients.** Private Information Retrieval lets a client fetch an
item from a server without revealing which item. Two blockchain-specific applications were found:
*Applying Private Information Retrieval to Lightweight Bitcoin Clients* (arXiv:2008.11358,
2020-08), which argues Bloom filters are insufficient and constructs an SPV protocol using PIR with
low bandwidth and latency; and *Private Transaction Retrieval for Lightweight Bitcoin Clients*
(IEEE, DOI 10.1109/..., document 10168270; the "BIT-PIR" scheme), which tailors a PIR scheme to the
Bitcoin transaction-query pattern. **VERIFIED** (titles and abstracts were read from the search
index and the arXiv PDF listing) -- but the headline bandwidth/latency numbers inside were not
extracted, so any specific performance claim is **UNCERTAIN** here.

**What a private system's light client must therefore confront** (reasoned from the above, marked
**ASSUMED**): full-node-grade privacy means the client either downloads and matches filters itself
(Neutrino-style, bandwith-heavy but private), or queries via PIR (round-trip-heavy but private), or
leans on a trusted remote node (the Monero default, which its own docs flag as no IP protection
unless wrapped in Tor/I2P, **VERIFIED** from docs.getmonero.org). A design that wants both strong
privacy and a lightweight client is choosing among those three cost profiles, and the consensus
layer's choice of filter commitments (as in BIP 157) or their absence changes how cheap the
private option is.

---

## Numbers I did not verify (do not quote these as measured)

- ML-DSA-65 signature (3,309 B) and public-key (1,952 B) sizes: **ASSUMED** from FIPS 204; re-verify
  before a decision turns on them.
- Typical Monero transaction size (~1.5-2 KB) and the derived 0.4-0.5 tx/s: **ASSUMED** inputs.
- Orchard transaction byte size: **UNCERTAIN** (only the architecture is VERIFIED from ZIP 224).
- Every "tx/s" figure in section 3 is an **arithmetic** result on stated assumptions, not a
  measurement of a running system.
- PHANTOM's behaviour "in the presence of conflicting blocks": **UNCERTAIN** (third-party source).
- The strength of a quantum attack against a specific PoS finality gadget: **UNCERTAIN** (no
  peer-reviewed source fetched this pass).

## Fix plan / Next step

This is an evidence base, so "done" means the reader can decide with sources in hand. The open gaps
that a next pass should close, each cheap:

1. Fetch FIPS 204 to turn the ML-DSA-65 sizes from ASSUMED into VERIFIED, then recompute section 3.a.
2. Fetch the Zcash protocol specification or a Zcash engineering post to pin an Orchard
   transaction size, closing the UNCERTAIN line in section 3.b.
3. Fetch one peer-reviewed paper on quantum attacks against a named PoS gadget (if one exists) to
   firm up section 5's finality paragraph.
4. Extract the bandwidth/latency numbers from the two PIR papers (arXiv:2008.11358 and BIT-PIR) to
   make section 6's light-client cost comparison quantitative.
5. Fetch the PHANTOM paper directly (IACR ePrint 2018/104 PDF) to confirm the conflict-block
   degradation claim rather than relying on a third-party citation.
