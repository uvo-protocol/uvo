# uvo-hotstuff - HotStuff's 3-chain commit rule, modelled

A **deterministic, in-process model of HotStuff's commit rule** over a fixed
validator set of `n = 3f + 1` (fault threshold `f = floor((n - 1) / 3)`). It is
**not a network**, **not deployed**, and **not the paper's full protocol** - read
the two lists below before citing it.

`spec/consensus/finality.md` (sections 3-5) and `governance/DECISIONS.md` GD-0012 place
the loopback prototype `crates/uvo-net` at a **single** quorum of `2f + 1` of
`3f + 1` and record that the standard commits to **no** protocol. The owner has
now **named HotStuff** for WP-7, so this crate models its commit rule exactly.

## What it models

* **Quorum certificates.** A `QuorumCertificate` is the set of voters that signed
  **one** block digest - `2f + 1` distinct voters. A certificate is produced only
  from recorded votes (`ChainStore::certify`), so a caller cannot fabricate one.
* **The direct 3-chain commit rule.** A block `B` is **committed** when `B`, its
  direct child `B'` and its direct grandchild `B''` each carry a quorum
  certificate - a **3-chain** `B <- B' <- B''`. `ChainStore::commit_rule` returns
  that block and its witnessing chain; `ChainStore::is_committed` tests one block.
* **The safety it implies.** Two `2f + 1` quorums of `3f + 1` validators must
  intersect (`2(2f + 1) = 4f + 2 > 3f + 1 = n`; the overlap is at least `f + 1`,
  `guaranteed_quorum_overlap`). Because an honest validator votes **at most once
  per height** (`ChainStore::record_vote`), two conflicting blocks at one height
  cannot both root a 3-chain.

Every quantity is an integer; there is no floating point, no clock, no I/O and no
randomness anywhere in the crate.

## What it does **not** do

* **Not a network.** No transport, no socket, no discovery, no message. Everything
  is in-process and single-threaded.
* **Not the paper's full protocol.** The 2019 HotStuff paper has a leader driving
  views, **pipelined** phases, **pacing**, and a **view-change** with a linear
  `new-view`/`nudge` hand-off. This crate models **only the commit predicate
  those phases feed**: a 3-chain of quorum certificates over a block tree. It does
  **not** model pacing, the phase certificates' full chained-BFT machinery,
  pipelining, leader election, timeouts, view change or liveness.
* **No adversary, no asynchrony.** Message loss, re-ordering, delay, partition and
  a crashing or Byzantine *vote* are **not** modelled; the vote book records the
  votes it is told. There is **no liveness guarantee** at all.
* **Votes are opaque digests, not signatures.** A vote is a `Hash32` naming its
  voter, derived from the validator index. **No HIDE signature is made or
  verified**, and this crate does not depend on `uvo-hide`.
* **Issues nothing, deployed nowhere.** It holds no value and runs no validator
  set (`governance/DECISIONS.md` GD-0002).

## API at a glance

| Item | Purpose |
|---|---|
| `ValidatorSet::new(n)` | the fixed set: `n = 3f + 1`, quorum `2f + 1` |
| `Block::new(parent, payload, height)` | a block; `digest()` is a pure hash of its fields |
| `ChainStore::record_vote(voter, block)` | record a vote; refuses an honest double vote at one height |
| `ChainStore::certify(block)` | form the quorum certificate from recorded votes |
| `ChainStore::commit_rule()` | the 3-chain rule: the committed block, or `None` |
| `ChainStore::committable_at_two_blocks()` | the helper showing a 2-chain does **not** commit |

## Tests

`cargo test -p uvo-hotstuff` runs four tests, each named for the property it pins:

* `a_three_chain_commits_the_root_of_the_chain`
* `a_two_chain_does_not_commit`
* `two_conflicting_committed_chains_are_impossible`
* `the_commit_rule_is_deterministic`
