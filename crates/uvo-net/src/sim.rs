//! The deterministic, single-threaded agreement simulator.
//!
//! [`Sim`] models one domain's ordering round over a fixed validator set of
//! `n = 3f + 1` nodes. It is single-threaded, reads no clock, performs no I/O and
//! uses no floating point; the only entropy it accepts is its seed, fed to a
//! SplitMix64 PRNG defined here (no `rand`, no OS randomness). The same seed
//! therefore produces the same trace digest.
//!
//! Each node's identity is a HIDE device rebuilt deterministically from a seed
//! drawn from that PRNG (`uvo_hide::Device::from_seed`); its [`NodeId`] is the
//! SHA-256 of the device's verifying key. Envelopes are real HIDE hybrid
//! signatures (see [`crate::envelope`]).
//!
//! What a round does is described in the crate docs and the crate's README; what
//! it deliberately does **not** guarantee is there too. This module is the
//! prototype, not a proof.

use std::collections::BTreeMap;

use uvo_execution::{apply, AuthReport, RejectionCode};
use uvo_hide::Device;
use uvo_state::{IdentitySnapshot, State};
use uvo_transaction::{Output, SignerRef, Transaction, TxBody};
use uvo_types::{AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, ObjectId, Quantity};
use uvo_value::{derive_object_id, AssetClass};

use crate::envelope::{Envelope, EnvelopeBody, NodeId, Payload};
use crate::transport::{LoopbackTransport, Transport};
use crate::NetError;

/// A seeded SplitMix64 PRNG. Determinism, not security: the only entropy the
/// simulator accepts is its seed.
pub(crate) struct NetRng {
    state: u64,
}

impl NetRng {
    pub(crate) fn new(seed: u64) -> NetRng {
        NetRng { state: seed }
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Draw 32 bytes: four 64-bit words in big-endian order.
    pub(crate) fn seed32(&mut self) -> [u8; 32] {
        let mut out = [0u8; 32];
        for chunk in out.chunks_mut(8) {
            chunk.copy_from_slice(&self.next_u64().to_be_bytes());
        }
        out
    }
}

/// The economic identity with index `n`, as the simulator's fixed world names it.
pub(crate) fn entity(n: u8) -> EntityId {
    EntityId::from_bytes([n; 32])
}

/// The single device the simulator trusts for identity index `n`, derived from
/// the index so the whole world is a function of the index alone.
pub(crate) fn device(n: u8) -> DeviceId {
    DeviceId::from_bytes([n.wrapping_add(200); 32])
}

/// A synthetic HIDE log root for an identity, derived from its id (a stand-in
/// for the log this prototype does not build).
pub(crate) fn identity_root(id: EntityId) -> Hash32 {
    uvo_crypto::tagged_hash(b"UVO/1.0 net identity root", &[id.as_bytes()])
}

/// The fixed chain (ledger instance) every modelled transaction belongs to.
pub(crate) fn chain() -> ChainId {
    ChainId::from_bytes([1u8; 32])
}

/// The domain every `uvo-net` world belongs to: a domain-separated constant, so
/// the simulator and the wire driver observe the same world for the same seed.
pub(crate) fn world_domain() -> DomainId {
    DomainId::from_hash(uvo_crypto::tagged_hash(b"UVO/1.0 net domain", &[]))
}

/// The pieces of the deterministic world the wire driver shares with the
/// simulator, so both build byte-identical nodes from one seed.
pub(crate) mod fixture {
    pub(crate) use super::{
        apply_batch, auth_for, chain, device, entity, initial_state, world_domain, NetRng,
    };
}

/// The validator set and the crash faults the simulator models.
#[derive(Clone, Debug)]
pub struct Config {
    /// The number of nodes, `n = 3f + 1`; must be between 4 and 200 inclusive.
    pub nodes: usize,
    /// Node indices that are **silent** (a crash fault): they never propose and
    /// never vote, and a silent node that is not the leader does not stop the
    /// honest quorum.
    pub silent: Vec<usize>,
    /// The number of logical ticks a leader is given before its view times out
    /// and the leader index advances by one. Each tick is an abstract,
    /// clockless unit the simulator counts locally — the crate reads no wall
    /// clock.
    pub view_timeout: u64,
}

impl Config {
    /// A fault-free configuration of `nodes` nodes.
    pub fn honest(nodes: usize) -> Config {
        Config {
            nodes,
            silent: Vec::new(),
            view_timeout: 1,
        }
    }
}

/// A committed round: the value agreed and the nodes whose votes formed the
/// quorum.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Commit {
    /// The round that committed.
    pub round: u64,
    /// The view the round committed in.
    pub view: u64,
    /// The agreed state commitment.
    pub commitment: Hash32,
    /// The nodes whose votes formed the quorum, in ascending [`NodeId`] order.
    pub signers: Vec<NodeId>,
}

/// The outcome of a full simulation, for the CLI.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Report {
    /// The final agreed commitment.
    pub commitment: Hash32,
    /// SHA-256 of the canonical encoding of the trace lines.
    pub trace_digest: Hash32,
    /// How many rounds committed.
    pub rounds: u64,
}

/// One validator: its identity, its HIDE device, the device's verifying key and
/// its replica of the domain state.
struct Node {
    id: NodeId,
    device: Device,
    key: Vec<u8>,
    state: State,
    silent: bool,
}

impl Node {
    fn vote(&self, round: u64, view: u64, commitment: Hash32) -> Envelope {
        Envelope::sign(
            EnvelopeBody {
                sender: self.id,
                round,
                view,
                payload: Payload::Vote { commitment },
            },
            &self.device,
        )
    }
}

/// Build the fixed economic world every node starts from: `identities` known
/// identities (index `1..=identities`), each with one trusted device, and one
/// asset class `NET` issued by identity `1`.
pub(crate) fn initial_state(domain: DomainId, identities: usize) -> State {
    let mut state = State::new(domain);
    for index in 1..=identities {
        let id = entity(index as u8);
        state.identities.insert(
            id,
            IdentitySnapshot {
                root: identity_root(id),
                devices: vec![device(index as u8)],
                epoch: 0,
            },
        );
    }
    state.register_asset(AssetClass::new("NET", 0, Some(entity(1)), domain));
    state
}

/// The auth report the simulator uses: every declared signer is treated as
/// signature-verified. That models the engine's own split (signature *validity*
/// is the caller's job); the envelope signatures are verified for real.
pub(crate) fn auth_for(batch: &[Transaction]) -> AuthReport {
    let mut auth = AuthReport::new();
    for tx in batch {
        for signer in &tx.signers {
            auth.mark_verified(signer.identity, signer.device);
        }
    }
    auth
}

/// Apply a batch in order with the pure transition; stop at the first rejection.
pub(crate) fn apply_batch(state: &State, batch: &[Transaction]) -> Result<State, RejectionCode> {
    let mut next = state.clone();
    for tx in batch {
        let auth = auth_for(std::slice::from_ref(tx));
        next = apply(&next, tx, &auth).map_err(|rejection| rejection.code)?;
    }
    Ok(next)
}

fn short(id: &NodeId) -> String {
    id.to_hex()[..16].to_owned()
}

fn short_hash(hash: &Hash32) -> String {
    hash.to_hex()[..16].to_owned()
}

/// The largest number of views a single round is retried through before the
/// simulator reports [`NetError::NoProgress`] — one full rotation of leaders.
fn max_views(nodes: usize) -> u64 {
    nodes as u64
}

/// A deterministic, single-threaded agreement simulator over a fixed validator
/// set. See the crate docs for what it does and does not guarantee.
pub struct Sim {
    nodes: Vec<Node>,
    transport: LoopbackTransport,
    domain: DomainId,
    chain: ChainId,
    asset: AssetClassId,
    issuer: EntityId,
    issuer_device: DeviceId,
    f: usize,
    quorum: usize,
    round: u64,
    view: u64,
    tick: u64,
    view_timeout: u64,
    last_commitment: Hash32,
    trace: Vec<String>,
}

impl Sim {
    /// Build a simulator from `config` and `seed`.
    ///
    /// The whole world — every node's device, its [`NodeId`], the domain and the
    /// asset class — is a pure function of the seed and the node count, so two
    /// simulators with the same `(config, seed)` are byte-for-byte equivalent in
    /// everything they produce.
    pub fn new(config: Config, seed: u64) -> Result<Sim, NetError> {
        if config.nodes < 4 {
            return Err(NetError::TooFewNodes {
                nodes: config.nodes,
            });
        }
        if config.nodes > 200 {
            return Err(NetError::TooManyNodes {
                nodes: config.nodes,
            });
        }
        let mut rng = NetRng::new(seed);
        let domain = world_domain();
        let issuer = entity(1);
        let issuer_device = device(1);
        let asset = AssetClass::derive_id("NET", 0, Some(issuer), domain);

        let mut nodes = Vec::with_capacity(config.nodes);
        for index in 0..config.nodes {
            let seed = rng.seed32();
            // The ordering prototype derives node devices from its own PRNG so
            // that one run is reproducible from one seed.
            // key-material-ok: reproducible prototype devices from one seed.
            let device = Device::from_seed(&seed)
                .map_err(|_| NetError::Transport("the HIDE device could not be built"))?;
            let key = device.verifying().to_bytes().to_vec();
            let id = NodeId::from_hash(uvo_crypto::sha256(&key));
            let state = initial_state(domain, config.nodes + 2);
            nodes.push(Node {
                id,
                device,
                key,
                state,
                silent: config.silent.contains(&index),
            });
        }
        let f = (config.nodes - 1) / 3;
        let quorum = 2 * f + 1;
        let last_commitment = initial_state(domain, config.nodes + 2).commitment();
        Ok(Sim {
            nodes,
            transport: LoopbackTransport::new(),
            domain,
            chain: chain(),
            asset,
            issuer,
            issuer_device,
            f,
            quorum,
            round: 0,
            view: 0,
            tick: 0,
            view_timeout: config.view_timeout,
            last_commitment,
            trace: Vec::new(),
        })
    }

    /// The node identities, in index order.
    pub fn node_ids(&self) -> Vec<NodeId> {
        self.nodes.iter().map(|node| node.id).collect()
    }

    /// The quorum size, `2f + 1`.
    pub fn quorum(&self) -> usize {
        self.quorum
    }

    /// The tolerated fault count, `f = (n - 1) / 3`.
    pub fn faults(&self) -> usize {
        self.f
    }

    /// The number of logical ticks counted so far (one per failed view).
    pub fn ticks(&self) -> u64 {
        self.tick
    }

    /// The domain every node's state belongs to.
    pub fn domain(&self) -> DomainId {
        self.domain
    }

    /// The asset class the simulator issues.
    pub fn asset(&self) -> AssetClassId {
        self.asset
    }

    /// The issuer identity (index `1`).
    pub fn issuer(&self) -> EntityId {
        self.issuer
    }

    /// The fixed recipient identity `alice` (index `2`).
    pub fn alice(&self) -> EntityId {
        entity(2)
    }

    /// The fixed recipient identity `bob` (index `3`).
    pub fn bob(&self) -> EntityId {
        entity(3)
    }

    /// The last committed commitment (the initial state commitment before any
    /// commit).
    pub fn commitment(&self) -> Hash32 {
        self.last_commitment
    }

    /// The recorded trace lines, in order.
    pub fn trace(&self) -> &[String] {
        &self.trace
    }

    /// SHA-256 of the canonical encoding of the trace lines. Two runs with the
    /// same `(config, seed)` have the same digest.
    pub fn trace_digest(&self) -> Hash32 {
        uvo_crypto::sha256(&uvo_format::to_canonical(&self.trace))
    }

    /// Build an `ISSUE` transaction and the id of the object it creates.
    pub fn issue(&self, to: EntityId, amount: u128, nonce: u64) -> (Transaction, ObjectId) {
        let quantity = Quantity::new(amount);
        let tx = Transaction {
            domain: self.domain,
            chain: self.chain,
            timestamp: nonce,
            nonce,
            body: TxBody::Issue {
                asset: self.asset,
                to,
                amount: quantity,
            },
            signers: vec![SignerRef {
                identity: self.issuer,
                device: self.issuer_device,
            }],
        };
        let object = derive_object_id(self.asset, quantity, to, tx.id(), 0);
        (tx, object)
    }

    /// Build a `TRANSFER` of one object from `owner` to `to`, signed by `owner`'s
    /// derived device.
    pub fn transfer(
        &self,
        input: ObjectId,
        owner: EntityId,
        to: EntityId,
        amount: u128,
        nonce: u64,
    ) -> Transaction {
        Transaction {
            domain: self.domain,
            chain: self.chain,
            timestamp: nonce,
            nonce,
            body: TxBody::Transfer {
                inputs: vec![input],
                outputs: vec![Output {
                    to,
                    amount: Quantity::new(amount),
                }],
                memo: None,
            },
            signers: vec![SignerRef {
                identity: owner,
                device: device(owner.as_bytes()[0]),
            }],
        }
    }

    /// Apply `batch` to every node's current state without moving any of them,
    /// returning each node's resulting commitment or the rejection it hit. Used
    /// to show that a finalized object cannot be spent twice, on any node.
    pub fn evaluate_on_all(
        &self,
        batch: &[Transaction],
    ) -> Vec<(NodeId, Result<Hash32, RejectionCode>)> {
        self.nodes
            .iter()
            .map(|node| {
                (
                    node.id,
                    apply_batch(&node.state, batch).map(|state| state.commitment()),
                )
            })
            .collect()
    }

    /// Run one round in which the current leader proposes `batch` to every
    /// non-silent node. Commits when a quorum signs the same commitment;
    /// changes view and retries on a silent leader or a failed quorum.
    pub fn run_round(&mut self, batch: Vec<Transaction>) -> Result<Commit, NetError> {
        let plan = vec![batch; self.nodes.len()];
        self.drive(plan)
    }

    /// Run one round in which the leader **equivocates**: it proposes `first` to
    /// one half of the nodes and the conflicting `second` to the other half.
    /// This is detected as [`NetError::SplitView`] and no agreement is reported.
    pub fn run_equivocating_round(
        &mut self,
        first: Vec<Transaction>,
        second: Vec<Transaction>,
    ) -> Result<Commit, NetError> {
        let plan: Vec<Vec<Transaction>> = (0..self.nodes.len())
            .map(|index| {
                if index % 2 == 0 {
                    first.clone()
                } else {
                    second.clone()
                }
            })
            .collect();
        self.drive(plan)
    }

    /// A fixed scenario used by the CLI: issue to `alice`, then transfer to
    /// `bob`. Returns the final commitment and the trace digest.
    pub fn demo(seed: u64, nodes: usize) -> Result<Report, NetError> {
        let mut sim = Sim::new(Config::honest(nodes), seed)?;
        let (issue, object) = sim.issue(sim.alice(), 1_000, 1);
        sim.run_round(vec![issue])?;
        let transfer = sim.transfer(object, sim.alice(), sim.bob(), 1_000, 2);
        let commit = sim.run_round(vec![transfer])?;
        Ok(Report {
            commitment: commit.commitment,
            trace_digest: sim.trace_digest(),
            rounds: sim.round,
        })
    }

    /// Drive one round through as many views as it takes, up to one full leader
    /// rotation, then refuse with [`NetError::NoProgress`].
    fn drive(&mut self, plan: Vec<Vec<Transaction>>) -> Result<Commit, NetError> {
        let round = self.round;
        let limit = max_views(self.nodes.len());
        let mut view = self.view;
        let mut tried = 0u64;
        loop {
            if let Some(commit) = self.run_view(round, view, &plan)? {
                self.round = round + 1;
                self.view = view;
                self.last_commitment = commit.commitment;
                return Ok(commit);
            }
            tried += 1;
            self.tick += self.view_timeout;
            self.trace.push(format!(
                "round {round} view {view} timeout after {} ticks",
                self.view_timeout
            ));
            if tried >= limit {
                self.view = view;
                return Err(NetError::NoProgress { round });
            }
            view += 1;
        }
    }

    /// The leader index for a round and view: `(round + view) mod n`, so a view
    /// change moves the leader by exactly one.
    fn leader_index(&self, round: u64, view: u64) -> usize {
        (round.wrapping_add(view) % self.nodes.len() as u64) as usize
    }

    fn key_of(&self, id: NodeId) -> Result<Vec<u8>, NetError> {
        self.nodes
            .iter()
            .find(|node| node.id == id)
            .map(|node| node.key.clone())
            .ok_or(NetError::UnknownNode { node: id })
    }

    /// One attempt at one view. Returns the commit in this view, or `None` when
    /// this view produced no quorum (a silent leader, or too few votes).
    fn run_view(
        &mut self,
        round: u64,
        view: u64,
        plan: &[Vec<Transaction>],
    ) -> Result<Option<Commit>, NetError> {
        let count = self.nodes.len();
        let leader = self.leader_index(round, view);
        let leader_id = self.nodes[leader].id;
        self.trace.push(format!(
            "round {round} view {view} leader {}",
            short(&leader_id)
        ));

        if self.nodes[leader].silent {
            self.trace.push(format!(
                "round {round} view {view} leader silent -> view change"
            ));
            return Ok(None);
        }

        // The leader sends its proposal to every non-silent peer.
        for (index, batch) in plan.iter().enumerate() {
            if index == leader || self.nodes[index].silent {
                continue;
            }
            let body = EnvelopeBody {
                sender: leader_id,
                round,
                view,
                payload: Payload::Propose {
                    batch: batch.clone(),
                },
            };
            let envelope = Envelope::sign(body, &self.nodes[leader].device);
            self.transport
                .send(leader_id, self.nodes[index].id, envelope)?;
        }

        // Every non-silent node applies its batch and votes.
        let mut applied: Vec<Option<(Hash32, State)>> = vec![None; count];
        for index in 0..count {
            if self.nodes[index].silent {
                continue;
            }
            let batch = if index == leader {
                plan[index].clone()
            } else {
                let received = match self.transport.recv(self.nodes[index].id) {
                    Some(envelope) => envelope,
                    None => {
                        self.trace.push(format!(
                            "round {round} view {view} node {index} received no proposal"
                        ));
                        continue;
                    }
                };
                let leader_key = self.nodes[leader].key.clone();
                received.verify(&leader_key)?;
                if received.body.round != round || received.body.view != view {
                    return Err(NetError::StaleProposal {
                        expected_round: round,
                        expected_view: view,
                        round: received.body.round,
                        view: received.body.view,
                    });
                }
                match received.body.payload {
                    Payload::Propose { batch } => batch,
                    _ => {
                        return Err(NetError::Transport(
                            "a proposal carried something other than a batch",
                        ));
                    }
                }
            };
            let next = apply_batch(&self.nodes[index].state, &batch).map_err(|code| {
                NetError::BatchRejected {
                    node: self.nodes[index].id,
                    code,
                }
            })?;
            let commitment = next.commitment();
            applied[index] = Some((commitment, next));
            let vote = self.nodes[index].vote(round, view, commitment);
            self.transport.send(self.nodes[index].id, leader_id, vote)?;
        }

        // The leader collects the votes.
        let mut votes: BTreeMap<Hash32, Vec<NodeId>> = BTreeMap::new();
        while let Some(envelope) = self.transport.recv(leader_id) {
            let sender = envelope.body.sender;
            let key = self.key_of(sender)?;
            envelope.verify(&key)?;
            if envelope.body.round != round || envelope.body.view != view {
                return Err(NetError::StaleProposal {
                    expected_round: round,
                    expected_view: view,
                    round: envelope.body.round,
                    view: envelope.body.view,
                });
            }
            match envelope.body.payload {
                Payload::Vote { commitment } => {
                    votes.entry(commitment).or_default().push(sender);
                }
                _ => {
                    return Err(NetError::Transport(
                        "a vote carried something other than a commitment",
                    ));
                }
            }
        }

        // An honest round yields exactly one commitment. Two distinct
        // commitments mean the leader equivoated: report the split and never
        // claim agreement for this round. Keys are ordered, so the two named
        // commitments are deterministic.
        if votes.len() > 1 {
            let mut keys = votes.keys();
            let first = keys.next().copied();
            let second = keys.next().copied();
            if let (Some(first), Some(second)) = (first, second) {
                self.trace.push(format!(
                    "round {round} view {view} split {} vs {}",
                    short_hash(&first),
                    short_hash(&second)
                ));
                return Err(NetError::SplitView {
                    round,
                    view,
                    leader: leader_id,
                    first,
                    second,
                });
            }
        }

        if let Some((commitment, signers)) = votes.into_iter().next() {
            if signers.len() >= self.quorum {
                for (index, slot) in applied.into_iter().enumerate() {
                    if let Some((node_commitment, state)) = slot {
                        if node_commitment == commitment {
                            self.nodes[index].state = state;
                        }
                    }
                }
                self.trace.push(format!(
                    "round {round} view {view} committed {} with {} votes",
                    short_hash(&commitment),
                    signers.len()
                ));
                return Ok(Some(Commit {
                    round,
                    view,
                    commitment,
                    signers,
                }));
            }
        }

        self.trace
            .push(format!("round {round} view {view} no quorum"));
        Ok(None)
    }
}
