# Fee-less settlement designs, and what the two local `feeless` archives actually contain

Repository: `E:\gh\uvo` (UVO, the reference implementation of a deterministic value-object
specification). This is an evidence base for a future post-quantum, privacy-first digital cash
system. It is NOT a recommendation and it does not pick a design.

Author: research pass, 2026-12-13. Scope: the single artifact written is this file. No file
outside `E:\gh\uvo\research` was modified; the two `H:` archives were only read.

## How to read the verification tags

- **VERIFIED** = a file was opened and read in this session (an archive file, or a webpage fetched
  now from the project's own documentation / a primary protocol document). The command or URL is
  named.
- **ASSUMED** = reasoned, recalled from prior knowledge, or taken from a secondary source I did
  not fetch in this session. Every ASSUMED claim says so on its own line or in its own column.
- **NOT-FOUND** = I tried to read it and it failed; the failure is stated exactly.

Method: PowerShell 7 on Windows, `rg` and `Get-ChildItem` only for reading (never a build), and
the built-in page fetcher for the web sources. All fetches are dated 2026-12-13.

---

# Half 1 -- the two local archives

## 1.1 What was checked, and how

Commands run (all read-only; nothing was built, installed, or executed from the archives):

- `Test-Path` on `H:\OldGitHub\feeless` and `H:\OldGitHub\feeless_old`.
- `Get-ChildItem -Recurse` on both (excluding `.git`, `node_modules`, `target`).
- `Get-Content` on every text source/config file in both trees.
- `git -C H:\OldGitHub\feeless log --all --decorate`, `branch -a`, `remote -v`, `stash list`,
  `status -s`, `ls-files`, `reflog --all`, `tag`, `fsck --unreachable`.
- `Compare-Object` of the two `assembly/index.ts` and the two `asconfig.json`.
- a recursive search for any `*.md`, `*.txt`, `*.adoc`, `*.rst` under both trees.

## 1.2 `H:\OldGitHub\feeless` -- what it is

**VERIFIED** (`Get-ChildItem`, `Get-Content`, `git`): it is a git repository, remote
`https://github.com/dragoscv/feeless.git`, branch `main` (there are no other branches and no tags),
with three commits, all authored "Dragos Catalin" on 2024-04-15:

```
3c2fba5 2024-04-15 15:12:10 +0000  Update tsconfig.json and package.json
5e48854 2024-04-15 15:00:49 +0000  Update devcontainer.json and dependabot.yml
084eadb 2024-04-15 13:25:25 +0000  Initial commit
```

**VERIFIED**: `git fsck --unreachable` printed nothing, `git stash list` printed nothing, and the
reflog contains only the clone and the three commits. There is no hidden history, no dropped
branch and no stashed work to recover.

**VERIFIED**: the tracked files (`git ls-files`) are exactly:

```
.devcontainer/devcontainer.json
.github/dependabot.yml
.gitignore
blockchain/asconfig.json
blockchain/assembly/index.ts
blockchain/assembly/tsconfig.json
blockchain/build/.gitignore
blockchain/index.html
blockchain/package-lock.json
blockchain/package.json
blockchain/tests/index.js
```

**VERIFIED**: this is the unmodified **AssemblyScript getting-started template**. Every meaningful
file is the scaffold's default:

- `blockchain/assembly/index.ts` (VERIFIED, 112 bytes) is the template's sample export:
  `export function add(a: i32, b: i32): i32 { return a + b + 1; }`.
- `blockchain/index.html` (VERIFIED) is the template page that imports `add` from
  `./build/release.js` and prints `add(1, 5)` into the body.
- `blockchain/tests/index.js` (VERIFIED) is the template test:
  `assert.strictEqual(add(1, 2), 3); console.log("ok");`.
- `blockchain/asconfig.json` (VERIFIED) is the default AssemblyScript compiler config
  (`asc assembly/index.ts --target debug|release`, outputs `build/debug.wasm` / `build/release.wasm`).
- `blockchain/package.json` (VERIFIED) declares only `assemblyscript ^0.27.27` and `nodemon`, and
  scripts named `asbuild`, `asbuild:debug`, `asbuild:release`, `test`, `start` -- the template's own
  scripts.
- The only bespoke signal is the devcontainer `name`: `"FeeLess"` (VERIFIED, in
  `.devcontainer/devcontainer.json`). That is the whole of the project's stated intent.

**VERIFIED**: `blockchain/build/` contains the compiled artifacts (`debug.wasm`, `release.wasm`,
their `.wat` text and `.wasm.map` source maps). The `build/debug.wat` disassembly exports a single
function `add(i32,i32)->i32` that does `i32.add` **without** the `+1`; the `.ts` source has `+ 1`.
So the committed wasm was built from an earlier revision than the committed source. This is a stale
template artifact, not a design.

**VERIFIED**: the "blockchain" name is aspirational only. There is **no ledger, no block type, no
transaction, no signature, no networking, no consensus, no state machine and no specification
document** anywhere in the tree. The recursive `*.md`/`*.txt`/`*.adoc`/`*.rst` search returned
**zero** files: there is no README and no design note.

## 1.3 `H:\OldGitHub\feeless_old` -- what it is

**VERIFIED** (`Test-Path (Join-Path $p '.git')` returned `False`): this is **not** a git
repository. It is a single folder, `feeless_old\feeless-blockchain\`, containing the same
AssemblyScript template:

```
[D] feeless-blockchain\
[D] feeless-blockchain\assembly\
[D] feeless-blockchain\build\
[D] feeless-blockchain\tests\
[F] feeless-blockchain\asconfig.json
[F] feeless-blockchain\index.html
[F] feeless-blockchain\package.json
[F] feeless-blockchain\assembly\index.ts
[F] feeless-blockchain\assembly\tsconfig.json
[F] feeless-blockchain\tests\index.js
[F] feeless-blockchain\build\debug.wasm / debug.wat / debug.wasm.map / release... / release.d.ts
```

**VERIFIED** (`Compare-Object`): `feeless_old/feeless-blockchain/assembly/index.ts` is **byte-identical**
to `feeless/blockchain/assembly/index.ts` (the `add(a,b)=>a+b+1` sample). `asconfig.json` is
byte-identical too.

**VERIFIED**: the differences are only in packaging and in two local-machine details:

- `feeless_old` pins `"assemblyscript": "^0.27.24"` (VERIFIED) versus `^0.27.27` in `feeless`.
- `feeless_old/assembly/tsconfig.json` hard-codes an absolute path to a machine-local npm install:
  `"extends": "C:/Users/vladu/AppData/Roaming/npm/node_modules/assemblyscript/std/assembly.json"`
  (VERIFIED). The newer `feeless` replaced this with the portable `"../node_modules/..."`.
- `feeless_old` has no `.devcontainer`, no `.github`, no `.gitignore`, and its `package.json` omits
  the `nodemon` "dev" script.

**VERIFIED** (timestamps): inside `feeless_old` the newest content files carry LastWriteTime
2026-10-19 08:30:28; inside `feeless` the same set carries 2026-10-19 08:30:27, i.e. both trees were
**written out together, seconds apart**, by a copy/extract operation on 2026-10-19. Neither reflects
actual development activity in 2026.

**NOT-FOUND**: there is no README, no design document, no source beyond the template, and no git
history (the folder is not a repo).

## 1.4 Are the two the same project? Yes.

**VERIFIED**: both are the same assembler project -- the AssemblyScript `feeless`/`feeless-blockchain`
template -- with the same `add` sample, the same `asconfig.json`, and the same build layout. The
only substantive difference is that `feeless` is the later, slightly cleaned-up, git-tracked copy
(portable tsconfig, `.devcontainer`/`.github`, `nodemon` dev script, newer AssemblyScript), while
`feeless_old` is an earlier local copy whose tsconfig points at the author's global npm path.
`feeless_old` is the earlier snapshot of `feeless`.

## 1.5 What is worth reusing / what is a dead end

- **Reusable: nothing in the code.** There is no implementation to lift. The only reusable thing is
  the **intent**: a person named the project "FeeLess" and proposed a "blockchain", then produced
  only the stock template. Treat the archives as a **name and a stated ambition**, not a design.
- **Reusable, marginally: the toolchain choice.** The project chose **Rust-adjacent WebAssembly via
  AssemblyScript** (`asc` compiling `index.ts` to `build/release.wasm`) as the host language of the
  imagined "blockchain" module. UVO already ships a `sdk/wasm` surface and is written in Rust, so
  this is a weak signal at best; it is noted only because it shows the author was thinking "compile
  a verifiable core to wasm". **ASSUMED** that this was the intent -- the files only show the
  template.
- **Dead end: everything else.** The `.devcontainer` enables Java, Node and Python features (a
  generic "polyglot dev box", **VERIFIED** in `devcontainer.json`) and dependabot is configured only
  for the devcontainer. None of this expresses a settlement design.
- **Honest summary:** the owner's memory ("we once thought about feeless") is accurate as a memory
  of an attempt, but the surviving artifacts contain **no idea to reuse**. Nothing about the fee
  model, the consensus, the ledger shape or the privacy posture can be recovered from `H:`, because
  none of it was ever written down there.

## 1.6 What I could not read (stated plainly)

- I did not build, run, or execute anything from either archive (as instructed). I therefore cannot
  report on runtime behaviour, because there is nothing to run beyond `add(1,2)`.
- No file in either archive failed to open. The only "misses" were structural: no README, no design
  doc, no git history in `feeless_old`, and no `.git` directory in `feeless_old` at all.

---

# Half 2 -- fee-less settlement designs in the literature and in practice

The sections below are ordered as the owner asked: what "feeless" can mean, the spam question every
fee-less design must answer, why the fee markets that exist exist, the privacy interaction, and a set
of separable choices for a settlement layer. Each claim carries a source and a tag; numbers that I
did not fetch are marked.

## 2.1 What "feeless" can mean, technically

"Feeless" is not one property. At least six distinct mechanisms are called fee-less, and they pay
for the absence of a fee in different currencies.

### (a) No fee field at all -- a fixed-supply, per-account-chain ledger (Nano)

**Mechanism.** Nano is "a digital payment protocol ... with zero fees on a secure ... network"
(VERIFIED, `https://docs.nano.org/what-is-nano/overview/`, fetched 2026-12-13). There is no fee
field: a transaction is a signed block on the payer's own account-chain (the "block-lattice").
Consensus is **Open Representative Voting (ORV)**: every account delegates its **voting weight**
(equal to its balance) to a Representative, and a block is confirmed (and then "cemented") once a
node sees votes crossing the quorum threshold, **" >67% of online vote weight by default"**
(VERIFIED, `https://docs.nano.org/protocol-design/orv-consensus/`). Block-lattice means each
account has its own chain; "the block-lattice ledger design replaces a run-time agreement with a
design-time agreement", and "only account owners have the ability to sign blocks into their
account-chains" (VERIFIED, same page). Supply is fixed at ~133,248,297 XNO after the faucet closed
(VERIFIED, `https://docs.nano.org/protocol-design/distribution-and-units/`; corroborated by the
Wikipedia infobox, `https://en.wikipedia.org/wiki/Nano_(cryptocurrency)`, "Supply limit
133,248,297").

**Real cost.** Representatives earn **no fees** (VERIFIED: the ORV page lists "Representatives do
not earn transaction fees" as a difference from PoS). The network's cost is therefore borne by
volunteers, and the design pushes all anti-abuse work onto **proof of work per block** plus node-side
prioritisation (see 2.2). A representative with weight can censor by refusing to vote, and the
sybil-resistance of voting rests entirely on how weight was initially distributed.

### (b) Fees paid in work -- Hashcash-style anti-spam

**Mechanism.** Instead of money, a transaction carries a **proof of work**: find a nonce so that a
hash is below a threshold. Nano's own documentation states it "requires a proof-of-work (PoW)
solution to be attached to it -- similar to the original Hashcash proposition", citing A. Back,
"Hashcash - a denial of service counter-measure", 2002 (VERIFIED, `https://docs.nano.org/protocol-
design/spam-work-and-prioritization/`). The work function is `H(nonce || x) >= threshold`, where `x`
is the account public key (first block) or the previous block's hash; the required work "typically
takes a few seconds on a modern desktop CPU" and validation is "negligible" (VERIFIED, same page and
`https://docs.nano.org/what-is-nano/overview/`). The stated properties the algorithm must have are
asymmetry (verify cheaply), a small proof on the wire, **amortization-free** cost (linear in number
of blocks) and **progress-free** attempts (VERIFIED, same page).

**Real cost.** The cost is **energy and time per transaction to the sender**, i.e. it prices a
transaction in CPU-seconds, not in value transferred. It is a quantity (work) rather than a price,
so it does not rise with congestion the way a fee auction does unless the node **raises the
threshold** (Nano's "dynamic PoW" -- see 2.2). It also does not reward anyone, so nothing funds the
system.

### (c) Resource credits / mana -- a non-transferable right to consume a resource

**Mechanism (general).** A user holds a **non-transferable credit** derived from the value they
hold or stake, and each transaction **consumes** some of it; congested periods raise the price in
credits. IOTA's second-generation design used a unit called **mana** for exactly this, and Hedera
markets a resource model in the same family. **ASSUMED** for the specific mechanics of IOTA mana --
in this session `https://wiki.iota.org/.../mana/` **redirected to `https://docs.iota.org/`** and the
mana page could not be read (**NOT-FOUND**); the mechanism above is from prior knowledge and should
be re-checked against the current IOTA docs before a decision depends on it.

**Hedera (VERIFIED, different in an important way).** Hedera "avoids gas-based pricing. Fees are
predictable, set in USD, and converted to HBAR at the time of transaction" (VERIFIED,
`https://hedera.com/fees`, fetched 2026-12-13). That is **not** a fee-less design: it is a
**fixed, USD-denominated price list per operation**, i.e. the opposite of an auction. The pattern
worth naming is "**fixed-price, no-bidding**" (a regulated utility more than a market). **ASSUMED
(not fetched)**: Hedera's consensus is a hashgraph with a governing council; the resource-credit vs
fixed-fee distinction is the part I verified.

### (d) Periodic settlement / netting -- fee only at the seam

**Mechanism.** Transfers between participants are recorded off the settlement layer and only the
**net** position is settled periodically, so the number of on-chain operations -- and thus the fees
-- is amortised across many transfers. This is how RTGS/banking interbank settlement and payment
channels (and, informally, credit ledgers) work. **ASSUMED (reasoned; not fetched this session):**
I could not confirm a project's own documentation of a pure netting layer in this pass, so treat the
cost as structural: netting needs a **clearing authority or a channel counterparty** you trust,
which reintroduces exactly the intermediary a public ledger was meant to remove.

### (e) Subscription / prepaid models

**Mechanism.** The user prepays a balance (or buys a plan) and each transaction **draws down** the
balance instead of paying a per-transaction fee. **ASSUMED (design pattern, not from a fetched
source in this session).** Clarified by the account-abstraction model below: ERC-4337 defines a
**"deposit"** an account or paymaster transfers to the EntryPoint to pay future operations, and the
Smart Contract Account "MAY pay more than this minimum to cover future transactions" (VERIFIED,
`https://eips.ethereum.org/EIPS/eip-4337`). A prepaid balance is one implementation of "no visible
per-transaction fee".

### (f) Fee abstraction -- a third party pays

**Mechanism.** The transaction still costs a fee, but the **sender is not the payer**. ERC-4337
introduces a **Paymaster**, "a helper contract that agrees to pay for the transaction, instead of
the sender itself"; a **Bundler** packages `UserOperation`s and pays the on-chain gas, and the
paymaster may refund or pre-charge (VERIFIED, `https://eips.ethereum.org/EIPS/eip-4337`). Explicit
stated uses include "allow application developers to subsidize fees for their users, allow users to
pay fees with ERC-20 tokens" (VERIFIED, same). From the user's point of view the network is
fee-less; at the base layer **nothing is free** -- a sponsor, a token balance, or a developer
subsidy pays.

**Key point across all six.** "Fee-less" always relocates the cost. It is paid in (a) volunteer
node operation, (b) sender CPU work, (c) a held-value credit, (d) a trusted counterparty, (e) a
prepaid balance, or (f) a sponsor's money. No mechanism removes the cost; each changes **who bears
it and how it scales with load**. That relocation is the decision, not the slogan.

## 2.2 The security question every fee-less design must answer: what stops spam?

A fee is not only a price; it is a **rate limit**. When a transaction costs nothing, the design must
supply some other scarce, un-forgeable and cheap-to-verify quantity. Here is what each precedent
actually does, and what has gone wrong.

### Nano

**VERIFIED mechanism** (`https://docs.nano.org/protocol-design/spam-work-and-prioritization/` and
`.../attack-vectors/`):

- **Per-block proof of work.** "The cost of spamming the network then increases linearly with the
  number of spam transactions, reducing the impact of spam from theoretically infinite to a
  manageable amount." The docs quantify the asymmetry: work is "around 5 seconds to generate and 1
  microsecond to validate" (VERIFIED, attack-vectors page).
- **Round-robin balance buckets + LRU.** As of V27 there are **63 balance tiers**; nodes rotate
  through them round-robin, and within a bucket "the least-recently-used account has the highest
  priority". So spamming one bucket (e.g. a dust balance) does not starve larger-balance accounts:
  "spamming a single bucket has minimal impact on accounts in other buckets". This is a
  **regime-aware fairness queue**, not a fee.
- **A whole lineage of node-side defences.** The docs list, with the version that introduced each:
  `bandwidth_limit` (V19+), balance tiers (V22+), bounded unchecked table (V23.3+), hinted elections
  (V24+), bounded election buckets and fair queueing (V27+), bounded block backlog and traffic
  shaping (V28+), and more. **The sheer number and versioning of these mitigations is itself the
  evidence that un-priced spam is a recurring problem** the project keeps paying down.

**Named attacks the project itself documents** (VERIFIED, attack-vectors page):

- **Transaction flooding** (Risk: Moderate; Impact: High I/O): "sending as many valid transactions
  as possible in order to saturate the network ... to other accounts they control so it can be
  continued indefinitely." Defence: the per-block work plus pruning by non-archive nodes.
- **Penny-spend** (Risk: Moderate; Impact: Ledger bloat): "spends infinitesimal quantities to a
  large number of accounts in order to waste the storage resources of nodes." Defence: work
  rate-limits publishing, and non-archive nodes **prune** accounts "below a statistical metric". The
  docs give the storage arithmetic: ~**128 bytes per account**, so "1GB being able to store 8
  million penny-spend account[s]".
- **>50% attack** (Risk: Low): control of voting weight to oscillate confirmation; the primary
  defence is that weight is tied to forfeitable value.
- **Bootstrap poisoning / block-gap synchronisation**: new-node attacks that abuse the sync path.

**Ledger growth (the real, measurable cost of free transactions).** **VERIFIED**
(`https://docs.nano.org/running-a-node/ledger-management/`): as of September 2020 the ledger held
"over 56 million blocks", requiring "at least 29GB of free space", and a node update can need "up to
3x the current ledger size". Nano mitigates this at the node, not the protocol, by offering
**pruning** (non-archive nodes need not keep history) and by the LMDB/RocksDB backends.

**The specific public spam incidents.** **ASSUMED (secondary; NOT verified from a primary source in
this session).** The widely reported 2021 and 2023 Nano spam episodes, in which an attacker flooded
the network and (in 2021) confirmation times degraded, are consistent with the documented attack
classes above and with the version-by-version mitigation history, but I did not fetch a primary
source for the incidents themselves. Do not quote a date or a figure for them without checking.

### IOTA

**VERIFIED historical model** (Wayback captures of the IOTA wiki, fetched 2026-12-13):

- **"Why is IOTA Feeless?"** (`https://web.archive.org/web/20221220161903/https://wiki.iota.org/
  learn/about-iota/why-is-iota-feeless/`): "IOTA was designed to require no fees to process a
  transaction. In any transaction, the amount deducted from the sender's wallet is exactly the same
  as the amount added to the recipient's wallet." The same page states plainly that no fee-less
  miner incentive had been solved in general, which is why IOTA's answer was structural (see next).
- **The Coordinator** (`https://web.archive.org/web/20221222040848/https://wiki.iota.org/
  learn/about-iota/coordinator/`): a central client that "sends signed messages called milestones
  that nodes trust and use to confirm messages", issuing a milestone "every 10 seconds"; nodes were
  configured with the Coordinator's public key. The docs call it "a temporary solution. IOTA will
  remove the Coordinator in the future IOTA 2.0 update." **This is the honest precedent: IOTA's
  fee-less Tangle was, in practice, secured by a single trusted coordinator** -- fee-less operation
  was bought with centralisation, and the project said so.

**VERIFIED current model** (IOTA docs, fetched 2026-12-13): IOTA has since pivoted away from the
coordinator-era Tangle. `https://docs.iota.org/about-iota/iota-architecture` describes a Move-based
platform with **validators**, "epochs and checkpoints", a **Starfish** consensus (successor of
Mysticeti), and **"low gas fees"** as a marketing line. In other words, the flagship "feeless"
project of 2018-2022 **now ships gas fees** under a validator set. That reversal is the single most
instructive data point in this section: the fee-less pitch did not survive contact with security at
scale, and the replacement is a fee market with a stake-based validator set.

**NOT-FOUND**: the IOTA **mana** page could not be read this session (the wiki redirected to
`docs.iota.org` and no mana page surfaced). Any claim about mana's exact mechanics is **ASSUMED**
and must be re-sourced.

### The general theorem (stated, not proved here)

Every fee-less mechanism above substitutes **one scarce resource** for the fee:

| Substitute for the fee | Who pays | What breaks when it is too cheap |
|---|---|---|
| Proof of work per tx | sender CPU/energy | flooding: cost scales with attacker hardware, not value |
| Held value / mana credit | holders | hoarding, first-mover advantage, credit markets |
| Trusted coordinator / validator | a trusted party | centralisation and censorship (IOTA's own note) |
| Netting / clearing | a trusted counterparty | the intermediary is back |
| Prepaid balance / subscription | the user up front | griefing before depletion; KYC/settlement economics |
| Paymaster / sponsor | a third party | sponsor drains; the sponsor becomes the new censoring chokepoint |

**ASSUMED** (this is my synthesis, not a quotation): a settlement layer without a per-transaction
fee must name, up front, **which of these six rows it is**, because "no fee" alone guarantees a
flooding surface.

## 2.3 Fee markets and their purpose: why Bitcoin and Ethereum charge

### Why Bitcoin charges

**VERIFIED** (from this repository's own evidence base,
`research/2026-12-13-consensus-and-scaling-options.md`, section 1): Bitcoin forms a distributed
timestamp server with proof of work and longest-chain, has **~10-minute target blocks** with a 2016-
block difficulty retarget, and **probabilistic finality** (confidence grows with confirmations; there
is no threshold certificate). Block space is fixed by the block limit; when demand exceeds it, the
fee is a **first-price auction** for inclusion. The economic evolution -- block reward shrinking,
miners migrating to fees -- is documented in the literature the existing evidence base cites
(Easley, O'Hara, Basu, *From mining to markets: The evolution of bitcoin transaction fees*, JFE vol.
134, 2019, listed as a reference on the Nano Wikipedia page, VERIFIED as a citation, content
ASSUMED).

### Why Ethereum charges, and what EIP-1559 changed

**VERIFIED** (`https://ethereum.org/en/developers/docs/gas/` and
`https://eips.ethereum.org/EIPS/eip-1559`):

- **Purpose (Ethereum's own words):** "gas fees help keep the Ethereum network secure. By requiring
  a fee for every computation executed on the network, we prevent bad actors from spamming the
  network." The fee also caps computation: each transaction sets a gas limit, so an infinite loop
  burns the sender's gas rather than the network's time. Note the important detail: **"The fee is
  paid regardless of whether a transaction succeeds or fails."**
- **What an auction buys:** scarce **block space** allocated by willingness to pay, plus **DoS
  resistance** (each unit of computation costs the sender something), plus **validator revenue**.
- **EIP-1559's diagnosis of the simple auction (VERIFIED, the EIP's Motivation):** volatile fees,
  "needless delays for users", "inefficiencies of first price auctions ... well-known in mechanism
  design literature to be highly inefficient", and "instability of blockchains with no block reward".
  Its fix: a protocol-computed **base fee** that rises/falls (max **+/-12.5% per block**) with
  congestion and is **burned**, plus a **priority fee** (tip) the user adds; the sender pays
  `base fee + priority fee`, never more than `max_fee_per_gas` (VERIFIED, same sources). Burning the
  base fee removes the miner's incentive to manipulate it and prevents the token from being paid to
  the validator (VERIFIED, the EIP's Motivation).
- **What is lost without a fee market** (VERIFIED, EIP-1559 Motivation): without a price, block space
  has no allocation rule except arrival order, so **congestion management and DoS pricing disappear**,
  and a chain without issuance "has known issues" funding security from fees alone.

**The synthesis (ASSUMED):** a fee market is three things at once -- (1) a **congestion price**,
(2) a **DoS rate limit**, and (3) a **revenue stream for whoever secures the chain**. A fee-less
design can drop (1) and (3) by choice, but it must replace (2) with one of the substitutes in 2.2, or
it has no rate limit at all.

## 2.4 Privacy interaction: does fee-less help or hurt?

**What fee-less helps.** **ASSUMED (reasoned):** a paid fee is an extra on-chain artifact that can be
a **linkage surface** -- the fee amount, the tip and the coin used to pay can correlate transactions
(it is the basis of "fee fingerprinting" and of EIP-1559 tip fingerprinting on Ethereum). A design
with **no fee field** removes that surface. In Bitcoin-like models, fee must be paid from an input,
which ties the fee-paying coin to the transaction; Nano has no such tie because the "transaction" is
a self-signed balance update with no fee.

**What fee-less does not help, and can hurt.**

- **A public ledger stays public.** Nano's ledger is a **public block-lattice** with a per-account
  chain and public balances (VERIFIED, `https://en.wikipedia.org/wiki/Nano_(cryptocurrency)` and the
  Nano docs); removing the fee does nothing for privacy, because the graph itself is the leak. A
  published analysis exists on exactly this gap: Morais, Crocker, Melo De Sousa, *A Tool for
  Implementing Privacy in Nano*, IEEE DAPPS 2020 (VERIFIED as a citation on the Nano Wikipedia page;
  the paper's content is **ASSUMED** -- I did not read it). The existence of such a tool **is** the
  evidence that Nano's base design is **not** private by default.
- **No cost to flood is a privacy weapon against everyone.** **ASSUMED (reasoned from 2.2):** the
  same "no fee" that hides a link is the "no rate limit" that lets an adversary **flood** the network
  -- which, as IOTA's coordinator era shows, tends to be answered with **centralisation** (a trusted
  coordinator/validator), and a trusted sequencer is itself a **deanonymisation and censorship
  surface**. So fee-less privacy can be self-defeating: the anti-spam fix reintroduces the very
  central point a privacy design wants to avoid.
- **Fee-less does not buy unlinkability anyway.** The strong privacy property in this lineage is not
  fee-less at all -- it is **issuer-unlinkability** from Chaumian blind signatures (see this repo's
  `research/2026-12-13-pre-bitcoin-lineage-and-features-to-subsume.md`, section 1.1, VERIFIED there
  from Chaum's 1985 paper). A cash system that wants "the bank cannot connect the deposit to the
  withdrawal" gets that from blind signatures, not from dropping the fee.
- **The propagation leak is untouched by any fee choice.** A private transaction still leaks its
  origin IP unless the network layer hides it (Dandelion++ / Tor / PIR); see this repo's
  `research/2026-12-13-consensus-and-scaling-options.md`, section 6 (VERIFIED there). Nothing about
  the fee changes that.

**Bottom line for the owner (ASSUMED):** fee-less is **not** a privacy feature. It removes one
linkage surface, but it removes the network's only natural rate limit, and the anti-abuse answer to
that (centralisation) usually costs more privacy than the fee did. The privacy engine to look at is
the **credential layer** (blind signatures / a private proof), not the fee field.

## 2.5 Separable design choices for the owner's settlement layer

The point of this section is that these are **independent axes**. Choosing one does not force the
others. Each row states the property it protects and the cost; the "precedent" column names the
system that shows the choice in the wild. **No row recommends an option.**

| # | Axis (the separable choice) | Options | Property it protects | What it costs | Precedent |
|---|---|---|---|---|---|
| 1 | **Who orders transactions** | a leader/validator proposes; OR a Nakamoto-style race; OR per-account chains that need no global order | a leader gives low latency and clean finality; a race is censorship-resistant; per-account chains need no run-time ordering at all | a leader is a censorship/front-running point and a deanonymisation target; a race is slow; per-account chains need conflict resolution for double-spends | Nano ORV = no single leader, per-account chains (VERIFIED); IOTA now = validator set + Starfish (VERIFIED); Bitcoin = PoW race (VERIFIED in repo evidence base) |
| 2 | **How spam is priced or limited** | a fee auction; a fixed price list; per-tx proof of work; a held-value credit (mana); a trusted rate-limiter | the selection picks the scarcity it trusts: pay-to-play, CPU-seconds, stake, or a gatekeeper | an auction is volatile and can price out small tx; PoW wastes energy and scales with the attacker's hardware; mana favours incumbents; a gatekeeper centralises | Ethereum fee market (VERIFIED); Hedera fixed USD fees (VERIFIED); Nano per-block PoW + LRU buckets (VERIFIED); IOTA coordinator (VERIFIED) |
| 3 | **Is there a chain at all** | one global chain; a DAG/block-lattice; no chain -- a set of signed state transitions with periodic checkpoints | a global chain gives one canonical history; a DAG/lattice gives concurrency and cheap per-account updates; "no chain" minimises data and maximises privacy surface | a global chain is a bottleneck; a DAG needs a fork/conflict rule and grows in size (Nano pruning, VERIFIED); no chain needs an out-of-band ordering or an accumulator | Bitcoin (chain); Nano (block-lattice); UVO's own model is signed transitions with a commitment (see `docs/limitations.md`) |
| 4 | **Who validates** | everyone (full nodes); a stake-weighted set; a permissioned set; a single operator | full validation is trustless; a stake set is fast; a single operator is cheap and auditable | full nodes cost bandwidth/storage; a stake set adds weak-subjectivity and slashing complexity; a permissioned/single set trusts an operator | Bitcoin full/SPV (VERIFIED in repo evidence base); Ethereum PoS (VERIFIED); IOTA validators (VERIFIED); Chaumian ecash = the bank (VERIFIED in repo evidence base) |
| 5 | **Finality mechanism** | probabilistic (confirmations); BFT threshold certificate; local "cementing" once quorum votes seen | a certificate gives irreversible settlement; probabilistic finality is simple and fork-tolerant; cementing is instant | probabilistic finality is not a guarantee; BFT needs a quorum and can stall under one-third faults; cementing relies on an honest-majority-of-weight assumption | Bitcoin = probabilistic (VERIFIED); IOTA Starfish/Mysticeti = BFT-ish (VERIFIED); Nano = vote-weight cementing (VERIFIED) |
| 6 | **Is the fee visible at all** | visible/payable per tx; hidden behind a paymaster; absent entirely | hiding the fee removes a linkage surface and eases onboarding; a visible fee makes congestion priceable | a paymaster is a sponsor and a censoring chokepoint; an absent fee removes the natural rate limit and needs a substitute | ERC-4337 paymaster (VERIFIED); Nano = no fee field (VERIFIED); IOTA = once absent, now gas fees (VERIFIED) |
| 7 | **Supply and issuance** | fixed supply; tail emission / inflating; fee-burn deflation | fixed supply avoids a miner-policy lever; tail emission funds security forever; burning can offset emission | fixed supply must fund security some other way; emission is a policy decision and a governance surface; burn makes supply unpredictable | Nano fixed 133,248,297 (VERIFIED); EIP-1559 burn "precludes fixed supply" (VERIFIED, the EIP's own Security Considerations) |

Two honest observations about the table (**ASSUMED**):

- **Axis 2 is the load-bearing one.** Every "feeless" proposal is really a choice on axis 2, and
  axes 1, 3 and 4 are usually chosen to *make axis 2 work*. The owner's question ("feeless?") is a
  question about axis 2 only.
- **Axes 2 and 4 are coupled in practice.** The two flagship fee-less projects both ended by
  coupling an un-priced (or fixed-priced) transaction to a **trusted/valued validator set** (IOTA's
  coordinator, then validators; Nano's weight-based representatives). That is the pattern the owner
  should design against explicitly: state whether the settlement layer is willing to trust a set, and
  if so, what makes that set honest without fees to pay it.

---

## Sources fetched or read in this session (2026-12-13)

Local (read-only):

- `H:\OldGitHub\feeless` -- full tree, all text sources, git log/branches/remotes/stash/reflog/tags/fsck.
- `H:\OldGitHub\feeless_old` -- full tree, all text sources (no `.git`).

Web (primary, fetched now):

- Nano: `https://docs.nano.org/what-is-nano/overview/`,
  `https://docs.nano.org/protocol-design/orv-consensus/`,
  `https://docs.nano.org/protocol-design/spam-work-and-prioritization/`,
  `https://docs.nano.org/protocol-design/attack-vectors/`,
  `https://docs.nano.org/protocol-design/distribution-and-units/`,
  `https://docs.nano.org/running-a-node/ledger-management/`.
- Nano (secondary, for cross-checks): `https://en.wikipedia.org/wiki/Nano_(cryptocurrency)`
  (supply, launch, design; cites Morais et al. 2020 and Easley et al. 2019).
- IOTA: `https://docs.iota.org/about-iota/iota-architecture`;
  `https://web.archive.org/web/20221220161903/https://wiki.iota.org/learn/about-iota/why-is-iota-feeless/`;
  `https://web.archive.org/web/20221222040848/https://wiki.iota.org/learn/about-iota/coordinator/`.
- Hedera: `https://hedera.com/fees`.
- Ethereum: `https://eips.ethereum.org/EIPS/eip-1559`, `https://ethereum.org/en/developers/docs/gas/`,
  `https://eips.ethereum.org/EIPS/eip-4337`.

Referenced from this repository (already verified there):

- `research/2026-12-13-consensus-and-scaling-options.md` (Bitcoin structure, PoS/BFT, Monero/Zcash,
  light clients and propagation privacy).
- `research/2026-12-13-pre-bitcoin-lineage-and-features-to-subsume.md` (Chaumian blind signatures,
  Hashcash, b-money, bit gold, RPOW).

## Fix plan / next step

This is a research artifact, not a build. If the owner wants to act on it:

1. Decide **axis 2** first (how the settlement layer limits spam): auction, fixed price, per-tx work,
   credit, or a gatekeeper. Everything else follows.
2. If "feeless" is chosen, write down **which substitute scarcity it uses** and who bears the cost,
   using the 2.2 table, before any code.
3. Re-source the two items marked ASSUMED that a decision could turn on: the current IOTA **mana**
   mechanics (`docs.iota.org`, page not found this session) and any Nano **spam-incident** date/figure
   (secondary only here).
