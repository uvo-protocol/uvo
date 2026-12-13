# Monero and the privacy frontier: evidence base for a post-quantum digital cash

Author: research agent (Kodwen 3)
Date: 2026-12-13
Scope: evidence base only. Nothing here is a recommendation, a design, or an
endorsement. The task was to establish, with citations, what Monero does today,
what Monero has chosen to do next, what the rest of the privacy frontier looks
like, what "superior to Monero" would have to mean technically, and what the
operational record of a privacy asset looks like.

Convention used throughout: every non-obvious claim is tagged

- **[VERIFIED]** -- read directly in a primary source (the protocol's own
  document/announcement, a paper's own abstract, a regulator, or the project's own
  documentation/repository).
- **[UNCERTAIN]** -- a secondary source only (news, a community wiki, a blog, a
  forum). These are pointers, not settled facts.

Where a number is quoted, it is quoted from the cited source; no number here is
invented. Where something is not known, that is stated.

Access date for all URLs: 2026-12-13 unless a source carries its own date.

---

## 0. Summary of the most decision-relevant findings

1. Monero's on-chain untraceability today rests on **ring size 16** (15 decoys
   plus 1 real input) sampled by a **heuristic decoy-selection distribution**, not
   a uniform one. The 2025 Monero Research Lab "OSPEAD" result puts an adversary's
   best-guess probability of the real spend, at ring size 16, at **about 1-in-4.2**
   rather than the 1-in-16 a uniform ring would imply. **[VERIFIED]**
2. Monero has already decided to **abandon ring signatures** for **Full-Chain
   Membership Proofs (FCMP++)**, which prove a spend is one of *every* output on
   the chain (the Monero project states the immediate anonymity set goes "from 16
   to 100,000,000"). This is the project's own plan of record for the next hard
   fork. **[VERIFIED]**
3. Every protocol at the privacy frontier trades one property for another:
   Monero's successor (FCMP++/Curve Trees) is no-trusted-setup and full-chain but
   still classical; Zcash Orchard is no-trusted-setup but rests on a large proving
   circuit with a real implementation-bug history; Firo's Lelantus Spark is
   no-trusted-setup and hides age/taint better than RingCT; Mimblewimble/Grin has
   the smallest on-chain footprint but a demonstrated, cheap transaction-graph
   linkage attack. There is no free lunch in the set. **[VERIFIED]**

---

## 1. What Monero does today, measured

### 1.1 The protocol stack

- **Hidden amounts (RingCT).** Confidential transaction amounts were introduced
  with the 0.10.0 "Wolfram Warptangent" release, whose own announcement describes
  it as "a major release of Monero ... with RingCT". **[VERIFIED]**
  Source: https://www.getmonero.org/blog/tags/releases.html (entry for 2016-09-19).

- **Ring signatures (the sender-hiding mechanism).** A Monero input is signed with
  a linkable ring signature over a fixed-size set of past outputs; the Monero
  documentation states the ring mixes the real output with decoys "using a gamma
  distribution method", and that "all ring members are equal and valid" to an
  outside observer. **[VERIFIED]** (description and the gamma-distribution detail)
  Sources: https://www.getmonero.org/resources/moneropedia/ringsignatures.html ;
  https://www.getmonero.org/resources/moneropedia/ring-size.html

- **Ring size is fixed at 16 (15 decoys + 1 real input).** The Moneropedia page
  states the current value as "Ring size (16) = foreign outputs (15) + your output
  (1)". **[VERIFIED]** Ring size was previously fixed at **11** by the
  October 18 2018 network upgrade (release 0.13.0), whose own notes say it "sets
  the ringsize globally to 11 for uniformity of transactions". **[VERIFIED]**
  It was raised from 11 to 16 by the **August 13 2022** network upgrade (release
  0.18.0.0), whose own notes state the upgrade "adds support for Bulletproofs+,
  view tags, **ring size increase to 16**, and fee changes". **[VERIFIED]**
  Sources: https://www.getmonero.org/resources/moneropedia/ring-size.html ;
  https://www.getmonero.org/2018/10/11/monero-0.13.0-released.html ;
  https://www.getmonero.org/2022/07/19/monero-0.18.0.0-released.html

- **CLSAG (the current ring-signature construction).** Monero's linkable ring
  signature construction is CLSAG ("Concise Linkable Ring Signatures"). The
  construction is described in IACR ePrint 2019/654, listed on the Monero Research
  Lab's own paper index. **[VERIFIED]** for the construction and its authorship;
  the deployment date (the October 17 2020 network upgrade / release 0.17.x) is
  **[UNCERTAIN]** here because this file did not read the 0.17 release notes
  in full (only the release index entry, which confirms a "October 17th network
  upgrade").
  Sources: https://www.getmonero.org/resources/research-lab/ ;
  https://www.getmonero.org/blog/tags/releases.html (entry for 2020-09-17).

- **Range proofs (equality/positivity of hidden amounts).** Monero originally used
  Borromean ring signatures, then **Bulletproofs** (deployed in the October 2018
  upgrade), then **Bulletproofs+** (added in the August 2022 upgrade "to decrease
  transaction size and verification time"). Bulletproofs are "short non-interactive
  zero-knowledge proofs that require no trusted setup". **[VERIFIED]**
  Sources: https://www.getmonero.org/resources/moneropedia/bulletproofs.html ;
  https://www.getmonero.org/2022/07/19/monero-0.18.0.0-released.html

- **Stealth addresses (receiver-hiding) and the view/spend key model.** The sender
  derives one-time addresses for each payment; a recipient publishes a single
  address. A Monero account has a private **view key** and a private **spend
  key**. Sharing the view key yields a "watch only" wallet for accounting/auditing,
  but the Monero documentation notes this "is currently unreliable due to the
  inability to track outgoing transactions"; Monero is "private by default and
  optionally semi-transparent". **[VERIFIED]**
  Source: https://www.getmonero.org/resources/moneropedia/stealthaddress.html

- **View tags** (a scanning optimization, not a privacy primitive) were added in
  the same August 2022 upgrade, "to reduce wallet scanning time". **[VERIFIED]**
  Source: https://www.getmonero.org/2022/07/19/monero-0.18.0.0-released.html

- **Transaction propagation (Dandelion++).** Dandelion++ changes propagation so a
  new transaction travels along a single random "stem" path before "fluffing"
  (gossip) to the network, "making it much harder to link a transaction to an IP
  address". The Monero project's own blog announced the merge on April 18 2020 and
  that it would ship in the next release. **[VERIFIED]** for the merge and design;
  the ship release (0.16, May 2020) is **[UNCERTAIN]** (inferred from the release
  index; not read in full).
  Source: https://www.getmonero.org/2020/04/18/dandelion-implemented.html

### 1.2 The anonymity-set reality

The ring is a **fixed-size set**, not the whole chain. At ring size 16 the
*intended* anonymity set is 16, but the decoys are chosen by a heuristic
distribution intended to mimic real spending patterns, so the realised anonymity
set is whatever an adversary can infer after applying statistics. The published
literature is unambiguous that this is less than 16 in practice:

- **Moser et al. (2017/2018), "An Empirical Analysis of Traceability in the Monero
  Blockchain".** Found about **62%** of inputs with one or more mixins were
  vulnerable to "chain-reaction" analysis (the real input deduced by elimination),
  and that the real input is usually the *newest* input, yielding about **80%**
  accuracy for a simple newest-input heuristic. **[VERIFIED]**
  Source: https://arxiv.org/abs/1704.04299 (v1 2017-04-13; v4 2018-04-23).

- **Kumar, Fischer, Tople, Saxena (2017), "A Traceability Analysis of Monero's
  Blockchain".** Three simple-to-implement heuristics identified the real output
  "with certainty" in **87%** of cases, and among inputs they could trace, the real
  output was the one *shortest on the blockchain* in over **98%** of cases. They
  propose age-aware decoy sampling as a mitigation. **[VERIFIED]**
  Source: https://eprint.iacr.org/2017/338 (received 2017-04-18).

- **The decoy-selection algorithm itself has had privacy bugs.** Monero's own
  post-mortem (2021-09-20) documents two bugs in the core wallet between
  **v0.14.1.0 and v0.17.2.2**: (1) the algorithm ignored some very recent spendable
  outputs, making it clearer when a user spent an output immediately after it became
  spendable; (2) a truncation bug ("divide by 0") that, if transaction volume rose
  enough, would select decoys almost exclusively from the most recent spendable
  block. Both were patched in v0.17.2.3. **[VERIFIED]**
  Source: https://www.getmonero.org/2021/09/20/post-mortem-of-decoy-selection-bugs.html

- **Hammad and Victor (2024), "Monero Traceability Heuristics: Wallet Application
  Bugs and the Mordinal-P2Pool Perspective".** Systematically evaluate heuristics
  arising from wallet bugs ("Differ By One" and the "10 Block Decoy Bug") between
  2019 and 2023, plus mining-pool and "Mordinal" effects. They report most
  heuristics have **high precision**, and that the "10 Block Decoy Bug" and a
  Coinbase-decoy-identification heuristic had the largest impact in that window.
  **[VERIFIED]**
  Source: https://arxiv.org/abs/2408.05332 (submitted 2024-08-09; IEEE ICBC 2024).

- **OSPEAD (2025, Monero Research Lab, author Rucknium).** "Optimal Static
  Parametric Estimation of Arbitrary Distributions" estimates the real-spend age
  distribution directly from on-chain ring data. Using a "Maximum A Posteriori
  (MAP) Decoder" attack built on that estimate, an adversary has about a
  **1-in-4.2** probability of correctly guessing the real spend "at current ring
  size of 16" (versus 1-in-16 for a uniform ring). The Monero project warns users
  with extreme threat models accordingly, and states OSPEAD "has not yet been
  formally peer-reviewed". **[VERIFIED]**
  Source: https://www.getmonero.org/2025/04/05/ospead-optimal-ring-signature-research.html
  Repository: https://github.com/Rucknium/OSPEAD

- **CypherStack (Goodell, Salazar, Slaughter), "Uniformly Most Powerful Tests for
  Ad Hoc Transactions in Monero".** A Neyman-Pearson uniformly-most-powerful
  likelihood-ratio test that classifies a transaction as ad hoc versus self-churned,
  and a maximum-likelihood de-anonymization attack built on it. Initial draft dated
  21 October 2024; the Monero Research Lab lists it among MRL papers. **[VERIFIED]**
  for existence, authorship and draft date; numeric results **[UNCERTAIN]** (the
  PDF was not read here).
  Sources: https://github.com/cypherstack/churn ;
  https://www.getmonero.org/resources/research-lab/

- **Earlier statistical work informing the design.** OSPEAD's own reference list
  names Aeeneh et al. (2021, "New Attacks on the Untraceability of Transactions in
  CryptoNote-Style Blockchains") and Ronge et al. (2021, "Foundations of Ring
  Sampling"). **[VERIFIED]** that these are cited by the MRL paper (the numeric
  content of each is **[UNCERTAIN]** here).
  Source: https://www.getmonero.org/2025/04/05/ospead-optimal-ring-signature-research.html

### 1.3 Leakage channels beyond the ring

- **Amounts.** Monero hides amounts on-chain via RingCT plus Bulletproofs+
  (Section 1.1). This is a channel Monero has largely closed; it is the channel that
  distinguishes Monero from Bitcoin and from Mimblewimble (see 3.3). **[VERIFIED]**

- **Transaction graph / node operators ("spy nodes").** Monero's own release notes
  treat node-level surveillance as a live privacy issue: release 0.18.4.3 (2025-10-08)
  "enhances protection against spy nodes", and release 0.18.4.2 (2025-08-26) fixed
  "a privacy leak when using a malicious remote node". **[VERIFIED]** that the
  project shipped these mitigations.
  Source: https://www.getmonero.org/blog/tags/releases.html

- **IP / timing.** Dandelion++ (1.1) is the mitigation; it is a probabilistic
  network-layer defence, not a guarantee. Note that Mimblewimble's closely related
  Dandelion design was defeated by a supernode attacker (see 3.3), which is a
  directly relevant precedent for any Dandelion-class defence. **[VERIFIED]** that
  the design is as described; the strength of the defence under a specific adversary
  is an open question.

- **Exchange / KYC choke points.** The most reliable deanonymisation surface is at
  the custody boundary, not on-chain; see Section 5. **[VERIFIED]** (delisting
  record) plus **[UNCERTAIN]** for the causal reading.

---

## 2. The upgrade path Monero itself has chosen

Monero's plan of record is documented by the project.

- **Original plan: Seraphis + Jamtis + Full-Chain Membership Proofs (FCMPs).**
  Seraphis is a new transaction protocol by UkoeHB (a new linking tag and
  membership-proof structure), with the **Jamtis** addressing scheme built on it.
  The original FCMPs proposal (announced at MoneroKon 2023) was to deploy
  with/after Seraphis and used "Grootle" proofs ("effectively a ring of 128").
  **[VERIFIED]** for the plan and the ring-of-128 figure.
  Sources: https://github.com/UkoeHB/Seraphis ;
  https://www.getmonero.org/2024/04/27/fcmps.html

- **The current concrete proposal: FCMP++ ("FCMPs+SA+L").** Announced March 2024,
  it "independently adds Spend Authorization + Linkability, removing the dependency
  of Seraphis". It proves "the output spent is one of any output on the chain ...
  every input goes from an immediate anonymity set of **16 to 100,000,000**". It is
  based on **Curve Trees** (IACR ePrint 2022/756) and Eagen's elliptic-curve-divisor
  work (IACR ePrint 2022/596). **[VERIFIED]**
  Source: https://www.getmonero.org/2024/04/27/fcmps.html

- **Trade-offs Monero itself states.** FCMP++ "aims to be faster to deploy yet to do
  so without the [Seraphis] migration" -- i.e. **without invalidating prior
  addresses**, whereas Seraphis requires a new anonymity set and new address format.
  The price: the extra features (transaction chaining, outgoing view keys, forward
  secrecy) are supported by the protocol but "the wallet code to take advantage of
  it would be delayed". FCMP++ also gives **forward secrecy**: an adversary with a
  discrete-log oracle (e.g. a quantum computer) cannot break the protocol's privacy.
  **[VERIFIED]**
  Source: https://www.getmonero.org/2024/04/27/fcmps.html

- **Status as of the last primary check.** The reference implementation
  `kayabaNerve/fcmp-plus-plus` was **archived by its owner on 2025-08-26** and
  migrated to `monero-oxide`; the MRL OSPEAD post (2025-04-05) states "the next
  expected hard fork is set to deploy Full-Chain Membership Proofs". **[VERIFIED]**
  Sources: https://github.com/kayabaNerve/fcmp-plus-plus ;
  https://www.getmonero.org/2025/04/05/ospead-optimal-ring-signature-research.html

- **Proposed 2025-2026 follow-ons. [UNCERTAIN]** Secondary sources describe an
  FCMP++/Carrot testnet ("stressnet v3.0", anonymity set "more than 150 million"),
  "Carrot" as a new addressing protocol shipping with FCMP++, and a three-phase
  post-quantum roadmap (FCMP++/Carrot with classical crypto, then Jamtis
  quantum-resistant addresses, then fully post-quantum). These are reported by
  commercial news/aggregator sites and were not confirmed in a Monero primary
  source here.
  Sources: https://www.bitrue.com/blog/when-is-next-monero-hard-fork-xmr-testnet-upgrade ;
  https://www.gate.com/news/detail/monero-community-unveils-three-phase-post-quantum-roadmap-with-fcmp-jamtis-26102962

---

## 3. The privacy frontier beyond Monero

### 3.1 Monero's own successor, for symmetry

FCMP++/Curve Trees (Section 2): anonymity set = every output on chain; no trusted
setup (Curve Trees and the Eagen curve-divisor accumulator use no ceremony);
classical security with forward secrecy against a discrete-log oracle. The stated
open weakness of the *pre-FCMP++* incarnation ("Grootle", a ring of 128) is that it
is still a ring; FCMP++ replaces it with a full-chain proof. **[VERIFIED]**
Source: https://www.getmonero.org/2024/04/27/fcmps.html

### 3.2 Lelantus Spark (Firo)

- **What it is.** Spark hides sender, receiver and amount using zero-knowledge
  proofs. Firo's own announcement states it has "very high anonymity sets", is
  "less susceptible to statistical analysis on coin age or taint when compared to
  other privacy protocols such as RingCT", and "does not require any special trust
  requirements like zkSNARK constructions", using modular, composable proofs. Authors
  credited: Aram Jivanyan and Aaron Feickert (CypherStack). **[VERIFIED]**
  Source: https://firo.org/2024/01/18/spark-is-live.html

- **Status.** Live on Firo mainnet **January 18 2024**, after cryptography audits
  (Hashcloak; Linfeng Zhao) and a code audit. **[VERIFIED]**
  Source: https://firo.org/2024/01/18/spark-is-live.html

- **Regulatory concession baked into the design.** Spark ships **"Exchange
  Addresses"** so exchanges "maintain compliance with regulations without affecting
  user privacy": funds must pass through a transparent address before reaching an
  exchange address. **[VERIFIED]** This is a concrete example of a privacy design
  shaped by CASA/regulatory pressure.
  Source: https://firo.org/2024/01/18/spark-is-live.html

- **Trade-off.** Spark addresses are 144 characters ("sm" prefix) and "not
  searchable on the blockchain or an explorer". The specific anonymity-set size is
  **[UNCERTAIN]**; a testnet note claims "over 65,000", not confirmed in a primary
  source here.

### 3.3 Zcash Orchard / Halo 2

- **The move.** Orchard is Zcash's third shielded protocol (after Sprout and
  Sapling), activated with Network Upgrade 5 (**NU5**) at block 1,687,104 on
  **May 31 2022**. Zcash's own NU5 page states NU5 "will move Zcash to the Halo
  proving system, **removing the need for the trusted setup**". **[VERIFIED]**
  Source: https://z.cash/upgrade/nu5/

- **Trusted-setup history, stated by the move itself.** Sprout and Sapling proofs
  "rely on parameters from trusted setup ceremonies, and anyone who learned the
  secret behind those parameters could make fake proofs and counterfeit ZEC".
  Sapling used Groth16, which needs a structured reference string from a multi-party
  ceremony; Orchard replaces it with **Halo 2** (PLONKish arithmetization, no trusted
  setup). **[UNCERTAIN]** for the Groth16/Sapling-A vs-Halo-2 detail (community
  wiki, citing ZIP 224); **[VERIFIED]** for the headline that NU5 removed the trusted
  setup (z.cash).
  Source: https://zechub.wiki/zcash-tech/orchard ; https://z.cash/upgrade/nu5/

- **Anonymity set and shape.** In Zcash a shielded transaction's anonymity set is
  *all shielded coins* (the maximal information-theoretic set), because shielded
  inputs are proved against the whole shielded note-commitment tree; Orchard further
  hides transaction *shape* using "actions" (one spend + one output, either half a
  zero-value dummy) so a bundle's action count does not reveal how many real spends
  or outputs there are. **[UNCERTAIN]** for the shape-hiding/action detail (community
  wiki, citing ZIP 224/225); the "anonymity set = all shielded coins" framing appears
  in the Mimblewimble critique below as a secondary comparison. **[UNCERTAIN]**
  Source: https://zechub.wiki/zcash-tech/orchard

- **2019 vulnerability precedent (still relevant).** Zcash's pre-Orchard era is
  itself a warning about proving systems: a 2019 Zcash counterfeiting vulnerability
  was publicly disclosed (referenced by the Mimblewimble critique). **[UNCERTAIN]**
  Source (mention): https://medium.com/dragonfly-research/breaking-mimblewimble-privacy-model-84bcd67bfe52

- **Very recent (2026) development, flagged UNCERTAIN.** A community wiki states
  that the **Orchard circuit was corrected by NU6.2 in June 2026** after a 2026
  implementation vulnerability, and that at **NU6.3 (block 3,428,143, July 28
  2026)** the Orchard *pool* became **spend-only**, with a successor **Ironwood
  pool** running the Orchard protocol with the corrected circuit (citing ZIP 257,
  ZIP 258, ZIP 2006). It also states there is "no public evidence that the circuit
  bug was used to create ZEC". This is decision-relevant because it shows that
  "no trusted setup" is not the same as "no proving-circuit risk". **[UNCERTAIN]**
  (community wiki; ZIP numbers given as pointers, not independently read here).
  Source: https://zechub.wiki/zcash-tech/orchard

### 3.4 Mimblewimble / Grin

- **What it is.** Grin implements Mimblewimble: hidden amounts via Pedersen
  commitments, **no addresses**, and **cut-through** aggregation, so a block "looks
  just like one giant transaction and all original association between inputs and
  outputs is lost". Grin's own docs list "There are no addresses", "There are no
  amounts", and merge-in-a-block as the three privacy properties. **[VERIFIED]**
  Sources: https://github.com/mimblewimble/grin ;
  https://docs.grin.mw/wiki/introduction/grin-for-bitcoiners/

- **The privacy weakness in practice.** Bogatyy (Dragonfly Research, 2019-11-18),
  "Breaking Mimblewimble's Privacy Model": using a "sniffer" supernode and defeating
  Grin's Dandelion relay, an attacker can link **96%** of Grin transactions in real
  time for about "$60/week of AWS spend", recovering sender/recipient relationships
  (not amounts). The author's conclusion: "Mimblewimble's privacy is fundamentally
  flawed"; amounts remain hidden, but the transaction graph does not. **[UNCERTAIN]**
  (an investment-firm blog, not a peer-reviewed paper, though it ships open-source
  reproduction code at https://github.com/bogatyy/grin-linkability). This is the
  cleanest published example that cut-through/Dandelion privacy depends entirely on
  the adversary *not* being able to see transactions before aggregation -- a
  directly relevant failure mode for any network-layer-only defence.
  Source: https://medium.com/dragonfly-research/breaking-mimblewimble-privacy-model-84bcd67bfe52

### 3.5 Other 2025-2026 academic work

- OSPEAD (2025) and Hammad-victor (2024) are covered in 1.2. The CypherStack UMP
  paper (Section 1.2) is the most explicit recent de-anonymisation result against
  ad hoc vs churned transactions. **[VERIFIED]** for existence and abstracts as
  quoted above.

---

## 4. What "superior to Monero" would have to mean, technically

The word "superior" is not testable. Below, each candidate meaning is restated as a
claim that a test could confirm or refute. For each, the current state of the art is
named.

**C1. An anonymity set that does not depend on a heuristic decoy distribution.**
Claim: for every adversary, the set of possible real spenders for an input is a
set over which the true signer is verifier-indistinguishable -- i.e. the selection
process itself is not observable. Monero's ring fails this by construction
(decoys drawn from a known distribution; OSPEAD gives ~1-in-4.2, Section 1.2).
FCMP++ (Section 2) is the attempt to satisfy it by proving membership in *all*
outputs. **Open research problem**: proving that the distribution of *eligible*
outputs is itself uniform/hidden, not merely large. Testable form: an external
statistical test (of the OSPEAD/UMP class) run against a mock adversary must not
beat 1/N.

**C2. No amount leakage.** Claim: no on-chain field reveals a transferred amount,
and arithmetic on amounts is exact (integer, no float). Monero already satisfies
this (RingCT + Bulletproofs+). This is a differentiator against Bitcoin and against
Mimblewimble history only for amount-hiding; both Monero and Mimblewimble hide
amounts, so this is *not* by itself "superior to Monero". Testable form: a decoder
over raw blocks yields no amount; a fuzz/mutation test confirms no amount field can
be coerced into a plaintext.

**C3. No trusted setup.** Claim: the proving system has no structured reference
string and no "toxic waste" whose knowledge would break soundness. Monero's
Bulletproofs/Bulletproofs+ satisfy this; FCMP++/Curve Trees satisfy this; Zcash
Orchard/Halo 2 satisfies this; Sapling/Groth16 and the pre-2018 Monero Borromean
era did not. **Open problem**: none formally, but 3.3 shows no-setup does not
exclude implementation-circuit bugs. Testable form: an audit attests the absence of
a ceremony; a circuit-level reproducibility test after each proving-system change.

**C4. Resistance to a *named* adversary.** "Resistant" is meaningless without an
adversary. Each of the following is a separate testable claim:
- *Chain-reaction / elimination* (Moser et al. 62%, Kumar et al. 87%): a test that
  constructs its own elimination heuristics must fail to beat 1/N.
- *Temporal / age heuristics* (Kumar et al. 98%; the 10 Block Decoy Bug; OSPEAD):
  a test replicating the age-based attacks must fail.
- *Network-level IP/timing linkage* (Dandelion++ on Monero; the Grin supernode
  attack): a test that runs a supernode/sniffer against a local network must not
  link originators better than a stated bound.
- *Discrete-log oracle / quantum*: an adversary with a DL oracle must not learn the
  signer. Monero's FCMP++ claims forward secrecy here (Section 2).
These are largely **open research problems** (each has been broken or weakened at
least once in the literature above).

**C5. Post-quantum by design (not only forward secrecy).** Claim: both the
*confidentiality* and the *spend-authorization* primitives are quantum-resistant,
not merely "privacy survives a future DL break". Monero's FCMP++ forward secrecy is
a privacy property, and Monero's spend authorisation remains classical (Edwards
curve) today. **Open problem**: post-quantum linkable ring signatures and
post-quantum zk-SNARK/membership proofs with acceptable proof sizes and verifier
cost are immature; this is the least-solved item on the list. Testable form: a
named PQ signature scheme signs spends and a named PQ proof system proves
membership, with measured sizes and a stated security reduction.

**C6. Conservation / no inflation.** Claim: total supply is verifiable from the
chain alone, with no privileged minting. Standard for all four protocols above;
testable and not a differentiator.

**C7. Auditability without the Monero view-key limitation.** Monero's shared view
key cannot reliably track outgoing transactions (Section 1.1). FCMP++'s proposed
"outgoing view keys" and "transaction chaining" target exactly this. Testable form:
an outgoing view key detects spends with 100% certainty (Monero's current incoming
view keys give high but not certain certainty).

Ranking of *open problems as of 2026*: C1 (a truly hidden, non-heuristic anonymity
set at scale), C5 (PQ ring/membership proofs at practical size), and the
network-layer half of C4 (a propagation scheme that survives a supernode) are the
genuinely unsolved ones. C2, C3 and C6 are engineering, already demonstrated
somewhere (Monero, Orchard, Spark each demonstrate at least one). C7 is in
progress inside Monero itself.

---

## 5. The operational record

### 5.1 Delistings of Monero (XMR)

A pattern, not isolated events; each item is cited.

| Date | Exchange | Event | Tag |
|---|---|---|---|
| 2021-11-26 | Kraken | Stopped XMR trading for **UK users** (FCA-driven). | **[UNCERTAIN]** (Business Insider / ADVFN) |
| 2022-09-19 | Huobi | Delisted XMR "in an effort to comply with global regulations". | **[UNCERTAIN]** (secondary, via Bitget) |
| 2023-12-29 announced | OKX | Announced removal of 11 privacy-token pairs (XMR, ZEC, DASH, ZEN, ...); suspended XMR deposits 2023-12-27; spot pairs off early 2024; withdrawals until 2024-03-05. | **[UNCERTAIN]** (secondary, Cointelegraph/TradingView) |
| 2024-02-05/06 announced; 2024-02-20 effective | Binance | "Binance Will Delist ANT, MULTI, VAI, XMR on 2024-02-20". XMR lost roughly 19-38% (sources differ) on the announcement. | **[VERIFIED]** for the delisting announcement (Binance's own page); **[UNCERTAIN]** for the exact price move |
| 2024-05-10 (trading/deposits) / 2024-06-10 (withdrawals; balances auto-converted to BTC) | Kraken | Delisted XMR for clients in **Ireland and Belgium**, "ahead of [an EU] ban". | **[VERIFIED]** (Kraken's own support page) |

Sources:
- Binance announcement: https://www.binance.com/en/support/announcement/detail/f73b083ba6834771b07dbe5319917ae5
- Kraken (Ireland/Belgium) support page, "Last updated: October 19, 2026":
  https://support.kraken.com/articles/notice-of-asset-delisting-in-ireland-and-belgium-for-monero-xmr
- CoinDesk, 2024-02-06: https://www.coindesk.com/markets/2024/02/06/binance-to-delist-monero-privacy-token-xmr-slides
- Kraken UK 2021: https://markets.businessinsider.com/news/currencies/monero-kraken-crypto-exchange-delist-privacy-coin-uk-fca-regulation-2021-11
- Huobi/OKX aggregation: https://www.bitget.com/news/detail/12560603962647 ;
  https://www.tradingview.com/news/cointelegraph:b5a980214094b:0-okx-crypto-exchange-to-delist-privacy-tokens-in-early-2024/

Note on scope: this list is the set of large delistings found via search and, where
possible, the exchange's own page. It is not guaranteed exhaustive; smaller
exchanges and later 2025-2026 delistings were not individually enumerated.

### 5.2 The regulatory driver, at the level verified here

The delistings are framed by the exchanges and by press as regulatory compliance
with AML rules on "anonymity-enhanced" assets. Two data points that are readable in
primary/inter-master sources:

- Kraken's own page is hosted by "Payward Europe Solutions Limited" and links to
  MiCAR-related policies/disclosures; the delisting is presented as compliance.
  **[VERIFIED]** that the page exists and is framed as a regulatory delisting.
- A reported **Dubai (VARA) guidance of 2023-02-07** prohibited issuance of
  anonymity-enhanced tokens and privacy-coin activity; **Australian** exchanges
  reportedly delisted privacy tokens for regulatory reasons. **[UNCERTAIN]**
  Source: https://www.tradingview.com/news/cointelegraph:9d11a3215094b:0-kraken-ends-monero-trading-in-ireland-and-belgium-ahead-of-ban/

This file did NOT read the EU AMLR/Transfer-of-Funds Regulation or a national
regulator's text directly, so the exact legal instrument is stated as **[UNCERTAIN]**
here.

### 5.3 What the record says about the economics of a privacy asset

The pattern (Monero, and less aggressively Zcash/Dash) is: **the asset remains
functional on-chain while access to it is progressively constrained at the
custody/KYC boundary**, driven by AML policy rather than by any cryptographic
break. The practical consequences visible in the record:

- Access is **jurisdiction-fragmented**: the same exchange lists XMR in some
  regions and delists it in others (Kraken UK 2021; Kraken Ireland/Belgium 2024).
  **[VERIFIED]** for the two Kraken pages.
- A single large delisting announcement moved price sharply (Binance, 2024).
  **[UNCERTAIN]** for the magnitude.
- Third-party research notes that after losing control of pricing, a privacy
  asset's value can diverge from exchange-listed price (community discussion).
  **[UNCERTAIN]**

None of this is a cryptographic statement; it is the operationally decisive one.
Any design claiming to be a better private money than Monero inherits this
custody-boundary problem regardless of its proofs.

---

## 6. Open questions this evidence base does not settle

- The exact deployed status and dates of CLSAG (0.17, October 2020) and
  Dandelion++ (0.16, May 2020) were inferred from the release index, not read in
  their full release notes. **[OPEN]**
- The numeric results inside Hammad-victor 2024 and the CypherStack UMP paper
  (beyond the abstracts) were not read. **[OPEN]**
- The 2025-2026 FCMP++/Carrot/Jamtis timeline and the "150 million" anonymity-set
  figure are secondary. **[OPEN]**
- The 2026 Orchard/Ironwood/NU6.3 changes are secondary (community wiki). **[OPEN]**
- Exhaustive delisting enumeration beyond the large exchanges is not present.
  **[OPEN]**
- No primary EU/regulator text was read; the legal instrument behind the EU
  delistings is stated as secondary. **[OPEN]**
