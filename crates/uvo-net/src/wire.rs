//! The HotStuff driver over the real TCP carrier: blocks, votes, certificates.
//!
//! [`crate::sim`] models agreement in one process. This module runs the same
//! agreement over sockets: every node is a thread, every link is a loopback TCP
//! connection authenticated with the NR-5 challenge–response, and every message
//! is a signed canonical-CBOR [`Envelope`]. What crosses the wire is strictly
//! more than the simulator's model carries: a **block** (parent, height, batch),
//! a **signed block vote**, and a **certificate** whose signed votes every
//! receiver re-verifies and counts for itself, so a certificate is bound to
//! identities the `uvo-hotstuff` model deliberately leaves opaque.
//!
//! ## The protocol this driver runs
//!
//! Chained HotStuff, one block per round, with the 3-chain commit rule of
//! [`uvo_hotstuff`]:
//!
//! 1. The round's leader is `(round + view) % n`. It applies the round's batch
//!    to its own head state, builds `Block { parent, payload: commitment of the
//!    applied state, height }`, inserts it into its [`ChainStore`], records its
//!    own vote and broadcasts the block.
//! 2. Every follower checks the block against its own head (`parent` and
//!    `height`), applies the batch, votes with its own signature, and records
//!    its own vote locally.
//! 3. The leader collects signed votes until a quorum of distinct voters
//!    answers, appends **its own signed vote** and broadcasts the certificate —
//!    the signed votes themselves, never a count.
//! 4. Every receiver re-verifies each vote's signature and sender binding,
//!    counts distinct voters, refuses anything below the quorum, records the
//!    votes, certifies the block and promotes the state it had already applied.
//!    [`ChainStore::commit_rule`] then reports any newly committed block, which
//!    the driver appends to its committed log.
//!
//! A round whose leader does not answer within the deadline moves to the next
//! view; after one full leader rotation the round reports
//! [`WireError::Protocol`] rather than silently stalling. A node that is
//! *silent* (it authenticates and then closes its connections) is the partition
//! case: its peers observe the link close, and no certificate can reach the
//! quorum, so nothing commits.
//!
//! ## Determinism, and where the clock is allowed
//!
//! The whole world is a function of `(seed, nodes)`: node devices come from the
//! same seeded PRNG the simulator uses, drawn in the same order, so the wire
//! driver and the simulator observe the same identities for the same seed. The
//! batch recipe for a round is a pure function of the round and that world, so
//! two different leaders of the same height propose the identical block.
//! Wall-clock time appears only as a **liveness bound** on waiting for a
//! message, never as an input to a state transition (NR-19): a deadline that
//! expires means "this view produced nothing", exactly like the simulator's
//! silent view.
//!
//! ## What this is not
//!
//! It is not a deployment: loopback sockets, a fixed member list handed in by
//! the caller, no discovery, no TLS, no replay window beyond the NR-5 session
//! construct, and no key exchange (the HIDE hybrid handshake is the
//! authentication, as everywhere in this crate). Consensus symptoms the tests
//! pin — mutual agreement, the 3-chain commit, view change past a silent
//! leader, refusal to commit without a quorum — are the ones stated there.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use uvo_hide::Device;
use uvo_hotstuff::{Block, ChainStore, ValidatorSet};
use uvo_state::State;
use uvo_transaction::{Output, SignerRef, Transaction, TxBody};
use uvo_types::{Hash32, Quantity};

use uvo_transport::auth::{Authenticator, NodeId as AuthId};
use uvo_transport::derive_identity_root;
use uvo_transport::frame;
use uvo_transport::stream::{mutual_handshake, Connection, HandshakeError, LinkError, Listener};

use crate::envelope::{Envelope, EnvelopeBody, NodeId as EnvelopeId, Payload};
use crate::sim::fixture::{
    apply_batch, chain, device, entity, initial_state, world_domain, NetRng,
};
use crate::NetError;

/// What the wire driver can fail with, over and above a protocol refusal.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum WireError {
    /// The byte stream failed.
    Link(LinkError),
    /// The NR-5 handshake failed.
    Handshake(HandshakeError),
    /// A protocol envelope was refused.
    Net(NetError),
    /// The driver itself refuses: a bad plan, a peer outside the fixed set, a
    /// block that does not extend the receiver's head, a certificate below the
    /// quorum, or a round that ran out of views.
    Protocol(&'static str),
}

impl From<LinkError> for WireError {
    fn from(error: LinkError) -> Self {
        WireError::Link(error)
    }
}

impl From<HandshakeError> for WireError {
    fn from(error: HandshakeError) -> Self {
        WireError::Handshake(error)
    }
}

impl From<NetError> for WireError {
    fn from(error: NetError) -> Self {
        WireError::Net(error)
    }
}

impl core::fmt::Display for WireError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            WireError::Link(error) => write!(f, "the link failed: {error}"),
            WireError::Handshake(error) => write!(f, "the handshake failed: {error}"),
            WireError::Net(error) => write!(f, "the protocol refused a message: {error}"),
            WireError::Protocol(reason) => write!(f, "the driver refused: {reason}"),
        }
    }
}

impl std::error::Error for WireError {}

/// What to run over the sockets.
#[derive(Clone, Debug)]
pub struct WirePlan {
    /// The world seed: node devices and the batch recipe are functions of it.
    pub seed: u64,
    /// The member count, `n = 3f + 1`; 4 to 200 inclusive.
    pub nodes: usize,
    /// Transfers after the initial issue (round 0 issues, every later round
    /// transfers the object along the fixed alice/bob recipe).
    pub transfers: usize,
    /// The per-view deadline in milliseconds — the liveness bound (NR-19).
    pub deadline_ms: u64,
    /// Member indices that authenticate and then close their connections: the
    /// partition case.
    pub silent: Vec<usize>,
}

impl WirePlan {
    /// An honest plan: no silent members.
    pub fn honest(seed: u64, nodes: usize, transfers: usize, deadline_ms: u64) -> WirePlan {
        WirePlan {
            seed,
            nodes,
            transfers,
            deadline_ms,
            silent: Vec::new(),
        }
    }
}

/// What the run observed, per node, in member-index order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WireReport {
    /// Each node's final state commitment.
    pub heads: Vec<(EnvelopeId, Hash32)>,
    /// Each node's tip block digest.
    pub tips: Vec<(EnvelopeId, Hash32)>,
    /// Each node's committed block digests, in commit order, oldest first.
    pub committed: Vec<(EnvelopeId, Vec<Hash32>)>,
}

impl WireReport {
    /// The final state commitments, in member order — the equality the run is
    /// about.
    pub fn commitments(&self) -> Vec<Hash32> {
        self.heads.iter().map(|(_, state)| *state).collect()
    }

    /// The committed-digest logs, in member order.
    pub fn committed_logs(&self) -> Vec<&Vec<Hash32>> {
        self.committed.iter().map(|(_, log)| log).collect()
    }

    /// A digest over the whole report, so a run can be pinned: the node ids,
    /// their state commitments, their tips and their committed logs, in member
    /// order, under one domain separator.
    pub fn digest(&self) -> Hash32 {
        let mut parts: Vec<Vec<u8>> = Vec::new();
        for (id, state) in &self.heads {
            parts.push(id.as_bytes().to_vec());
            parts.push(state.as_bytes().to_vec());
        }
        for (_, tip) in &self.tips {
            parts.push(tip.as_bytes().to_vec());
        }
        for (_, log) in &self.committed {
            parts.push((log.len() as u64).to_be_bytes().to_vec());
            for digest in log {
                parts.push(digest.as_bytes().to_vec());
            }
        }
        let borrowed: Vec<&[u8]> = parts.iter().map(|part| part.as_slice()).collect();
        uvo_crypto::tagged_hash(b"UVO/1.0 net wire report", &borrowed)
    }
}

/// A world member: the identity material a node rebuilds from the seed, so two
/// runs (and two nodes of one run) derive the same keys, ids and handshake
/// roots.
#[derive(Clone)]
struct Member {
    /// The 32-byte device seed (reproducible prototype material).
    seed: [u8; 32],
    /// The verifying key.
    key: Vec<u8>,
    /// The envelope identity: the simulator's `NodeId::from_hash(sha256(key))`.
    envelope_id: EnvelopeId,
    /// The handshake identity root: `derive_identity_root(key)`, the id the
    /// NR-5 response must be bound to (R-11).
    auth_id: AuthId,
}

impl Member {
    fn device(&self) -> Device {
        // key-material-ok: reproducible prototype devices from one seed.
        Device::from_seed(&self.seed).expect("a device from a fixed seed")
    }
}

/// Build the member of index `i`, drawing seeds in the simulator's order so the
/// wire world is the simulator world.
fn member(seed: u64, index: usize) -> Member {
    let mut rng = NetRng::new(seed);
    let mut drawn = [0u8; 32];
    for _ in 0..=index {
        drawn = rng.seed32();
    }
    // key-material-ok: reproducible prototype devices from one seed.
    let device = Device::from_seed(&drawn).expect("a device from a fixed seed");
    let key = device.verifying().to_bytes().to_vec();
    let envelope_id = EnvelopeId::from_hash(uvo_crypto::sha256(&key));
    let auth_id = AuthId::from_hash(derive_identity_root(&key));
    Member {
        seed: drawn,
        key,
        envelope_id,
        auth_id,
    }
}

/// What one member observed when the run ended.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MemberOutcome {
    /// The member's envelope identity.
    pub envelope_id: EnvelopeId,
    /// The final state commitment.
    pub state: Hash32,
    /// The tip block digest.
    pub tip: Hash32,
    /// The committed block digests, oldest first.
    pub committed: Vec<Hash32>,
}

/// A message from a reader thread to its node.
enum Inbound {
    /// One decoded envelope from peer `from`, with the bytes that carried it
    /// (kept so a vote can be re-sent inside a certificate verbatim).
    Envelope(usize, Envelope),
    /// The link to a peer failed and its reader stopped.
    Broken(usize),
}

/// How a connection was established, so the handshake runs on both ends.
enum Dial {
    /// This side dialled: it is the handshake's dialer and the peer index is
    /// known up front.
    Out(usize),
    /// This side accepted: the handshake names the peer, which must be one of
    /// the fixed members.
    In,
}

/// The per-view timeout, in one place.
fn deadline_of(plan: &WirePlan) -> Duration {
    Duration::from_millis(plan.deadline_ms)
}

/// Validate the plan and derive the world: members, the validator set and the
/// genesis state every node starts from.
fn validate(plan: &WirePlan) -> Result<(Vec<Member>, ValidatorSet, State), WireError> {
    if plan.nodes < 4 {
        return Err(WireError::Net(NetError::TooFewNodes { nodes: plan.nodes }));
    }
    if plan.nodes > 200 {
        return Err(WireError::Net(NetError::TooManyNodes { nodes: plan.nodes }));
    }
    let set = ValidatorSet::new(plan.nodes).map_err(|_| WireError::Protocol("n is not 3f + 1"))?;
    for index in &plan.silent {
        if *index >= plan.nodes {
            return Err(WireError::Protocol(
                "a silent index is outside the member list",
            ));
        }
    }
    let members: Vec<Member> = (0..plan.nodes).map(|i| member(plan.seed, i)).collect();
    let genesis_state = initial_state(world_domain(), plan.nodes + 2);
    Ok((members, set, genesis_state))
}

/// The batch a round orders: a pure function of the round and the fixed world,
/// so any leader of one height proposes the identical block.
fn batch_for(round: usize) -> Vec<Transaction> {
    let domain = world_domain();
    let issuer = entity(1);
    let qty = Quantity::new(1_000);
    let asset = uvo_value::AssetClass::derive_id("NET", 0, Some(issuer), domain);
    let issue = Transaction {
        domain,
        chain: chain(),
        timestamp: 1,
        nonce: 1,
        body: TxBody::Issue {
            asset,
            to: entity(1),
            amount: qty,
        },
        signers: vec![SignerRef {
            identity: issuer,
            device: device(1),
        }],
    };
    if round == 0 {
        return vec![issue];
    }
    // Every transfer spends the object the previous one created, so the
    // object id of round `r` is derived by walking the chain from the issue —
    // a pure function of the round, like everything else here.
    let mut object = uvo_value::derive_object_id(asset, qty, entity(1), issue.id(), 0);
    let mut transfer = issue.clone();
    for step in 1..=round {
        let (owner, to) = if step % 2 == 1 {
            (entity(1), entity(2))
        } else {
            (entity(2), entity(1))
        };
        let tx = Transaction {
            domain,
            chain: chain(),
            timestamp: step as u64 + 1,
            nonce: step as u64 + 1,
            body: TxBody::Transfer {
                inputs: vec![object],
                outputs: vec![Output { to, amount: qty }],
                memo: None,
            },
            signers: vec![SignerRef {
                identity: owner,
                device: device(owner.as_bytes()[0]),
            }],
        };
        object = uvo_value::derive_object_id(asset, qty, to, tx.id(), 0);
        transfer = tx;
    }
    vec![transfer]
}

/// A node's head: the digest, the height and the state at that digest.
struct Head {
    digest: Hash32,
    height: u64,
    state: State,
}

/// Run one plan to completion: every node in a thread, every link a real
/// loopback socket. Blocks until every node thread finishes.
pub fn run_plan(plan: &WirePlan) -> Result<WireReport, WireError> {
    let (members, set, genesis_state) = validate(plan)?;

    // Bind every listener up front so each node can be given the full address
    // list (the fixed member list this driver has instead of discovery).
    let mut listeners: Vec<Option<Listener>> = Vec::with_capacity(plan.nodes);
    let mut addrs: Vec<String> = Vec::with_capacity(plan.nodes);
    for _ in 0..plan.nodes {
        let listener = Listener::bind("127.0.0.1:0")?;
        addrs.push(listener.local_addr()?);
        listeners.push(Some(listener));
    }

    let mut handles: Vec<JoinHandle<Result<MemberOutcome, WireError>>> = Vec::new();
    for index in 0..plan.nodes {
        let listener = listeners[index].take().expect("one listener per node");
        let members = members.clone();
        let plan = plan.clone();
        let addrs = addrs.clone();
        let genesis = genesis_state.clone();
        let set = set;
        handles.push(thread::spawn(move || {
            run_node(index, &members, set, &genesis, &addrs, listener, &plan)
        }));
    }

    let mut outcomes: Vec<MemberOutcome> = Vec::new();
    for handle in handles {
        let outcome = handle
            .join()
            .map_err(|_| WireError::Protocol("a node thread panicked"))??;
        outcomes.push(outcome);
    }

    Ok(WireReport {
        heads: outcomes
            .iter()
            .map(|outcome| (outcome.envelope_id, outcome.state))
            .collect(),
        tips: outcomes
            .iter()
            .map(|outcome| (outcome.envelope_id, outcome.tip))
            .collect(),
        committed: outcomes
            .iter()
            .map(|outcome| (outcome.envelope_id, outcome.committed.clone()))
            .collect(),
    })
}

/// Run ONE member of the plan, with the caller owning the listener.
///
/// This is the entry point a **process-per-node** run uses: the caller binds
/// the member's listener (so the operating system has already chosen its port)
/// and passes the addresses of the **higher-indexed** members — the only ones
/// this member dials, because the staircase rule gives every pair exactly one
/// dialer. `addrs[i]` must be the address of member `i`; entries at or below
/// the member's own index are ignored.
pub fn run_member(
    plan: &WirePlan,
    index: usize,
    addrs: &[String],
    listener: Listener,
) -> Result<MemberOutcome, WireError> {
    let (members, set, genesis_state) = validate(plan)?;
    if index >= members.len() {
        return Err(WireError::Protocol("the member index is outside the plan"));
    }
    if addrs.len() != members.len() {
        return Err(WireError::Protocol(
            "the address list does not match the plan",
        ));
    }
    run_node(index, &members, set, &genesis_state, addrs, listener, plan)
}

/// One node: connect, authenticate, then run the protocol (or authenticate and
/// leave, when the plan names this member silent).
#[allow(clippy::too_many_lines)]
fn run_node(
    index: usize,
    members: &[Member],
    set: ValidatorSet,
    genesis_state: &State,
    addrs: &[String],
    listener: Listener,
    plan: &WirePlan,
) -> Result<MemberOutcome, WireError> {
    let n = members.len();
    let me = &members[index];
    let stop = Arc::new(AtomicBool::new(false));
    let deadline = deadline_of(plan);

    // Connect phase: dial every higher member first (the backlog holds the
    // connections until the peer accepts), then accept every lower one.
    let mut links: Vec<(usize, Connection, Dial)> = Vec::with_capacity(n - 1);
    for peer in (index + 1)..n {
        let connection = Connection::connect(&addrs[peer])?;
        connection.set_deadline_ms(plan.deadline_ms)?;
        links.push((peer, connection, Dial::Out(peer)));
    }
    for _ in 0..index {
        let connection = listener.accept()?;
        connection.set_deadline_ms(plan.deadline_ms)?;
        links.push((usize::MAX, connection, Dial::In));
        let placeholder = links.len() - 1;
        // The peer index for an accepted connection is only known after the
        // handshake, so keep the ordering stable and fill it then.
        debug_assert_eq!(links[placeholder].0, usize::MAX);
    }

    // Handshake phase: one thread per connection, so the four-message exchange
    // cannot deadlock on the order two nodes process their links in.
    let (handshake_tx, handshake_rx) =
        channel::<(usize, Result<(AuthId, Connection), WireError>)>();
    let mut handshake_threads: Vec<JoinHandle<()>> = Vec::new();
    for (_peer_hint, connection, dial) in links {
        let my_seed = me.seed;
        let my_root = me.auth_id;
        let seed = plan.seed;
        let tx = handshake_tx.clone();
        handshake_threads.push(thread::spawn(move || {
            let (dialer, hint) = match dial {
                Dial::Out(peer) => (true, peer),
                Dial::In => (false, usize::MAX),
            };
            let mut nonce_rng = NetRng::new(
                seed.wrapping_add(0x5EED)
                    .wrapping_add((hint as u64).wrapping_mul(31).wrapping_add(index as u64)),
            );
            let nonce = nonce_rng.seed32();
            // key-material-ok: reproducible prototype devices from one seed.
            let device = Device::from_seed(&my_seed).expect("a device from a fixed seed");
            let mut authenticator = Authenticator::new();
            let mut connection = connection;
            let result = mutual_handshake(
                &mut connection,
                &mut authenticator,
                &device,
                my_root,
                dialer,
                nonce,
            )
            .map_err(WireError::Handshake)
            .map(|peer| (peer.id, connection));
            let _ = tx.send((hint, result));
        }));
    }
    drop(handshake_tx);

    // Collect the handshakes, resolving each authenticated id to its member
    // index — the fixed set is the membership check (a stranger is refused by
    // the driver, not by the handshake).
    let mut authenticated: Vec<(usize, Connection)> = Vec::with_capacity(n - 1);
    for _ in 0..(n - 1) {
        let (peer_hint, result) = handshake_rx
            .recv()
            .map_err(|_| WireError::Protocol("a handshake thread vanished"))?;
        let (id, connection) = result?;
        let peer = members
            .iter()
            .position(|member| member.auth_id == id)
            .ok_or(WireError::Protocol(
                "an authenticated peer is outside the fixed set",
            ))?;
        if peer == index {
            return Err(WireError::Protocol("a node authenticated itself"));
        }
        if peer_hint != usize::MAX && peer_hint != peer {
            return Err(WireError::Protocol(
                "the authenticated peer is not the one that was dialled",
            ));
        }
        if authenticated.iter().any(|(held, _)| *held == peer) {
            return Err(WireError::Protocol("a peer connected twice"));
        }
        authenticated.push((peer, connection));
    }
    for thread in handshake_threads {
        let _ = thread.join();
    }

    // A silent member authenticates and leaves: its peers see the close.
    if plan.silent.contains(&index) {
        drop(authenticated);
        return Ok(MemberOutcome {
            envelope_id: me.envelope_id,
            state: genesis_state.commitment(),
            tip: genesis_block(genesis_state).digest(),
            committed: Vec::new(),
        });
    }

    // Reader phase: one thread per link pushing decoded envelopes into this
    // node's channel; the node keeps its own handle for writing.
    let (inbound_tx, inbound_rx) = channel::<Inbound>();
    let mut writers: BTreeMap<usize, Connection> = BTreeMap::new();
    let mut readers: Vec<JoinHandle<()>> = Vec::new();
    for (peer, connection) in authenticated {
        let reader_connection = connection.try_clone()?;
        let tx = inbound_tx.clone();
        let stop = Arc::clone(&stop);
        readers.push(spawn_reader(peer, reader_connection, tx, stop));
        writers.insert(peer, connection);
    }
    drop(inbound_tx);

    let result = run_protocol(
        index,
        members,
        set,
        genesis_state,
        plan,
        &mut writers,
        &inbound_rx,
        deadline,
    );

    // Wind the readers down: they exit on the next read timeout.
    stop.store(true, Ordering::SeqCst);
    for reader in readers {
        let _ = reader.join();
    }
    result
}

/// The genesis block: the root of every node's chain, certified locally by
/// recording every member's vote (the genesis is the world every node is given,
/// so no signature crosses the wire for it).
fn genesis_block(state: &State) -> Block {
    Block::new(Hash32::ZERO, state.commitment(), 0)
}

/// One reader thread: read canonical frames off one link and forward them.
fn spawn_reader(
    peer: usize,
    mut connection: Connection,
    tx: Sender<Inbound>,
    stop: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || loop {
        match connection.recv_bytes() {
            Ok(bytes) => match frame::decode::<Envelope>(&bytes) {
                Ok(envelope) => {
                    if tx.send(Inbound::Envelope(peer, envelope)).is_err() {
                        return;
                    }
                }
                Err(_) => {
                    // A frame this driver cannot read is a protocol failure: say
                    // so and stop reading this link (the node reports it).
                    if tx.send(Inbound::Broken(peer)).is_err() {
                        return;
                    }
                    return;
                }
            },
            Err(LinkError::Timeout) => {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
            }
            Err(_) => {
                let _ = tx.send(Inbound::Broken(peer));
                return;
            }
        }
    })
}

/// What the driver does with one inbound message.
enum Reaction {
    /// Nothing yet; keep waiting.
    Idle,
    /// The round completed (a block committed for this round's certificate).
    RoundDone,
}

/// The protocol loop: rounds of (leader proposes, members vote, leader
/// certificates), each round bounded by views until a member that answers
/// leads.
#[allow(clippy::too_many_arguments)]
fn run_protocol(
    index: usize,
    members: &[Member],
    set: ValidatorSet,
    genesis_state: &State,
    plan: &WirePlan,
    writers: &mut BTreeMap<usize, Connection>,
    inbound: &Receiver<Inbound>,
    deadline: Duration,
) -> Result<MemberOutcome, WireError> {
    let n = members.len();
    let quorum = set.quorum();
    let mut store = ChainStore::new(set);
    let genesis = genesis_block(genesis_state);
    let genesis_digest = store.insert_block(genesis);
    for voter in 0..n {
        store
            .record_vote(voter, genesis_digest)
            .map_err(|_| WireError::Protocol("the genesis vote book refused"))?;
    }
    store
        .certify(genesis_digest)
        .ok_or(WireError::Protocol("the genesis did not certify"))?;

    let mut head = Head {
        digest: genesis_digest,
        height: 0,
        state: genesis_state.clone(),
    };
    let mut pending: BTreeMap<Hash32, State> = BTreeMap::new();
    let mut committed: Vec<Hash32> = Vec::new();
    let rounds = 1 + plan.transfers;

    for round in 0..rounds {
        let mut view = 0usize;
        let batch = batch_for(round);
        loop {
            if view >= n {
                return Err(WireError::Protocol(
                    "a round ran out of views without a certificate",
                ));
            }
            let leader = (round + view) % n;
            let started = Instant::now();
            let leader_is_me = leader == index;

            if leader_is_me {
                let candidate = apply_batch(&head.state, &batch).map_err(|code| {
                    WireError::Net(NetError::BatchRejected {
                        node: members[index].envelope_id,
                        code,
                    })
                })?;
                let block = Block::new(head.digest, candidate.commitment(), head.height + 1);
                let digest = store.insert_block(block);
                pending.insert(digest, candidate);
                store
                    .record_vote(index, digest)
                    .map_err(|_| WireError::Protocol("the leader equivocated against itself"))?;
                broadcast(
                    writers,
                    members,
                    index,
                    round as u64,
                    view as u64,
                    Payload::Block {
                        parent: block.parent,
                        height: block.height,
                        batch: batch.clone(),
                    },
                );
                let mut votes: Vec<Envelope> = Vec::new();
                let mut voters: BTreeSet<usize> = BTreeSet::new();
                voters.insert(index);
                while voters.len() < quorum {
                    let remaining = remaining_of(started, deadline);
                    let Some(remaining) = remaining else { break };
                    match inbound.recv_timeout(remaining) {
                        Ok(Inbound::Envelope(peer, envelope)) => {
                            let peer = peer as usize;
                            if envelope.body.round != round as u64 {
                                continue;
                            }
                            verify_from(&envelope, &members[peer])?;
                            // A voter that already moved to a later view still
                            // names the same block (the recipe is a function of
                            // the height), so adopt its view and count it.
                            if envelope.body.view > view as u64 {
                                view = envelope.body.view as usize;
                            }
                            let Payload::BlockVote { block, height } = &envelope.body.payload
                            else {
                                continue;
                            };
                            if *block != digest || *height != block_height(&store, digest) {
                                continue;
                            }
                            store.record_vote(peer, digest).map_err(|_| {
                                WireError::Protocol("a member voted twice at one height")
                            })?;
                            if voters.insert(peer) {
                                votes.push(envelope);
                            }
                        }
                        Ok(Inbound::Broken(peer)) => {
                            // The link is closed: stop writing into it.
                            writers.remove(&(peer as usize));
                        }
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
                if voters.len() >= quorum {
                    store
                        .certify(digest)
                        .ok_or(WireError::Protocol("the vote book did not certify"))?;
                    // The certificate carries the signed votes AND the leader's
                    // own signature, so it reaches the quorum on its own.
                    let mine = Envelope::sign(
                        EnvelopeBody {
                            sender: members[index].envelope_id,
                            round: round as u64,
                            view: view as u64,
                            payload: Payload::BlockVote {
                                block: digest,
                                height: block.height,
                            },
                        },
                        &members[index].device(),
                    );
                    votes.push(mine);
                    broadcast(
                        writers,
                        members,
                        index,
                        round as u64,
                        view as u64,
                        Payload::Certificate {
                            block: digest,
                            height: block.height,
                            votes,
                        },
                    );
                    head.height = block.height;
                    head.digest = digest;
                    head.state = pending.remove(&digest).ok_or(WireError::Protocol(
                        "the leader lost the state it certified",
                    ))?;
                    commit_new(&store, &mut committed);
                    break;
                }
            } else {
                let mut voted: Option<(Hash32, u64)> = None;
                let mut done = false;
                while let Some(remaining) = remaining_of(started, deadline) {
                    let message = inbound.recv_timeout(remaining);
                    let action = match message {
                        Ok(Inbound::Envelope(peer, envelope)) => handle_as_follower(
                            peer as usize,
                            &envelope,
                            leader,
                            round as u64,
                            &mut view,
                            index,
                            members,
                            &mut store,
                            &mut head,
                            &mut pending,
                            &mut committed,
                            writers,
                            quorum,
                            &mut voted,
                        )?,
                        Ok(Inbound::Broken(_)) => Reaction::Idle,
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => break,
                    };
                    if matches!(action, Reaction::RoundDone) {
                        done = true;
                        break;
                    }
                }
                if done {
                    break;
                }
            }
            view += 1;
        }
    }

    Ok(MemberOutcome {
        envelope_id: members[index].envelope_id,
        state: head.state.commitment(),
        tip: head.digest,
        committed,
    })
}

/// Handle one envelope as a follower, mutating the node's bookkeeping.
#[allow(clippy::too_many_arguments)]
fn handle_as_follower(
    peer: usize,
    envelope: &Envelope,
    leader: usize,
    round: u64,
    view: &mut usize,
    index: usize,
    members: &[Member],
    store: &mut ChainStore,
    head: &mut Head,
    pending: &mut BTreeMap<Hash32, State>,
    committed: &mut Vec<Hash32>,
    writers: &mut BTreeMap<usize, Connection>,
    quorum: usize,
    voted: &mut Option<(Hash32, u64)>,
) -> Result<Reaction, WireError> {
    if peer != leader {
        return Ok(Reaction::Idle);
    }
    if envelope.body.round != round {
        return Ok(Reaction::Idle);
    }
    verify_from(envelope, &members[peer])?;
    // A later view supersedes this node's view; an earlier one is a message
    // from an attempt that ended (its block cannot extend the head anyway).
    if envelope.body.view < *view as u64 {
        return Ok(Reaction::Idle);
    }
    *view = envelope.body.view as usize;
    match &envelope.body.payload {
        Payload::Block {
            parent,
            height,
            batch,
        } => {
            if *parent != head.digest || *height != head.height + 1 {
                return Err(WireError::Protocol(
                    "a block does not extend this node's head",
                ));
            }
            let candidate = apply_batch(&head.state, batch).map_err(|code| {
                WireError::Net(NetError::BatchRejected {
                    node: members[index].envelope_id,
                    code,
                })
            })?;
            let block = Block::new(*parent, candidate.commitment(), *height);
            let digest = store.insert_block(block);
            // Re-proposing the same height in a later view proposes the same
            // block (the recipe is a function of the height), so voting again
            // for that digest is idempotent; a different digest at the same
            // height would be an equivocation this node will not join.
            if let Some((held, _)) = voted {
                if *held != digest {
                    return Ok(Reaction::Idle);
                }
            }
            pending.insert(digest, candidate);
            let vote = Envelope::sign(
                EnvelopeBody {
                    sender: members[index].envelope_id,
                    round,
                    view: *view as u64,
                    payload: Payload::BlockVote {
                        block: digest,
                        height: *height,
                    },
                },
                &members[index].device(),
            );
            store
                .record_vote(index, digest)
                .map_err(|_| WireError::Protocol("this node voted twice at one height"))?;
            send_to(writers, leader, &vote);
            *voted = Some((digest, *height));
            Ok(Reaction::Idle)
        }
        Payload::Certificate {
            block,
            height,
            votes,
        } => {
            if *height <= head.height {
                // A message for a block this node already committed: done.
                return Ok(Reaction::RoundDone);
            }
            if voted.as_ref().map(|(digest, _)| *digest) != Some(*block) {
                return Ok(Reaction::Idle);
            }
            let mut voters: BTreeSet<usize> = BTreeSet::new();
            for vote in votes {
                let Some(from) = members
                    .iter()
                    .position(|member| member.envelope_id == vote.body.sender)
                else {
                    return Err(WireError::Protocol("a certificate vote is not a member"));
                };
                verify_from(vote, &members[from])?;
                if vote.body.round != round {
                    return Err(WireError::Protocol("a certificate carried a stale vote"));
                }
                let Payload::BlockVote {
                    block: voted_block,
                    height: voted_height,
                } = &vote.body.payload
                else {
                    return Err(WireError::Protocol("a certificate carried a non-vote"));
                };
                if *voted_block != *block || *voted_height != *height {
                    return Err(WireError::Protocol(
                        "a certificate vote names another block",
                    ));
                }
                store
                    .record_vote(from, *block)
                    .map_err(|_| WireError::Protocol("a member voted twice at one height"))?;
                voters.insert(from);
            }
            if voters.len() < quorum {
                return Err(WireError::Protocol("a certificate is below the quorum"));
            }
            store
                .certify(*block)
                .ok_or(WireError::Protocol("the vote book did not certify"))?;
            let state = pending.remove(block).ok_or(WireError::Protocol(
                "a certificate for a block never applied",
            ))?;
            head.state = state;
            head.digest = *block;
            head.height = *height;
            commit_new(store, committed);
            Ok(Reaction::RoundDone)
        }
        Payload::Propose { .. } | Payload::Vote { .. } | Payload::BlockVote { .. } => {
            Ok(Reaction::Idle)
        }
    }
}

/// Append any newly committed blocks to the node's log.
fn commit_new(store: &ChainStore, committed: &mut Vec<Hash32>) {
    if let Some(committed_block) = store.commit_rule() {
        if committed.last() != Some(&committed_block.block) {
            committed.push(committed_block.block);
        }
    }
}

/// The height of a digest already in the store (the driver only calls this for
/// digests it inserted).
fn block_height(store: &ChainStore, digest: Hash32) -> u64 {
    store.block(digest).map(|block| block.height).unwrap_or(0)
}

/// The remaining time until the deadline, or `None` once it has passed.
fn remaining_of(started: Instant, deadline: Duration) -> Option<Duration> {
    deadline.checked_sub(started.elapsed())
}

/// Verify that `envelope` is signed by `member` and names it. The round and
/// view are checked by the caller, which owns the current view.
fn verify_from(envelope: &Envelope, member: &Member) -> Result<(), WireError> {
    envelope.verify(&member.key)?;
    if envelope.body.sender != member.envelope_id {
        return Err(WireError::Protocol(
            "an envelope's sender does not match the key that signed it",
        ));
    }
    Ok(())
}

/// Send one envelope to one member, ignoring a peer that is gone.
fn send_to(writers: &mut BTreeMap<usize, Connection>, peer: usize, envelope: &Envelope) {
    if let Some(connection) = writers.get_mut(&peer) {
        let frame = frame::encode(envelope);
        let _ = connection.send_frame(&frame);
    }
}

/// Broadcast one envelope to every member but this one.
fn broadcast(
    writers: &mut BTreeMap<usize, Connection>,
    members: &[Member],
    from: usize,
    round: u64,
    view: u64,
    payload: Payload,
) {
    let body = EnvelopeBody {
        sender: members[from].envelope_id,
        round,
        view,
        payload,
    };
    let envelope = Envelope::sign(body, &members[from].device());
    for peer in 0..members.len() {
        if peer != from {
            send_to(writers, peer, &envelope);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One envelope a member signs, naming whatever sender the test asks for.
    fn vote_from(signer: &Member, sender: EnvelopeId) -> Envelope {
        Envelope::sign(
            EnvelopeBody {
                sender,
                round: 1,
                view: 0,
                payload: Payload::BlockVote {
                    block: Hash32::ZERO,
                    height: 1,
                },
            },
            &signer.device(),
        )
    }

    #[test]
    fn the_honest_envelope_verifies_and_a_forged_sender_does_not() {
        let zero = member(7, 0);
        let one = member(7, 1);
        let honest = vote_from(&zero, zero.envelope_id);
        assert!(verify_from(&honest, &zero).is_ok());

        // Signed by member 1, but the body names member 0: the signature is
        // valid under member 1's key, so only the sender binding refuses it.
        let forged = vote_from(&one, zero.envelope_id);
        assert!(matches!(
            verify_from(&forged, &one),
            Err(WireError::Protocol(_))
        ));

        // Signed by member 0 and naming member 0, verified against member 1's
        // key: the signature itself refuses it.
        assert!(verify_from(&honest, &one).is_err());
    }

    #[test]
    fn remaining_of_is_none_once_the_deadline_has_passed() {
        assert!(remaining_of(Instant::now(), Duration::from_secs(60)).is_some());
        let past = Instant::now() - Duration::from_millis(50);
        assert!(remaining_of(past, Duration::from_millis(10)).is_none());
    }

    /// A digest no node inserted reports height 0, and every refusal says
    /// something: the CLI prints these strings, so an empty one is a defect.
    #[test]
    fn an_unknown_digest_has_height_zero_and_every_refusal_reads() {
        let store = ChainStore::new(ValidatorSet::new(4).expect("four validators"));
        assert_eq!(block_height(&store, Hash32::ZERO), 0);

        let refusals = [
            WireError::Protocol("the driver refused this"),
            WireError::Link(LinkError::Closed),
            WireError::Link(LinkError::Timeout),
            WireError::Link(LinkError::Oversized { found: 7 }),
            WireError::Link(LinkError::Io { op: "accept" }),
        ];
        for refusal in refusals {
            let text = refusal.to_string();
            assert!(!text.is_empty(), "a refusal with no message");
            assert!(
                text.contains("failed") || text.contains("refused"),
                "a refusal that does not say what happened: {text}"
            );
        }
        let refused = WireError::Net(NetError::TooFewNodes { nodes: 3 });
        assert!(refused.to_string().contains("too few nodes"));
    }

    #[test]
    fn the_world_is_a_function_of_the_seed() {
        let again = member(7, 0);
        let zero = member(7, 0);
        assert_eq!(zero.envelope_id, again.envelope_id);
        let ids: Vec<EnvelopeId> = (0..4).map(|i| member(7, i).envelope_id).collect();
        let distinct: BTreeSet<EnvelopeId> = ids.iter().copied().collect();
        assert_eq!(distinct.len(), ids.len(), "one seed, four distinct members");
        assert_ne!(member(8, 0).envelope_id, zero.envelope_id);
    }

    #[test]
    fn commit_new_appends_each_root_once() {
        let set = ValidatorSet::new(4).expect("four validators");
        let mut store = ChainStore::new(set);
        let genesis = store.insert_block(Block::new(Hash32::ZERO, Hash32::ZERO, 0));
        for voter in 0..4 {
            store.record_vote(voter, genesis).expect("a genesis vote");
        }
        store.certify(genesis).expect("the genesis certifies");

        let mut parent = genesis;
        for height in 1..=2u64 {
            let block = Block::new(parent, Hash32::ZERO, height);
            let digest = store.insert_block(block);
            for voter in 0..4 {
                store.record_vote(voter, digest).expect("a vote");
            }
            store.certify(digest).expect("the block certifies");
            parent = digest;
        }

        let mut log: Vec<Hash32> = Vec::new();
        commit_new(&store, &mut log);
        assert_eq!(log, vec![genesis], "the 3-chain commits exactly the root");
        commit_new(&store, &mut log);
        assert_eq!(log.len(), 1, "a second pass appends nothing");
    }

    #[test]
    fn validate_refuses_a_plan_outside_its_bounds() {
        // The largest plan the driver accepts: 199 is the greatest `3f + 1`
        // under the 200-member ceiling, so an off-by-one at the ceiling is
        // caught from both sides.
        let largest = WirePlan {
            nodes: 199,
            ..WirePlan::honest(7, 4, 0, 10)
        };
        assert!(validate(&largest).is_ok(), "199 members are a valid plan");

        // 200 passes the ceiling and fails the arithmetic, so the two bounds
        // are told apart by different errors.
        let not_three_f_plus_one = WirePlan {
            nodes: 200,
            ..WirePlan::honest(7, 4, 0, 10)
        };
        assert!(matches!(
            validate(&not_three_f_plus_one),
            Err(WireError::Protocol(_))
        ));

        let too_many = WirePlan {
            nodes: 201,
            ..WirePlan::honest(7, 4, 0, 10)
        };
        assert!(matches!(
            validate(&too_many),
            Err(WireError::Net(NetError::TooManyNodes { nodes: 201 }))
        ));

        let mut bad_silent = WirePlan::honest(7, 4, 0, 10);
        bad_silent.silent = vec![4];
        assert!(matches!(validate(&bad_silent), Err(WireError::Protocol(_))));

        let mut not_three_f_plus_one = WirePlan::honest(7, 5, 0, 10);
        not_three_f_plus_one.silent = Vec::new();
        assert!(matches!(
            validate(&not_three_f_plus_one),
            Err(WireError::Protocol(_))
        ));
    }
}
