//! WP-7 - a **deterministic, in-process model of HotStuff's commit rule**.
//!
//! This crate is a small, testable model of the **direct 3-chain commit rule**
//! of *HotStuff: BFT Consensus in the Lens of Blockchain* (Yin, Malkhi, Reiter,
//! Gueta, Abraham, 2019) over a **fixed validator set of `n = 3f + 1`** whose
//! fault threshold is `f = floor((n - 1) / 3)`.
//!
//! It exists because `spec/consensus/finality.md` (sections 3-5) and
//! `governance/DECISIONS.md` GD-0012 place the loopback prototype
//! `crates/uvo-net` at a **single** quorum of `2f + 1` of `3f + 1` and record
//! that **no consensus protocol is committed to**; the owner has now **named**
//! HotStuff for WP-7, so this crate models its commit rule exactly.
//!
//! ## What it models
//!
//! * **Quorum certificates.** A [`QuorumCertificate`] is the set of votes a
//!   block received - `2f + 1` distinct voters for **one** block digest. A
//!   certificate is only formed when the vote book records at least
//!   [`ValidatorSet::quorum`] (`2f + 1`) distinct voters for that block, so a
//!   caller cannot fabricate one ([`ChainStore::certify`]).
//! * **The direct 3-chain commit rule.** A block `B` is **committed** when `B`,
//!   its direct child `B'` and its direct grandchild `B''` each carry a quorum
//!   certificate - a **3-chain** `B <- B' <- B''`.
//!   [`ChainStore::commit_rule`] returns that committed block ([`Committed`])
//!   together with its witnessing chain; [`ChainStore::is_committed`] tests one
//!   block.
//! * **The safety it implies.** Two quorums of `2f + 1` drawn from `3f + 1`
//!   validators must intersect (`2(2f + 1) = 4f + 2 > 3f + 1 = n`); the overlap
//!   is at least `f + 1` ([`guaranteed_quorum_overlap`]). Because an honest
//!   validator votes **at most once per height** (enforced by
//!   [`ChainStore::record_vote`]), two conflicting blocks at the same height
//!   cannot both be the root of a 3-chain. The
//!   `two_conflicting_committed_chains_are_impossible` test drives exactly that
//!   scenario against the model.
//!
//! ## What it does NOT model - read this before citing the crate
//!
//! * **It is not a network.** There is no transport, no socket, no discovery and
//!   no message. Everything is in-process and single-threaded; the crate reads
//!   **no clock**, performs **no I/O**, spawns no thread and uses **no floating
//!   point**.
//! * **It is not the paper's full protocol.** The 2019 HotStuff paper is a
//!   complete chained-BFT protocol: a **leader** drives views, the phases
//!   **pipeline** (a `prepare` certificate becomes the next `pre-commit`, and so
//!   on), **pacing** moves the protocol forward, and a **view-change** with a
//!   linear `new-view`/`nudge` hand-off replaces a failing leader. This crate
//!   models **only the commit predicate those phases are built to feed**: a
//!   3-chain of quorum certificates over a block tree. It does **not** model
//!   pacing, the phase certificates' full chained-BFT machinery, pipelining,
//!   leader election, timeouts, view change or liveness.
//! * **It models no adversary and no asynchrony.** Message loss, re-ordering,
//!   delay, partition, and a crashing or Byzantine *vote* are **not** modelled:
//!   the vote book records the votes it is told, and the only fault the safety
//!   argument assumes is the honest one - a validator votes at most once per
//!   height (a Byzantine validator may be marked so, which is what lets the
//!   conflict test show the intersection still bites). There is **no liveness
//!   guarantee** at all.
//! * **The votes are opaque digests, not signatures.** A vote is a [`Hash32`]
//!   naming its voter, derived deterministically from the validator index
//!   ([`ValidatorSet::voter`]); a certificate is a set of those digests. **No
//!   HIDE signature is made or verified here**, and this crate does **not**
//!   depend on `uvo-hide` - the cryptographic binding of a vote to a key is the
//!   network's job, not this model's.
//! * **It issues nothing and is deployed nowhere.** It holds no value, runs no
//!   validator set and is not a mainnet (`governance/DECISIONS.md` GD-0002; the
//!   reference implementation issues nothing).
//!
//! The honest build state of the specification is recorded in
//! `spec/consensus/finality.md`; this crate does not make it conformant, and it
//! commits UVO to no protocol - it models the one the owner named.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use uvo_crypto::tagged_hash;
use uvo_types::Hash32;

/// The chain length HotStuff's commit rule requires: a **3-chain**. A block is
/// committed when it, its direct child and its direct grandchild each carry a
/// quorum certificate.
pub const COMMIT_CHAIN_LEN: usize = 3;

/// The fault threshold `f = floor((n - 1) / 3)` for a validator set of `n`
/// members.
///
/// This is the standard BFT bound: a set of `n = 3f + 1` validators tolerates
/// `f` Byzantine faults, and the quorum a certificate must gather is `2f + 1`.
pub fn fault_threshold(n: usize) -> usize {
    n.saturating_sub(1) / 3
}

/// The number of voters two quorums of `set` are **guaranteed** to share, by the
/// pigeonhole principle: `2 * quorum - n`.
///
/// For `n = 3f + 1` this is exactly `f + 1` (`>= 1`). Since at most `f`
/// validators are faulty, the guaranteed overlap of two same-height quorums
/// always contains at least one honest validator, which is why two conflicting
/// quorums cannot both exist (see the `two_conflicting_committed_chains_are_impossible`
/// test).
pub fn guaranteed_quorum_overlap(set: &ValidatorSet) -> usize {
    (2 * set.quorum()).saturating_sub(set.n())
}

/// The opaque voter digest for validator `index`: a domain-separated hash of the
/// index, so a voter identity is a pure function of the index alone.
fn voter_id(index: usize) -> Hash32 {
    tagged_hash(b"UVO/1.0 hotstuff voter", &[&(index as u64).to_be_bytes()])
}

/// A fixed validator set of `n = 3f + 1` validators.
///
/// The set is arithmetic only: a member count, the derived fault threshold and
/// the derived quorum size. Membership is by index `0..n`; a validator's
/// identity is the opaque digest [`ValidatorSet::voter`] returns.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ValidatorSet {
    n: usize,
    f: usize,
}

impl ValidatorSet {
    /// Build the set for `n` validators, where `n` must be `3f + 1` for a
    /// non-negative `f` (so `n` is one of `4, 7, 10, 13, ...`).
    ///
    /// Returns [`HotStuffError::TooFewValidators`] when `n < 4`, and
    /// [`HotStuffError::NotThreeFPlusOne`] when `n` is not `1 mod 3`.
    pub fn new(n: usize) -> Result<ValidatorSet, HotStuffError> {
        if n < 4 {
            return Err(HotStuffError::TooFewValidators { n });
        }
        if n % 3 != 1 {
            return Err(HotStuffError::NotThreeFPlusOne { n });
        }
        Ok(ValidatorSet {
            n,
            f: fault_threshold(n),
        })
    }

    /// The validator count `n`.
    pub fn n(&self) -> usize {
        self.n
    }

    /// The fault threshold `f = floor((n - 1) / 3)`.
    pub fn f(&self) -> usize {
        self.f
    }

    /// The quorum size `2f + 1`: the number of distinct voters a certificate for
    /// one block must gather.
    pub fn quorum(&self) -> usize {
        2 * self.f + 1
    }

    /// The opaque voter digest for validator `index` (`0..n`), derived
    /// deterministically so the whole set is a function of `n` alone.
    ///
    /// Returns `None` when `index` is outside `0..n`.
    pub fn voter(&self, index: usize) -> Option<Hash32> {
        if index >= self.n {
            return None;
        }
        Some(voter_id(index))
    }
}

/// Everything a `uvo-hotstuff` operation can refuse with. Every variant has a
/// stable name; the crate refuses rather than panics.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HotStuffError {
    /// The validator set is too small for a BFT quorum.
    #[error("too few validators: {n}; a 3f+1 quorum needs at least 4")]
    TooFewValidators {
        /// The validator count that was requested.
        n: usize,
    },
    /// The validator count is not of the form `3f + 1`.
    #[error("validator set size {n} is not 3f+1")]
    NotThreeFPlusOne {
        /// The validator count that was requested.
        n: usize,
    },
    /// A vote or a fault marking named a validator index outside `0..n`.
    #[error("unknown validator index {index}")]
    UnknownValidator {
        /// The index that was requested.
        index: usize,
    },
    /// A vote named a block this store does not hold.
    #[error("unknown block {block}")]
    UnknownBlock {
        /// The digest that was requested.
        block: Hash32,
    },
    /// An honest validator voted for two different blocks at the same height.
    #[error("validator {voter} equivoated at height {height}")]
    Equivocation {
        /// The voter digest that voted twice.
        voter: Hash32,
        /// The height at which the double vote happened.
        height: u64,
    },
}

/// A block: a link to its parent plus a payload digest.
///
/// The root block of a tree has [`Hash32::ZERO`] as its parent. In UVO terms the
/// payload is the ordered value a block commits to - the natural candidate is a
/// [`uvo_state::State`] commitment (`State::commitment`), but this crate treats
/// it as an opaque digest.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Block {
    /// The digest of the parent block, or [`Hash32::ZERO`] for the root.
    pub parent: Hash32,
    /// The payload this block orders (an opaque digest).
    pub payload: Hash32,
    /// The block's height: the root is `0` and every child is one greater.
    pub height: u64,
}

impl Block {
    /// Build a block with the given parent, payload and height.
    pub fn new(parent: Hash32, payload: Hash32, height: u64) -> Block {
        Block {
            parent,
            payload,
            height,
        }
    }

    /// The block's digest: a domain-separated hash of `(parent, payload, height)`.
    ///
    /// Two distinct blocks have distinct digests by collision resistance of the
    /// tagged hash. The model reads no clock and no randomness, so a block's
    /// digest is a pure function of its fields.
    pub fn digest(&self) -> Hash32 {
        tagged_hash(
            b"UVO/1.0 hotstuff block",
            &[
                self.parent.as_bytes(),
                self.payload.as_bytes(),
                &self.height.to_be_bytes(),
            ],
        )
    }
}

/// A quorum certificate: the set of voters that signed **one** block digest.
///
/// A certificate is produced only by [`ChainStore::certify`], which reads the
/// vote book, so its `signers` are always at least [`ValidatorSet::quorum`]
/// distinct voter digests for `block`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuorumCertificate {
    /// The digest of the block this certificate is for.
    pub block: Hash32,
    /// The block's height.
    pub height: u64,
    /// The distinct voter digests that formed the certificate, ascending.
    pub signers: Vec<Hash32>,
}

impl QuorumCertificate {
    /// The number of distinct voters on the certificate.
    pub fn signers_count(&self) -> usize {
        self.signers.len()
    }

    /// True when this certificate reaches the quorum size `2f + 1` for `set`.
    pub fn reaches_quorum(&self, set: &ValidatorSet) -> bool {
        self.signers_count() >= set.quorum()
    }
}

/// The result of the commit rule: the block committed, and the certificate chain
/// that witnesses it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Committed {
    /// The committed block's digest (the root of the witnessing chain).
    pub block: Hash32,
    /// The committed block's height.
    pub height: u64,
    /// The committed block's payload digest.
    pub payload: Hash32,
    /// The witnessing chain, oldest first: `chain[0]` is the committed block and
    /// each following entry is its direct child. Its length is the chain length
    /// the rule required - [`COMMIT_CHAIN_LEN`] for [`ChainStore::commit_rule`],
    /// `2` for [`ChainStore::committable_at_two_blocks`].
    pub chain: Vec<Hash32>,
}

/// The block tree, the votes recorded against it, and the commit predicate.
///
/// A store is built in three steps: insert blocks ([`ChainStore::insert_block`]),
/// record votes ([`ChainStore::record_vote`], which refuses an honest double vote
/// at one height), and certify a block when it has a quorum
/// ([`ChainStore::certify`]). [`ChainStore::commit_rule`] then applies HotStuff's
/// 3-chain rule to the certified blocks.
#[derive(Clone, Debug)]
pub struct ChainStore {
    set: ValidatorSet,
    blocks: BTreeMap<Hash32, Block>,
    children: BTreeMap<Hash32, BTreeSet<Hash32>>,
    qcs: BTreeMap<Hash32, QuorumCertificate>,
    /// For each `(height, voter index)`, the set of block digests that voter
    /// signed at that height. An honest voter's set never grows past one; a
    /// Byzantine voter's may hold several (they may equivocate).
    votes: BTreeMap<(u64, usize), BTreeSet<Hash32>>,
    byzantine: BTreeSet<usize>,
}

impl ChainStore {
    /// An empty store over the given validator set.
    pub fn new(set: ValidatorSet) -> ChainStore {
        ChainStore {
            set,
            blocks: BTreeMap::new(),
            children: BTreeMap::new(),
            qcs: BTreeMap::new(),
            votes: BTreeMap::new(),
            byzantine: BTreeSet::new(),
        }
    }

    /// The validator set this store was built over.
    pub fn set(&self) -> ValidatorSet {
        self.set
    }

    /// Insert a block, indexing it under its parent. Returns its digest.
    ///
    /// Inserting a block whose digest is already present replaces it (identical
    /// fields produce identical digests, so this is idempotent).
    pub fn insert_block(&mut self, block: Block) -> Hash32 {
        let digest = block.digest();
        self.children
            .entry(block.parent)
            .or_default()
            .insert(digest);
        self.blocks.insert(digest, block);
        digest
    }

    /// The block with the given digest, if present.
    pub fn block(&self, digest: Hash32) -> Option<&Block> {
        self.blocks.get(&digest)
    }

    /// The direct children of the block with the given digest, ascending.
    pub fn children(&self, digest: Hash32) -> Vec<Hash32> {
        self.children
            .get(&digest)
            .map(|kids| kids.iter().copied().collect())
            .unwrap_or_default()
    }

    /// The certificate for the given block, if one has been formed.
    pub fn qc(&self, digest: Hash32) -> Option<&QuorumCertificate> {
        self.qcs.get(&digest)
    }

    /// Mark a validator as Byzantine, so it may sign two conflicting blocks at
    /// one height without the vote book refusing it.
    ///
    /// Only the first `f` such marks are consistent with the fault threshold; the
    /// model does not enforce that bound (the safety argument needs `faults <= f`
    /// to hold, which is the caller's premise, not a mechanically checked fact).
    pub fn mark_byzantine(&mut self, validator: usize) -> Result<(), HotStuffError> {
        if validator >= self.set.n() {
            return Err(HotStuffError::UnknownValidator { index: validator });
        }
        self.byzantine.insert(validator);
        Ok(())
    }

    /// Record that `validator` voted for `block`.
    ///
    /// Refuses ([`HotStuffError::Equivocation`]) when an **honest** validator
    /// (one not marked by [`ChainStore::mark_byzantine`]) votes for two different
    /// blocks at one height; re-recording the same vote is idempotent. A
    /// Byzantine validator may record several votes at the same height.
    pub fn record_vote(&mut self, validator: usize, block: Hash32) -> Result<(), HotStuffError> {
        if validator >= self.set.n() {
            return Err(HotStuffError::UnknownValidator { index: validator });
        }
        let height = self
            .blocks
            .get(&block)
            .map(|held| held.height)
            .ok_or(HotStuffError::UnknownBlock { block })?;
        let entry = self.votes.entry((height, validator)).or_default();
        if !self.byzantine.contains(&validator) && !entry.is_empty() && !entry.contains(&block) {
            return Err(HotStuffError::Equivocation {
                voter: voter_id(validator),
                height,
            });
        }
        entry.insert(block);
        Ok(())
    }

    /// Form the [`QuorumCertificate`] for `block` from the recorded votes, and
    /// store it.
    ///
    /// Returns `None` when the block is unknown or fewer than
    /// [`ValidatorSet::quorum`] distinct voters have signed it - so a certificate
    /// cannot be produced without a real quorum of recorded votes.
    pub fn certify(&mut self, block: Hash32) -> Option<QuorumCertificate> {
        let height = self.blocks.get(&block)?.height;
        let mut signers: Vec<Hash32> = self
            .votes
            .iter()
            .filter(|((vote_height, _), blocks)| *vote_height == height && blocks.contains(&block))
            .map(|((_, voter), _)| voter_id(*voter))
            .collect();
        signers.sort_unstable();
        if signers.len() < self.set.quorum() {
            return None;
        }
        let qc = QuorumCertificate {
            block,
            height,
            signers,
        };
        self.qcs.insert(block, qc.clone());
        Some(qc)
    }

    /// True when `block` is the root of a 3-chain - i.e. it is committed.
    pub fn is_committed(&self, block: Hash32) -> bool {
        self.chain_from(block, COMMIT_CHAIN_LEN).is_some()
    }

    /// The commit rule: return the block committed by HotStuff's **3-chain**
    /// rule, or `None` when no 3-chain exists.
    ///
    /// A block `B` is committed when a **3-chain** `B <- B' <- B''` exists in
    /// which each of `B`, `B'`, `B''` carries a quorum certificate. When several
    /// 3-chains qualify (a longer certified chain), the block returned is the
    /// one with the **greatest height** - the most recently committed root, which
    /// is the progressive commit the paper's rule produces - with ties broken by
    /// digest so the result is deterministic.
    pub fn commit_rule(&self) -> Option<Committed> {
        self.deepest_chain_root(COMMIT_CHAIN_LEN)
    }

    /// The helper that shows a **2-chain does NOT commit**: the block a wrong
    /// rule would return if it required only a 2-chain `B <- B'` (both blocks
    /// certified). It returns `None` when no 2-chain exists.
    ///
    /// `a_two_chain_does_not_commit` pairs this with [`ChainStore::commit_rule`]:
    /// on a 2-chain this returns `Some(_)` while `commit_rule` returns `None`.
    pub fn committable_at_two_blocks(&self) -> Option<Committed> {
        self.deepest_chain_root(2)
    }

    /// The deepest block that roots a certified chain of `len` blocks, or `None`.
    fn deepest_chain_root(&self, len: usize) -> Option<Committed> {
        let mut best: Option<Committed> = None;
        for (&digest, block) in &self.blocks {
            if let Some(chain) = self.chain_from(digest, len) {
                let better = match &best {
                    None => true,
                    Some(current) => {
                        block.height > current.height
                            || (block.height == current.height && digest > current.block)
                    }
                };
                if better {
                    best = Some(Committed {
                        block: digest,
                        height: block.height,
                        payload: block.payload,
                        chain,
                    });
                }
            }
        }
        best
    }

    /// Walk down from `root` for `len` blocks total, taking at each step the
    /// smallest-digest child that carries a certificate. `None` if the walk runs
    /// out of certified children (or the root itself is uncertified).
    fn chain_from(&self, root: Hash32, len: usize) -> Option<Vec<Hash32>> {
        if len == 0 || !self.qcs.contains_key(&root) {
            return None;
        }
        let mut chain = Vec::with_capacity(len);
        let mut current = root;
        chain.push(current);
        for _ in 1..len {
            let next = self
                .children
                .get(&current)
                .and_then(|kids| kids.iter().copied().find(|kid| self.qcs.contains_key(kid)))?;
            chain.push(next);
            current = next;
        }
        Some(chain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An opaque payload digest whose only meaning is the byte it is filled with.
    fn payload(fill: u8) -> Hash32 {
        Hash32::from_bytes([fill; 32])
    }

    /// Record the votes of a contiguous block of validators for one block.
    fn vote_range(store: &mut ChainStore, from: usize, to: usize, block: Hash32) {
        for voter in from..=to {
            store.record_vote(voter, block).expect("vote recorded");
        }
    }

    /// (a) A 3-chain of quorum certificates commits exactly the root block of
    /// the chain - the oldest of the three - and nothing else.
    #[test]
    fn a_three_chain_commits_the_root_of_the_chain() {
        let set = ValidatorSet::new(4).expect("n = 4 = 3*1+1"); // f = 1, quorum = 3
        let mut store = ChainStore::new(set);

        let root = Block::new(Hash32::ZERO, payload(1), 1);
        let child = Block::new(root.digest(), payload(2), 2);
        let grandchild = Block::new(child.digest(), payload(3), 3);
        store.insert_block(root);
        store.insert_block(child);
        store.insert_block(grandchild);

        // Validators 0,1,2 - a quorum of 3 - sign the whole chain.
        for block in [root, child, grandchild] {
            vote_range(&mut store, 0, 2, block.digest());
        }
        assert!(store.certify(root.digest()).is_some());
        assert!(store.certify(child.digest()).is_some());
        assert!(store.certify(grandchild.digest()).is_some());

        let committed = store.commit_rule().expect("a 3-chain commits");
        assert_eq!(committed.block, root.digest());
        assert_eq!(committed.height, 1);
        assert_eq!(committed.payload, payload(1));
        assert_eq!(
            committed.chain,
            vec![root.digest(), child.digest(), grandchild.digest()]
        );

        // The rest of the chain is NOT committed on its own: the child is not the
        // root of a 3-chain, and the grandchild is not either.
        assert!(store.is_committed(root.digest()));
        assert!(!store.is_committed(child.digest()));
        assert!(!store.is_committed(grandchild.digest()));
    }

    /// (b) A 2-chain of quorum certificates commits nothing under the 3-chain
    /// rule, even though a wrong two-block rule would have committed its root.
    #[test]
    fn a_two_chain_does_not_commit() {
        let set = ValidatorSet::new(4).expect("n = 4"); // f = 1, quorum = 3
        let mut store = ChainStore::new(set);

        let root = Block::new(Hash32::ZERO, payload(1), 1);
        let child = Block::new(root.digest(), payload(2), 2);
        store.insert_block(root);
        store.insert_block(child);

        for block in [root, child] {
            vote_range(&mut store, 0, 2, block.digest());
        }
        assert!(store.certify(root.digest()).is_some());
        assert!(store.certify(child.digest()).is_some());

        assert!(
            store.commit_rule().is_none(),
            "a 2-chain must not commit under the 3-chain rule"
        );
        assert!(
            store.committable_at_two_blocks().is_some(),
            "the 2-chain is exactly what a wrong two-block rule would commit"
        );
    }

    /// (c) With `n = 3f + 1`, two conflicting blocks at the same height cannot
    /// both reach a 3-chain: the quorum intersection (`2(2f+1) > 3f+1`) and the
    /// one-vote-per-height rule make the second certificate unformable.
    #[test]
    fn two_conflicting_committed_chains_are_impossible() {
        let set = ValidatorSet::new(7).expect("n = 7 = 3*2+1"); // f = 2, quorum = 5
        assert_eq!(set.f(), 2);
        assert_eq!(set.quorum(), 5);
        // Two quorums of 5 over 7 validators must share at least f + 1 = 3 voters.
        assert_eq!(guaranteed_quorum_overlap(&set), 3);

        let mut store = ChainStore::new(set);
        // The honest validators 0,1,2 vote the B-chain; honests 3,4 vote the
        // conflicting C-chain; the two Byzantine validators 5,6 vote BOTH (they
        // may equivocate). This is the most generous possible assignment.
        store.mark_byzantine(5).expect("5 is a validator");
        store.mark_byzantine(6).expect("6 is a validator");

        let b_root = Block::new(Hash32::ZERO, payload(1), 1);
        let b_mid = Block::new(b_root.digest(), payload(11), 2);
        let b_tip = Block::new(b_mid.digest(), payload(12), 3);
        let c_root = Block::new(Hash32::ZERO, payload(2), 1); // conflicts with b_root
        let c_mid = Block::new(c_root.digest(), payload(21), 2);
        let c_tip = Block::new(c_mid.digest(), payload(22), 3);
        for block in [b_root, b_mid, b_tip, c_root, c_mid, c_tip] {
            store.insert_block(block);
        }

        for block in [b_root, b_mid, b_tip] {
            vote_range(&mut store, 0, 2, block.digest()); // 0,1,2
        }
        for block in [c_root, c_mid, c_tip] {
            vote_range(&mut store, 3, 4, block.digest()); // 3,4
        }
        for block in [b_root, b_mid, b_tip, c_root, c_mid, c_tip] {
            store.record_vote(5, block.digest()).expect("byzantine 5");
            store.record_vote(6, block.digest()).expect("byzantine 6");
        }

        // The B-chain reaches quorum at every height (0,1,2 plus the two
        // Byzantines = 5); the C-chain reaches only 4 (3,4 plus the two
        // Byzantines), one short of quorum.
        assert!(store.certify(b_root.digest()).is_some());
        assert!(store.certify(b_mid.digest()).is_some());
        assert!(store.certify(b_tip.digest()).is_some());
        assert!(store.certify(c_root.digest()).is_none());
        assert!(store.certify(c_mid.digest()).is_none());
        assert!(store.certify(c_tip.digest()).is_none());

        // So exactly one of the two conflicting roots commits.
        assert!(store.is_committed(b_root.digest()));
        assert!(!store.is_committed(c_root.digest()));

        // And an honest validator cannot be made to double-vote at one height -
        // the mechanism the intersection relies on.
        assert_eq!(
            store.record_vote(0, c_root.digest()),
            Err(HotStuffError::Equivocation {
                voter: voter_id(0),
                height: 1,
            })
        );
    }

    /// (d) The commit rule is deterministic: identical inputs give an identical
    /// committed result, on repeated calls and across independently built stores.
    #[test]
    fn the_commit_rule_is_deterministic() {
        let set = ValidatorSet::new(4).expect("n = 4");

        let build = || {
            let mut store = ChainStore::new(set);
            let root = Block::new(Hash32::ZERO, payload(7), 1);
            let child = Block::new(root.digest(), payload(8), 2);
            let grandchild = Block::new(child.digest(), payload(9), 3);
            for block in [root, child, grandchild] {
                store.insert_block(block);
            }
            for block in [root, child, grandchild] {
                vote_range(&mut store, 0, 2, block.digest());
            }
            store.certify(root.digest());
            store.certify(child.digest());
            store.certify(grandchild.digest());
            store
        };

        let first = build();
        let second = build();

        let a = first.commit_rule().expect("commits");
        let b = second.commit_rule().expect("commits");
        assert_eq!(a, b);

        // Repeated calls on one store agree.
        assert_eq!(first.commit_rule(), Some(a.clone()));

        // The committed digest is a pure function of the block's fields.
        let root = Block::new(Hash32::ZERO, payload(7), 1);
        assert_eq!(a.block, root.digest());
    }

    /// (e) A certificate reports its real size, and the quorum predicate is a
    /// boundary, not an inequality: exactly `2f + 1` reaches the quorum and one
    /// vote fewer does not. Written because a `signers_count` returning a
    /// constant, a `reaches_quorum` returning a constant, or a `>=` weakened to
    /// `>` all left the four rule tests green.
    #[test]
    fn a_certificate_reports_its_size_and_the_quorum_is_a_boundary() {
        let set = ValidatorSet::new(4).expect("n = 4"); // f = 1, quorum = 3
        assert_eq!(set.quorum(), 3);
        let mut store = ChainStore::new(set);

        let block = Block::new(Hash32::ZERO, payload(5), 1);
        let digest = store.insert_block(block);
        vote_range(&mut store, 0, 2, digest);

        let qc = store.certify(digest).expect("three voters are a quorum");
        assert_eq!(
            qc.signers_count(),
            3,
            "a quorum certificate holds every signer"
        );
        assert_eq!(qc.signers, vec![voter_id(0), voter_id(1), voter_id(2)]);
        assert!(
            qc.reaches_quorum(&set),
            "exactly 2f + 1 signers reach the quorum"
        );

        // One vote short of the quorum is not a quorum, and the predicate says so
        // rather than returning a constant.
        let short = QuorumCertificate {
            block: digest,
            height: 1,
            signers: vec![voter_id(0), voter_id(1)],
        };
        assert_eq!(short.signers_count(), 2);
        assert!(!short.reaches_quorum(&set));
    }

    /// (f) The validator set maps `0..n` to a voter digest and nothing past `n`
    /// maps at all. Written because a `voter` returning `None` unconditionally,
    /// or an index bound weakened from `>=` to `<`, was invisible.
    #[test]
    fn the_validator_set_maps_every_index_and_refuses_the_next_one() {
        let set = ValidatorSet::new(4).expect("n = 4");

        assert_eq!(set.voter(0), Some(voter_id(0)));
        assert_eq!(
            set.voter(3),
            Some(voter_id(3)),
            "index n - 1 is a validator"
        );
        assert_eq!(set.voter(4), None, "index n is outside the set");
        assert_eq!(set.voter(usize::MAX), None);

        // The digests are distinct, so the mapping is injective over 0..n.
        let distinct: std::collections::BTreeSet<Hash32> =
            (0..set.n()).filter_map(|index| set.voter(index)).collect();
        assert_eq!(distinct.len(), set.n());
    }

    /// (g) The store indexes a block under its parent and keeps its certificate:
    /// the three accessors answer with what was inserted, not with a constant.
    #[test]
    fn the_store_answers_with_what_was_inserted() {
        let set = ValidatorSet::new(4).expect("n = 4");
        let mut store = ChainStore::new(set);

        let root = Block::new(Hash32::ZERO, payload(1), 1);
        let child = Block::new(root.digest(), payload(2), 2);
        let orphan = Block::new(payload(9), payload(3), 7);
        let root_digest = store.insert_block(root);
        let child_digest = store.insert_block(child);
        assert_eq!(child.parent, root_digest);

        assert_eq!(store.block(root_digest), Some(&root));
        assert_eq!(store.children(root_digest), vec![child_digest]);
        assert_eq!(store.children(child_digest), Vec::<Hash32>::new());
        assert_eq!(store.block(child_digest).map(|held| held.height), Some(2));
        assert_eq!(
            store.block(payload(9)),
            None,
            "an unknown digest has no block"
        );

        // A certificate exists only where one was formed.
        assert!(store.qc(root_digest).is_none());
        vote_range(&mut store, 0, 2, root_digest);
        assert!(store.certify(root_digest).is_some());
        assert_eq!(store.qc(root_digest).map(|qc| qc.block), Some(root_digest));
        assert_eq!(store.qc(root_digest).map(|qc| qc.height), Some(1));
        assert!(store.qc(child_digest).is_none());

        // A parent digest never seen as a block still answers with no children,
        // and a block whose parent is not held is still indexed under it.
        assert_eq!(store.children(orphan.parent), Vec::<Hash32>::new());
        let orphan_digest = store.insert_block(orphan);
        assert_eq!(store.children(orphan.parent), vec![orphan_digest]);
        assert_eq!(store.set(), set);
    }

    /// (h) A block is committed only if the block ITSELF carries a certificate:
    /// certified descendants do not commit an uncertified ancestor. Written
    /// because weakening the walk's `len == 0 || !certified` guard to `&&` left
    /// this uncertified root looking committed.
    #[test]
    fn an_uncertified_block_is_not_committed_by_certified_descendants() {
        let set = ValidatorSet::new(4).expect("n = 4");
        let mut store = ChainStore::new(set);

        let root = Block::new(Hash32::ZERO, payload(1), 1);
        let child = Block::new(root.digest(), payload(2), 2);
        let grandchild = Block::new(child.digest(), payload(3), 3);
        let root_digest = store.insert_block(root);
        let child_digest = store.insert_block(child);
        let grandchild_digest = store.insert_block(grandchild);

        // The two descendants are certified; the root is deliberately not.
        for digest in [child_digest, grandchild_digest] {
            vote_range(&mut store, 0, 2, digest);
            assert!(store.certify(digest).is_some());
        }
        assert!(store.qc(root_digest).is_none());

        assert!(
            !store.is_committed(root_digest),
            "an uncertified block is not the root of a certified chain"
        );
        assert!(
            !store.is_committed(child_digest),
            "a 2-chain is not a 3-chain"
        );
        assert!(!store.is_committed(grandchild_digest));
        assert!(store.commit_rule().is_none());
    }

    /// (i) Two 3-chains at the SAME heights both qualify, and the rule breaks the
    /// tie by digest, deterministically. The Byzantine voters may sign both (they
    /// may equivocate), so the two chains occupy the same heights and neither is
    /// preferred by height. Written because every mutant of the tie-break clause
    /// survived the existing tests, which never put two candidates side by side.
    #[test]
    fn the_commit_rule_breaks_a_tie_by_digest() {
        let set = ValidatorSet::new(4).expect("n = 4"); // f = 1, quorum = 3
        let mut store = ChainStore::new(set);
        for validator in 0..3 {
            store.mark_byzantine(validator).expect("a validator");
        }

        let chain = |store: &mut ChainStore, fill: u8| -> Vec<Hash32> {
            let mut digests = Vec::new();
            let mut parent = Hash32::ZERO;
            for step in 0..3u64 {
                let block = Block::new(parent, payload(fill + step as u8), step + 1);
                parent = store.insert_block(block);
                digests.push(parent);
            }
            for digest in &digests {
                vote_range(store, 0, 2, *digest);
                assert!(store.certify(*digest).is_some(), "every link is certified");
            }
            digests
        };

        let first = chain(&mut store, 10);
        let second = chain(&mut store, 20);
        assert_ne!(first[0], second[0], "the two roots are distinct blocks");
        assert_eq!(store.block(first[0]).map(|b| b.height), Some(1));
        assert_eq!(store.block(second[0]).map(|b| b.height), Some(1));

        // Both roots head a 3-chain of their own, so the height cannot decide and
        // the greater digest must.
        assert!(store.is_committed(first[0]));
        assert!(store.is_committed(second[0]));
        let expected = if first[0] > second[0] {
            first[0]
        } else {
            second[0]
        };
        let committed = store.commit_rule().expect("both chains commit something");
        assert_eq!(committed.block, expected, "the greater digest wins the tie");
        assert_eq!(committed.height, 1);
        assert_eq!(committed.chain.len(), 3);
    }

    /// (j) Height beats digest: when two 3-chains sit at different heights, the
    /// rule returns the taller one even when the shorter one has the greater
    /// digest. Written because the existing tests only ever had ONE candidate, so
    /// every mutant of the height comparison survived.
    #[test]
    fn the_commit_rule_prefers_the_greater_height() {
        let set = ValidatorSet::new(4).expect("n = 4");
        let mut store = ChainStore::new(set);

        let chain = |store: &mut ChainStore, base: u64, fill: u8| -> Hash32 {
            let mut parent = Hash32::ZERO;
            let mut digests = Vec::new();
            for step in 0..3u64 {
                let block = Block::new(parent, payload(fill + step as u8), base + 1 + step);
                parent = store.insert_block(block);
                digests.push(parent);
            }
            for digest in &digests {
                vote_range(store, 0, 2, *digest);
                assert!(store.certify(*digest).is_some());
            }
            digests[0]
        };

        // Three 3-chains at heights 1, 4 and 7. Each occupies its own height
        // range, so no honest voter equivocates, and the three roots are distinct
        // blocks. The visit order (the block map is a BTreeMap, so ascending by
        // digest) is asserted below; both assertions are what make the mutants
        // observable: the tallest must be seen AFTER the shortest - otherwise the
        // height comparison is never the thing that picks it - and the MIDDLE
        // chain must be seen after the tallest with a GREATER digest, which is the
        // case a tie-break weakened to `digest > best` alone would wrongly prefer.
        let short = chain(&mut store, 0, 30);
        let tall = chain(&mut store, 6, 40);
        let mid = chain(&mut store, 3, 50);
        assert_eq!(store.block(short).map(|b| b.height), Some(1));
        assert_eq!(store.block(mid).map(|b| b.height), Some(4));
        assert_eq!(store.block(tall).map(|b| b.height), Some(7));
        assert!(store.is_committed(short));
        assert!(store.is_committed(mid));
        assert!(store.is_committed(tall));
        assert!(
            tall > short,
            "fixture: the tallest root sorts after the shortest"
        );
        assert!(
            mid > tall,
            "fixture: the middle chain sorts after the tallest"
        );

        let committed = store.commit_rule().expect("a 3-chain commits");
        assert_eq!(
            committed.block, tall,
            "height decides, not the greater digest of a shorter chain"
        );
        assert_eq!(committed.height, 7);
        assert_eq!(committed.payload, payload(40));
    }
}
