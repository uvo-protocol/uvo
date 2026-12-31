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
//! view; only after FOUR full leader rotations of empty views does the round
//! report [`WireError::Protocol`] rather than silently stalling -- one rotation
//! would let load alone flip the verdict, because on a saturated machine an
//! honest view expires exactly like a silent leader's (the silent-leader test
//! in `tests/wire.rs` carries the measurement). A node that is
//! *silent* (it authenticates and then closes its connections) is the partition
//! case: its peers observe the link close, and no certificate can reach the
//! quorum, so nothing commits.
//!
//! ## Pipelining, precisely
//!
//! The driver is pipelined in the sense chained HotStuff defines: a leader
//! proposes round `r + 1` as soon as it holds the quorum of votes for round
//! `r` — the certificate broadcast of round `r` and the block broadcast of
//! round `r + 1` leave it back to back, and it waits for **no** acknowledgement
//! that any follower applied round `r`. The only waits are the vote quorum
//! (which *is* the certificate) and the per-view deadline. Because commit lags
//! certification by the 3-chain, two certified blocks (`r`, `r - 1`) sit ahead
//! of the newest commit (`r - 2`) while the next round is already in flight.
//! What is **not** here: speculative or multi-proposal pipelining (a leader
//! proposes exactly one block per height) and any reordering experiment — a
//! proposal for round `r + 1` that arrives before round `r`'s certificate is
//! **held** (one slot), and **a member that falls behind is caught up**: every
//! round's batch is a pure function of its height and the world (`batch_for`),
//! so a certificate above this node's head — from whichever member sends it,
//! in whatever round this node is still in, since a certificate is judged on
//! the quorum of signatures it carries — makes it rebuild the rounds it has
//! not applied and **require** the result to reproduce the certificate's
//! block — a head it cannot rebuild is a `Protocol` fault. Before
//! that, out-of-order arrival cost a member its whole round (its later views
//! belong to leaders that have already moved on), which a test caught as
//! `a round ran out of views without a certificate` once in eight runs.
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
//! the caller (discovery exists only as the one hop [`crate::join`] adds), no
//! TLS, no replay window beyond the NR-5 session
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
pub struct Member {
    /// The 32-byte device seed (reproducible prototype material).
    pub seed: [u8; 32],
    /// The verifying key.
    pub key: Vec<u8>,
    /// The envelope identity: the simulator's `NodeId::from_hash(sha256(key))`.
    pub envelope_id: EnvelopeId,
    /// The handshake identity root: `derive_identity_root(key)`, the id the
    /// NR-5 response must be bound to (R-11).
    pub auth_id: AuthId,
}

impl Member {
    /// The member's signing device, rebuilt from its seed.
    pub fn device(&self) -> Device {
        // key-material-ok: reproducible prototype devices from one seed.
        Device::from_seed(&self.seed).expect("a device from a fixed seed")
    }

    /// A member from an explicit 32-byte device seed.
    ///
    /// This is the constructor a caller uses when the world's identities are
    /// **not** derived from one shared seed — the shape a deployment has, and
    /// the shape the join round needs: a recovering peer holds its own seed and
    /// can derive nobody else.
    pub fn from_seed(seed: [u8; 32]) -> Member {
        // key-material-ok: reproducible prototype devices from one seed.
        let device = Device::from_seed(&seed).expect("a device from a fixed seed");
        let key = device.verifying().to_bytes().to_vec();
        Member {
            seed,
            envelope_id: EnvelopeId::from_hash(uvo_crypto::sha256(&key)),
            auth_id: AuthId::from_hash(derive_identity_root(&key)),
            key,
        }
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
    Member::from_seed(drawn)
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

/// Validate a plan's parameters and derive what does not depend on identity:
/// the validator set and the genesis state every node starts from.
fn validate_plan(plan: &WirePlan) -> Result<(ValidatorSet, State), WireError> {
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
    let genesis_state = initial_state(world_domain(), plan.nodes + 2);
    Ok((set, genesis_state))
}

/// Validate a world the caller supplied: one member per plan slot, all distinct.
fn validate_members(plan: &WirePlan, members: &[Member]) -> Result<(), WireError> {
    if members.len() != plan.nodes {
        return Err(WireError::Protocol(
            "the member list does not match the plan",
        ));
    }
    let ids: std::collections::BTreeSet<AuthId> = members.iter().map(|m| m.auth_id).collect();
    if ids.len() != members.len() {
        return Err(WireError::Protocol("two members share one identity"));
    }
    Ok(())
}

/// Validate the plan and derive the world from its seed: one member per slot.
fn validate(plan: &WirePlan) -> Result<Vec<Member>, WireError> {
    validate_plan(plan)?;
    let members: Vec<Member> = (0..plan.nodes).map(|i| member(plan.seed, i)).collect();
    Ok(members)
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
    let members = validate(plan)?;
    run_plan_with(plan, &members)
}

/// Run one plan over a world the **caller** supplies, one `Member` per plan
/// slot.
///
/// This is the shape a deployment has: each node's identity comes from its own
/// key material rather than from one shared seed, so a peer cannot derive
/// anybody else. The validator set and the genesis state are the plan's (they
/// do not depend on identity), so only the members are the caller's.
/// [`run_plan`] is this function with the members derived from the plan's seed.
pub fn run_plan_with(plan: &WirePlan, members: &[Member]) -> Result<WireReport, WireError> {
    let (set, genesis_state) = validate_plan(plan)?;
    validate_members(plan, members)?;

    // Bind every listener up front so each node can be given the full address
    // list (the fixed member list this driver has instead of discovery).
    let mut listeners: Vec<Option<Listener>> = Vec::with_capacity(plan.nodes);
    let mut addrs: Vec<String> = Vec::with_capacity(plan.nodes);
    for _ in 0..plan.nodes {
        let listener = Listener::bind("127.0.0.1:0")?;
        addrs.push(listener.local_addr()?);
        listeners.push(Some(listener));
    }

    // Each node reports its outcome through a channel, so the collection is
    // BOUNDED: a node that never terminates - a view counter that stops
    // advancing, say, re-electing the same leader forever - must fail this run
    // rather than hang the test suite until the harness kills it (a hung suite
    // is recorded as a timeout, which says nothing about what the tests pin).
    // Ninety seconds is dozens of times the slowest honest run here: the
    // most patient plan carries a 30 s per-view deadline that its happy path
    // never touches.
    let (reports, outcomes_rx) = std::sync::mpsc::channel();
    let mut handles: Vec<JoinHandle<()>> = Vec::new();
    for (index, slot) in listeners.iter_mut().enumerate() {
        let listener = slot.take().expect("one listener per node");
        let members = members.to_vec();
        let plan = plan.clone();
        let addrs = addrs.clone();
        let genesis = genesis_state.clone();
        let reports = reports.clone();
        handles.push(thread::spawn(move || {
            // The index travels with the outcome: the report's vectors are in
            // member order, and its digest is frozen over them, so the
            // collection below restores that order rather than keeping the
            // order in which the nodes happened to finish.
            let _ = reports.send((
                index,
                run_node(index, &members, set, &genesis, &addrs, listener, &plan),
            ));
        }));
    }
    // Drop this thread's own sender, so a world whose every node has finished
    // (or panicked) ends the collection as a disconnect rather than a wait for
    // a message that can never come.
    drop(reports);

    let mut collected: Vec<Option<MemberOutcome>> = (0..plan.nodes).map(|_| None).collect();
    let bound = std::time::Duration::from_secs(90);
    for _ in 0..plan.nodes {
        match outcomes_rx.recv_timeout(bound) {
            Ok((index, Ok(outcome))) => collected[index] = Some(outcome),
            Ok((_, Err(error))) => return Err(error),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err(WireError::Protocol("a node thread panicked"));
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                return Err(WireError::Protocol(
                    "a node did not report inside the run's bound",
                ));
            }
        }
    }
    let outcomes: Vec<MemberOutcome> = collected
        .into_iter()
        .map(|outcome| outcome.expect("every node reported exactly once"))
        .collect();
    // Every node has reported; joining now is immediate and exists so a panic
    // inside a node is still reported as one.
    for handle in handles {
        handle
            .join()
            .map_err(|_| WireError::Protocol("a node thread panicked"))?;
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
    let (set, genesis_state) = validate_plan(plan)?;
    let members = validate(plan)?;
    run_node(index, &members, set, &genesis_state, addrs, listener, plan)
}

/// Run ONE member of a world the caller supplies — the shape the join round
/// uses, where every node holds only its own key material.
pub fn run_member_with(
    plan: &WirePlan,
    index: usize,
    members: &[Member],
    addrs: &[String],
    listener: Listener,
) -> Result<MemberOutcome, WireError> {
    let (set, genesis_state) = validate_plan(plan)?;
    validate_members(plan, members)?;
    if index >= members.len() {
        return Err(WireError::Protocol("the member index is outside the plan"));
    }
    if addrs.len() != members.len() {
        return Err(WireError::Protocol(
            "the address list does not match the plan",
        ));
    }
    run_node(index, members, set, &genesis_state, addrs, listener, plan)
}

/// The rounds a plan orders, in order: one issue, then `transfers` transfers.
///
/// This is the recipe the driver applies ([`batch_for`]), exposed so a caller
/// that serves the log a peer needs - or a test that wants to check one - uses
/// the same rounds the run did.
pub fn plan_rounds(plan: &WirePlan) -> Vec<Vec<Transaction>> {
    (0..=plan.transfers).map(batch_for).collect()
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
    if index >= members.len() {
        return Err(WireError::Protocol("the member index is outside the plan"));
    }
    if addrs.len() != members.len() {
        return Err(WireError::Protocol(
            "the address list does not match the plan",
        ));
    }
    let n = members.len();
    let me = &members[index];
    let stop = Arc::new(AtomicBool::new(false));
    let deadline = deadline_of(plan);

    // Connect phase: dial every higher member first (the backlog holds the
    // connections until the peer accepts), then accept every lower one.
    let mut links: Vec<(usize, Connection, Dial)> = Vec::with_capacity(n - 1);
    for (peer, addr) in addrs.iter().enumerate().skip(index + 1) {
        let connection = Connection::connect(addr)?;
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

    // Wind the readers down. A flag alone is not enough: a reader blocked in a
    // read cannot see it until its socket returns, which would be the whole
    // per-view deadline (measured: a clean run cost one deadline of wall time
    // for this reason). So each link's SENDING half is closed: the peer reads
    // what this node sent and then the end of the stream, and when the peer
    // finishes it closes its half in turn, which ends this node's read.
    //
    // Only the sending half. This node is done, but a slower member may not be:
    // its vote for the last round can still be on its way here after the quorum
    // was reached without it. Closing both directions with that vote unread
    // resets the connection, and the reset discards the certificate this node
    // had just sent and the slow member had not yet read; that member then saw
    // every link break, found nothing left to wait for, and burnt through its
    // views at once (`a round ran out of views without a certificate`, in well
    // under a second).
    stop.store(true, Ordering::SeqCst);
    for connection in writers.values() {
        let _ = connection.finish_sending();
    }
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
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
    // One slot for the next round's proposal, when it arrives before this
    // round's certificate (see the follower branch below).
    let mut held: Option<Envelope> = None;
    let rounds = 1 + plan.transfers;
    // The per-round view cap: FOUR full leader rotations, not one. A deadline
    // miss is not evidence of a silent leader -- on a saturated machine an
    // honest view expires exactly the same way -- so one rotation (n views)
    // lets load alone turn the liveness bound into a different verdict, which
    // this file's history records happening in CI (the silent-leader test in
    // `tests/wire.rs` carries the measurement). Four rotations keep the round
    // terminating (the run's own bound behind it catches a node that never
    // reports at all) while leaving room for transient expiry.
    let view_cap = view_cap_of(n);

    for round in 0..rounds {
        // A catch-up (see `catch_up`) can carry this node past rounds: a round
        // whose height it already holds has nothing left to do and, as its
        // leader, nothing left to propose.
        if round_is_already_held(head.height, round as u64) {
            continue;
        }
        let mut view = 0usize;
        let batch = batch_for(round);
        loop {
            if view >= view_cap {
                return Err(WireError::Protocol(
                    "a round ran out of views without a certificate",
                ));
            }
            let leader = (round + view) % n;
            let mut started = Instant::now();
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
                            if envelope.body.round != round as u64 {
                                continue;
                            }
                            verify_from(&envelope, &members[peer])?;
                            // A voter that already moved to a later view still
                            // names the same block (the recipe is a function of
                            // the height), so adopt its view and count it.
                            view = adopt_view(view, envelope.body.view);
                            let Payload::BlockVote { block, height } = &envelope.body.payload
                            else {
                                continue;
                            };
                            if !vote_names_block(
                                *block,
                                *height,
                                digest,
                                block_height(&store, digest),
                            ) {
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
                            writers.remove(&peer);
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
                // A block for the NEXT round can arrive before THIS round's
                // certificate: the two travel on different leaders' links, so
                // their order is not guaranteed. Dropping it would cost more
                // than a view change - the later views of this round belong to
                // leaders that have already moved on, so the node would sit
                // out every view and exhaust the rotation while the others
                // finish the round without it (measured: `a round ran out of
                // views without a certificate` in one join run of eight). Hold
                // it instead, and feed it in when the round arrives.
                if let Some(envelope) = held.take() {
                    if held_block_is_current(envelope.body.round, round as u64) {
                        let peer = sender_index(members, &envelope)?;
                        let action = handle_as_follower(
                            peer,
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
                            rounds as u64,
                        )?;
                        done = matches!(action, Reaction::RoundDone);
                    } else if held_block_is_ahead(envelope.body.round, round as u64) {
                        // A block for a round this node has yet to reach
                        // cannot be used now (its parent is not the head this
                        // node holds): it stays held. One for a round already
                        // behind - a certificate carried the node past it -
                        // is dropped here, so the single slot is free again.
                        held = Some(envelope);
                    }
                }
                while !done {
                    let Some(remaining) = remaining_of(started, deadline) else {
                        break;
                    };
                    // The view can move under this loop: a block from the
                    // leader of a later view of this round carries the node
                    // there (see `leads_a_later_view`). The leader it listens
                    // to is then that view's, and the view gets its own whole
                    // deadline - the old view's clock was about to run out,
                    // and the certificate for the vote just cast would arrive
                    // after it and be dropped as another leader's.
                    let entered = view;
                    let leader = (round + view) % n;
                    let message = inbound.recv_timeout(remaining);
                    let action = match message {
                        Ok(Inbound::Envelope(peer, envelope)) => {
                            if envelope.body.round == round as u64 + 1
                                && matches!(envelope.body.payload, Payload::Block { .. })
                            {
                                if held.is_none() {
                                    held = Some(envelope);
                                }
                                Reaction::Idle
                            } else {
                                handle_as_follower(
                                    peer,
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
                                    rounds as u64,
                                )?
                            }
                        }
                        Ok(Inbound::Broken(_)) => Reaction::Idle,
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => break,
                    };
                    started = clock_of(started, Instant::now(), entered, view);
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
    rounds: u64,
) -> Result<Reaction, WireError> {
    // A certificate for a height beyond this node's next one carries it
    // forward, whoever sent it and whatever view it names: a member can fall
    // behind (a deadline miss under load costs a view, and missing two rounds
    // used to cost the whole run), and every round's batch is a pure function
    // of its height, so the missed rounds are rebuilt locally and MUST
    // reproduce the certificate's block - `catch_up` refuses anything else.
    if let Payload::Certificate {
        block,
        height,
        votes,
    } = &envelope.body.payload
    {
        // The plan is bounded, so a certificate past its last round is
        // nonsense: this also bounds the rebuild below, which would otherwise
        // be linear in a height somebody else chose.
        if *height > rounds {
            return Err(WireError::Protocol(
                "a certificate is past the plan's last round",
            ));
        }
        // A certificate above this node's head is judged on the signatures it
        // carries, so it is taken from WHOEVER sends it, in whatever round and
        // view this node happens to be: the leader, round and view filters
        // below are for blocks and votes, whose meaning depends on them. A
        // slow member is still in an early round when the pack finishes the
        // last one; filtering the last certificate by this node's own leader
        // dropped it, and with its peers done and their links closed the node
        // had nothing left to wait for (measured 2026-12-31, 32 saturated
        // lanes: `a round ran out of views without a certificate` in 10 of
        // 1920 join runs; 8 of 10 traced runs were member 3, in round 0 with
        // head 2 after a catch-up, dropping `CERT h3` from member 2).
        //
        // One exception: a node that voted for ANOTHER block at this very
        // height in this view does not join a certificate for a block it did
        // not vote for.
        let voted_another = voted.as_ref().is_some_and(|(digest, _)| digest != block);
        let declined = *height == head.height + 1 && voted_another;
        if *height > head.height && !declined {
            verify_from(envelope, &members[peer])?;
            // The signatures first: nothing of this node moves for a
            // certificate that is below the quorum or carries a foreign vote.
            let voters = certificate_voters(members, *block, *height, votes)?;
            if voters.len() < quorum {
                return Err(WireError::Protocol("a certificate is below the quorum"));
            }
            // The block this node applied when it voted is used as it is; any
            // other is rebuilt from the height recipe, and `catch_up` refuses
            // a head it cannot reproduce.
            let applied = *height == head.height + 1 && pending.contains_key(block);
            if !applied {
                catch_up(index, members, store, head, pending, *block, *height)?;
            }
            for voter in voters {
                store
                    .record_vote(voter, *block)
                    .map_err(|_| WireError::Protocol("a member voted twice at one height"))?;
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
            return Ok(Reaction::RoundDone);
        }
    }
    // The leader this node listens to is its current view's - or, for a block
    // of this round, the leader of a LATER view when that leader is the one
    // who sent it. Every node times its views on its own clock, so the next
    // leader's block can arrive a moment before this node's deadline moves it
    // on; dropping it there cost a whole deadline, because the node then sat
    // out the view waiting for a block that had already come (measured:
    // 3 silent-leader runs of 30 took two deadlines instead of one).
    let leader = if peer == leader {
        leader
    } else if envelope.body.round == round
        && matches!(envelope.body.payload, Payload::Block { .. })
        && leads_a_later_view(peer, round, envelope.body.view, *view, members.len())
    {
        peer
    } else {
        return Ok(Reaction::Idle);
    };
    if envelope.body.round < round {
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
            if *height <= head.height {
                // This node is AHEAD of the sender: the block names a height it
                // has already applied. That is not a fault - the sender is
                // behind, and a certificate will carry it forward.
                return Ok(Reaction::Idle);
            }
            if *height > head.height + 1 {
                // This node is BEHIND: a block it cannot attach is not an error
                // either (the pack is ahead, and the next certificate this node
                // sees carries it forward). Only a block at the very next
                // height must extend this node's head.
                return Ok(Reaction::Idle);
            }
            if *parent != head.digest {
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
        Payload::Certificate { height, .. } => {
            if *height <= head.height {
                // A message for a block this node already committed: done.
                return Ok(Reaction::RoundDone);
            }
            // Above the head, a certificate was taken at the top of this
            // function - unless this node declined it, having voted for
            // another block at this height.
            Ok(Reaction::Idle)
        }
        Payload::Propose { .. } | Payload::Vote { .. } | Payload::BlockVote { .. } => {
            Ok(Reaction::Idle)
        }
    }
}

/// The members whose signed votes a certificate carries for `block` at
/// `height`.
///
/// Every vote must come from a member, verify under that member's key, name
/// the round that certified the height, and name this block at this height: a
/// certificate carrying anything else is refused whole, not counted without
/// it. Nothing is recorded here, so a caller can judge the quorum before any
/// of its own state moves.
fn certificate_voters(
    members: &[Member],
    block: Hash32,
    height: u64,
    votes: &[Envelope],
) -> Result<BTreeSet<usize>, WireError> {
    let mut voters: BTreeSet<usize> = BTreeSet::new();
    for vote in votes {
        let Some(from) = members
            .iter()
            .position(|member| member.envelope_id == vote.body.sender)
        else {
            return Err(WireError::Protocol("a certificate vote is not a member"));
        };
        verify_from(vote, &members[from])?;
        // A certificate's votes name the round that certified this height;
        // the correspondence is what makes a catch-up certificate (a round
        // behind this node's) checkable.
        if vote.body.round.checked_add(1) != Some(height) {
            return Err(WireError::Protocol("a certificate carried a stale vote"));
        }
        let Payload::BlockVote {
            block: voted_block,
            height: voted_height,
        } = &vote.body.payload
        else {
            return Err(WireError::Protocol("a certificate carried a non-vote"));
        };
        if *voted_block != block || *voted_height != height {
            return Err(WireError::Protocol(
                "a certificate vote names another block",
            ));
        }
        voters.insert(from);
    }
    Ok(voters)
}

/// Rebuild the rounds this node missed, up to and including `height` - the
/// block the certificate names, so that the digest it carries is checked
/// against a chain this node built itself.
///
/// Every round's batch is a pure function of its height and the world
/// (`batch_for`), so a member that fell behind reapplies the missed rounds
/// itself and **requires** the result to reproduce the certificate's block
/// digest and height. A head it cannot rebuild is a protocol fault, never
/// silently accepted: the node adopts a chain only when the chain it rebuilt
/// is the chain a quorum signed.
fn catch_up(
    index: usize,
    members: &[Member],
    store: &mut ChainStore,
    head: &mut Head,
    pending: &mut BTreeMap<Hash32, State>,
    block: Hash32,
    height: u64,
) -> Result<(), WireError> {
    while head.height < height {
        let round = head.height as usize;
        let batch = batch_for(round);
        let state = apply_batch(&head.state, &batch).map_err(|code| {
            WireError::Net(NetError::BatchRejected {
                node: members[index].envelope_id,
                code,
            })
        })?;
        let rebuilt = Block::new(head.digest, state.commitment(), head.height + 1);
        let digest = store.insert_block(rebuilt);
        store
            .record_vote(index, digest)
            .map_err(|_| WireError::Protocol("a caught-up round could not be voted"))?;
        pending.insert(digest, state.clone());
        head.height = rebuilt.height;
        head.digest = digest;
        head.state = state;
    }
    if head.digest != block || head.height != height {
        return Err(WireError::Protocol(
            "a certificate names a head this node cannot rebuild",
        ));
    }
    Ok(())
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

/// Adopt a peer's view when it is **later** than the view being run.
///
/// A vote or a block that names a later view than this node's is evidence that
/// the sender has already moved on: this node follows, because the view is
/// pacing and nothing agreed depends on it. An equal or earlier view changes
/// nothing - the earlier case is refused by the caller before this is reached,
/// and the equal case is the common one.
fn adopt_view(current: usize, incoming: u64) -> usize {
    if incoming > current as u64 {
        incoming as usize
    } else {
        current
    }
}

/// The views one round may use before it is refused: four leader rotations.
fn view_cap_of(members: usize) -> usize {
    members.saturating_mul(4)
}

/// The instant a view's deadline is counted from: the one it was entered at,
/// or `now` when a message has just carried the node to another view, which
/// then has its own whole deadline.
fn clock_of(started: Instant, now: Instant, entered: usize, view: usize) -> Instant {
    if view == entered {
        started
    } else {
        now
    }
}

/// Whether `peer` is the leader of a view of this round that is **later** than
/// the view being run and still inside the round's view cap.
///
/// The leader of a view is a function of the round and the view alone
/// (`(round + view) % members`), so a follower can check the claim without
/// trusting the sender: a member that names a later view it does not lead is
/// not followed, and neither is a view past the cap, which would end the
/// round for this node instead of advancing it.
fn leads_a_later_view(
    peer: usize,
    round: u64,
    incoming: u64,
    current: usize,
    members: usize,
) -> bool {
    if members == 0 || incoming <= current as u64 || incoming >= view_cap_of(members) as u64 {
        return false;
    }
    match round.checked_add(incoming) {
        Some(turn) => turn % members as u64 == peer as u64,
        None => false,
    }
}

/// Whether the block held for the next round is the block of the round now
/// being processed.
///
/// The two links carry their messages independently, so a block for the NEXT
/// round can land before this round's certificate; it is held rather than
/// dropped (see the follower branch), and it is fed in exactly when its round
/// comes up. Equality is that moment. Held any longer the node sits out the
/// round the block belongs to - the later views of a round belong to leaders
/// that have already moved on, so it would exhaust its rotation while the
/// others finish the round without it (the failure the hold was added for:
/// `a round ran out of views without a certificate`, measured in one join run
/// of eight before the hold existed). Fed any earlier - in the round before
/// the one it names - it would be applied against a parent this node has not
/// certified yet.
fn held_block_is_current(held_round: u64, round: u64) -> bool {
    held_round == round
}

/// Whether the held block is for a round this node has yet to reach.
///
/// A certificate can carry a node past rounds (see `catch_up`), and the block
/// it was holding for one of them is then of no use: the height it proposes is
/// already certified. Putting it back would keep the hold's ONE slot occupied
/// for the rest of the run, and the next block that arrives before its round's
/// certificate would be dropped instead of held - the loss the hold exists to
/// prevent. Seen 2026-12-31 in the trace of a join run: a member caught up from
/// height 0 to 2 while holding round 1's block, and still held it when it
/// reached round 2. That plan had three rounds, so nothing came of it there.
fn held_block_is_ahead(held_round: u64, round: u64) -> bool {
    held_round > round
}

/// Whether this node already holds the height `round` produces.
///
/// Round `r` certifies height `r + 1`, so a node enters round `r` with its head
/// at height `r`. A head above that means a certificate carried the node past
/// the round (see `catch_up`): the round is skipped, and as its leader the node
/// proposes nothing. A head AT `r` is the ordinary case and must run the round.
fn round_is_already_held(head_height: u64, round: u64) -> bool {
    head_height > round
}

/// True when a vote names the block the collector is certifying - **both** the
/// digest and the height.
///
/// A vote that names another block, or another height, is not a vote for this
/// one: counting it would let a quorum form out of votes that were never cast
/// for the block being certified.
fn vote_names_block(voted_block: Hash32, voted_height: u64, digest: Hash32, height: u64) -> bool {
    voted_block == digest && voted_height == height
}

/// The member index an envelope came from, by the envelope id it names.
///
/// A held block is re-processed later, so the sender cannot be taken from the
/// connection it arrived on; it must be resolved from the fixed set, and an
/// envelope that names nobody in that set is refused rather than attributed to
/// whoever happens to sit at some index.
fn sender_index(members: &[Member], envelope: &Envelope) -> Result<usize, WireError> {
    members
        .iter()
        .position(|member| member.envelope_id == envelope.body.sender)
        .ok_or(WireError::Protocol("a held block is not from a member"))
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
            WireError::Handshake(HandshakeError::Link(LinkError::Closed)),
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
    fn a_later_view_is_adopted_and_others_are_not() {
        assert_eq!(adopt_view(1, 2), 2, "a later view advances this node");
        assert_eq!(adopt_view(2, 2), 2, "the current view stays");
        assert_eq!(adopt_view(2, 1), 2, "an earlier view never rolls back");
    }

    #[test]
    fn the_view_cap_is_four_rotations() {
        assert_eq!(view_cap_of(4), 16);
        assert_eq!(view_cap_of(7), 28);
        assert_eq!(view_cap_of(usize::MAX), usize::MAX, "it saturates");
    }

    #[test]
    fn a_view_keeps_its_clock_and_a_new_view_starts_its_own() {
        let started = Instant::now();
        let now = started + Duration::from_secs(9);
        assert_eq!(clock_of(started, now, 2, 2), started, "the same view");
        assert_eq!(clock_of(started, now, 2, 3), now, "a view just entered");
    }

    #[test]
    fn only_the_leader_of_a_later_view_inside_the_cap_is_followed() {
        // Four members, round 0: view v is led by member v % 4.
        assert!(leads_a_later_view(1, 0, 1, 0, 4), "the next view's leader");
        assert!(leads_a_later_view(3, 0, 3, 1, 4), "a view further on");
        assert!(
            leads_a_later_view(1, 2, 3, 0, 4),
            "the round shifts the turn"
        );
        assert!(
            leads_a_later_view(3, 0, 15, 0, 4),
            "the last view of the cap"
        );

        assert!(!leads_a_later_view(2, 0, 1, 0, 4), "not that view's leader");
        assert!(
            !leads_a_later_view(1, 0, 1, 1, 4),
            "the current view is not later"
        );
        assert!(!leads_a_later_view(1, 0, 1, 2, 4), "an earlier view");
        assert!(
            !leads_a_later_view(0, 0, 16, 0, 4),
            "the cap itself is outside"
        );
        assert!(!leads_a_later_view(1, 0, 17, 0, 4), "past the cap");
        assert!(!leads_a_later_view(0, 0, 1, 0, 0), "no members, no leader");
        assert!(
            !leads_a_later_view(0, u64::MAX, 1, 0, 4),
            "a round that overflows names no leader"
        );
    }

    /// A block from the leader of a LATER view of this round is taken while
    /// this node is still in the view before it: the node moves to that view
    /// and votes. The same block from a member that does not lead the view it
    /// names is ignored, and so is a certificate that claims a later view.
    #[test]
    fn a_follower_takes_the_block_of_the_next_views_leader() {
        let (members, mut store, mut head) = genesis_world();
        let batch = batch_for(0);
        let parent = head.digest;
        let block_from = |sender: usize, view: u64| {
            Envelope::sign(
                EnvelopeBody {
                    sender: members[sender].envelope_id,
                    round: 0,
                    view,
                    payload: Payload::Block {
                        parent,
                        height: 1,
                        batch: batch.clone(),
                    },
                },
                &members[sender].device(),
            )
        };
        let mut pending = BTreeMap::new();
        let mut committed = Vec::new();
        let mut writers = BTreeMap::new();

        // Member 2 names view 1, which member 1 leads: not followed.
        let stranger = block_from(2, 1);
        let mut view = 0usize;
        let mut voted = None;
        let outcome = handle_as_follower(
            2,
            &stranger,
            0,
            0,
            &mut view,
            3,
            &members,
            &mut store,
            &mut head,
            &mut pending,
            &mut committed,
            &mut writers,
            3,
            &mut voted,
            1,
        );
        assert!(matches!(outcome, Ok(Reaction::Idle)), "{outcome:?}");
        assert_eq!(view, 0, "a member that does not lead the view moves nobody");
        assert!(voted.is_none(), "and gets no vote");

        // Member 1 leads view 1 of round 0: this node, still in view 0 with
        // the silent member 0 as its leader, follows and votes.
        let next = block_from(1, 1);
        let outcome = handle_as_follower(
            1,
            &next,
            0,
            0,
            &mut view,
            3,
            &members,
            &mut store,
            &mut head,
            &mut pending,
            &mut committed,
            &mut writers,
            3,
            &mut voted,
            1,
        );
        assert!(matches!(outcome, Ok(Reaction::Idle)), "{outcome:?}");
        assert_eq!(view, 1, "the next view's leader carries the node there");
        let held = voted.expect("the block of the next view's leader was voted for");
        assert_eq!(held.1, 1);
    }

    #[test]
    fn a_vote_names_the_block_only_when_both_fields_match() {
        let digest = Hash32::from_bytes([7; 32]);
        let other = Hash32::from_bytes([8; 32]);
        assert!(vote_names_block(digest, 3, digest, 3));
        assert!(!vote_names_block(other, 3, digest, 3), "another block");
        assert!(!vote_names_block(digest, 4, digest, 3), "another height");
        assert!(!vote_names_block(other, 4, digest, 3), "neither field");
    }

    /// A follower takes a later view (and processes the message that carries
    /// it) and never rolls back to an earlier one.
    #[test]
    fn a_follower_follows_a_later_view_and_ignores_an_earlier_one() {
        let (members, mut store, mut head) = genesis_world();
        let batch = batch_for(0);
        let parent = head.digest;
        let block_envelope = |view: u64, parent: Hash32| {
            Envelope::sign(
                EnvelopeBody {
                    sender: members[0].envelope_id,
                    round: 0,
                    view,
                    payload: Payload::Block {
                        parent,
                        height: 1,
                        batch: batch.clone(),
                    },
                },
                &members[0].device(),
            )
        };

        // A message from a later view is taken: the view moves forward and the
        // block it carries is voted for.
        let later = block_envelope(1, parent);
        let mut view = 0usize;
        let mut pending = BTreeMap::new();
        let mut committed = Vec::new();
        let mut writers = BTreeMap::new();
        let mut voted = None;
        let outcome = handle_as_follower(
            0,
            &later,
            0,
            0,
            &mut view,
            1,
            &members,
            &mut store,
            &mut head,
            &mut pending,
            &mut committed,
            &mut writers,
            3,
            &mut voted,
            1,
        );
        assert!(matches!(outcome, Ok(Reaction::Idle)), "{outcome:?}");
        assert_eq!(view, 1, "the later view was adopted");
        let held = voted.expect("the block from the later view was voted for");
        assert_eq!(held.1, 1);

        // A message from an earlier view changes nothing at all.
        let earlier = block_envelope(0, parent);
        let mut view = 3usize;
        let mut voted = None;
        let outcome = handle_as_follower(
            0,
            &earlier,
            0,
            0,
            &mut view,
            1,
            &members,
            &mut store,
            &mut head,
            &mut pending,
            &mut committed,
            &mut writers,
            3,
            &mut voted,
            1,
        );
        assert!(matches!(outcome, Ok(Reaction::Idle)), "{outcome:?}");
        assert_eq!(view, 3, "an earlier view must not roll the node back");
        assert!(voted.is_none(), "no vote from an earlier view");
    }

    /// The world four members share, with a certified genesis.
    fn genesis_world() -> (Vec<Member>, ChainStore, Head) {
        let members: Vec<Member> = (0..4).map(|i| member(7, i)).collect();
        let mut store = ChainStore::new(ValidatorSet::new(4).expect("four validators"));
        let genesis = store.insert_block(Block::new(Hash32::ZERO, Hash32::ZERO, 0));
        for voter in 0..4 {
            store.record_vote(voter, genesis).expect("a genesis vote");
        }
        store.certify(genesis).expect("the genesis certifies");
        let state = initial_state(world_domain(), members.len() + 2);
        let head = Head {
            digest: genesis,
            height: 0,
            state,
        };
        (members, store, head)
    }

    /// A follower refuses a block that does not extend its own head - whether
    /// the parent is wrong, the height is wrong, or both.
    #[test]
    fn a_block_that_does_not_extend_the_head_is_refused() {
        let (members, mut store, mut head) = genesis_world();
        let batch = batch_for(0);
        let cases = [
            (
                Hash32::ZERO,
                1u64,
                true,
                "the next height with the wrong parent",
            ),
            (head.digest, 2, false, "a height beyond this node's next"),
            (Hash32::ZERO, 2, false, "beyond this node's next and wrong"),
            (Hash32::ZERO, 0, false, "a height this node already holds"),
        ];
        for (parent, height, refused, what) in cases {
            let body = EnvelopeBody {
                sender: members[0].envelope_id,
                round: 0,
                view: 0,
                payload: Payload::Block {
                    parent,
                    height,
                    batch: batch.clone(),
                },
            };
            let envelope = Envelope::sign(body, &members[0].device());
            let mut view = 0usize;
            let mut pending = BTreeMap::new();
            let mut committed = Vec::new();
            let mut writers = BTreeMap::new();
            let mut voted = None;
            let outcome = handle_as_follower(
                0,
                &envelope,
                0,
                0,
                &mut view,
                1,
                &members,
                &mut store,
                &mut head,
                &mut pending,
                &mut committed,
                &mut writers,
                3,
                &mut voted,
                1,
            );
            if refused {
                // At the very next height, a block that does not extend this
                // node's head is a fault: an equivocation, or one it cannot
                // verify.
                assert!(
                    matches!(outcome, Err(WireError::Protocol(_))),
                    "{what} was accepted"
                );
            } else {
                // At any other height the node is ahead (stale) or behind (the
                // pack is ahead, and the next certificate carries it forward).
                // Refusing either would let one lagging member end the run.
                assert!(
                    matches!(outcome, Ok(Reaction::Idle)),
                    "{what} was not ignored"
                );
            }
            assert!(voted.is_none(), "{what} produced a vote");
        }
    }

    /// A member that fell behind rebuilds the missed rounds from the height
    /// recipe, and the head it reaches is the chain a quorum certified - or the
    /// rebuild refuses. This is what keeps a deadline miss under load from
    /// costing more than a view.
    #[test]
    fn a_lagging_member_rebuilds_the_missed_rounds_or_refuses_a_foreign_head() {
        let (members, mut store, mut head) = genesis_world();
        let mut pending = BTreeMap::new();
        // The chain the pack holds after three rounds, built here independently
        // of `catch_up`.
        let mut state = head.state.clone();
        let mut digest = head.digest;
        for round in 0..3usize {
            state = apply_batch(&state, &batch_for(round)).expect("the recipe applies");
            digest = Block::new(digest, state.commitment(), round as u64 + 1).digest();
        }
        catch_up(1, &members, &mut store, &mut head, &mut pending, digest, 3)
            .expect("the rebuild reaches the certified head");
        assert_eq!(head.height, 3);
        assert_eq!(head.digest, digest);
        assert_eq!(head.state.commitment(), state.commitment());

        // A certificate naming a head this node cannot rebuild is refused.
        let (members, mut store, mut head) = genesis_world();
        let mut pending = BTreeMap::new();
        assert!(matches!(
            catch_up(
                1,
                &members,
                &mut store,
                &mut head,
                &mut pending,
                Hash32::ZERO,
                3
            ),
            Err(WireError::Protocol(
                "a certificate names a head this node cannot rebuild"
            ))
        ));
    }

    /// An equivocating proposal - a block at a height this node already voted
    /// at, with a different payload - gets no second vote.
    #[test]
    fn a_block_at_a_voted_height_with_another_payload_gets_no_vote() {
        let (members, mut store, mut head) = genesis_world();
        let first_batch = batch_for(0);
        let candidate = apply_batch(&head.state, &first_batch).expect("the first batch applies");
        let first = Block::new(head.digest, candidate.commitment(), 1);
        let held = store.insert_block(first);

        // A second, equally valid batch at the same height (the same issue to
        // a different identity), so the proposal applies and only the payload
        // differs - which is exactly what an equivocating leader produces.
        let mut other_batch = batch_for(0);
        if let TxBody::Issue { to, .. } = &mut other_batch[0].body {
            *to = entity(2);
        }
        let body = EnvelopeBody {
            sender: members[0].envelope_id,
            round: 0,
            view: 0,
            payload: Payload::Block {
                parent: head.digest,
                height: 1,
                batch: other_batch,
            },
        };
        let envelope = Envelope::sign(body, &members[0].device());
        let mut view = 0usize;
        let mut pending = BTreeMap::new();
        let mut committed = Vec::new();
        let mut writers = BTreeMap::new();
        let mut voted = Some((held, 1u64));
        let outcome = handle_as_follower(
            0,
            &envelope,
            0,
            0,
            &mut view,
            1,
            &members,
            &mut store,
            &mut head,
            &mut pending,
            &mut committed,
            &mut writers,
            3,
            &mut voted,
            1,
        );
        assert!(
            matches!(outcome, Ok(Reaction::Idle)),
            "the equivocating block was not ignored: {outcome:?}"
        );
        assert_eq!(voted, Some((held, 1)), "the held vote must not move");
    }

    /// The member list a caller supplies must match the plan: one member per
    /// slot, all distinct. (`run_member_refuses_a_mismatched_plan` passes for a
    /// different reason - the index check - so this pins the validation itself.)
    #[test]
    fn a_member_list_that_does_not_match_the_plan_is_refused() {
        let plan = WirePlan::honest(7, 4, 0, 100);
        let members: Vec<Member> = (0..4).map(|index| member(7, index)).collect();
        assert!(
            validate_members(&plan, &members).is_ok(),
            "four derived members are the plan"
        );
        let short: Vec<Member> = members[..3].to_vec();
        let mut long = members.clone();
        long.push(member(9, 0));
        let mut twice = members.clone();
        twice[3] = members[2].clone();
        for (list, what) in [
            (short, "too few"),
            (long, "too many"),
            (twice, "a duplicate"),
        ] {
            assert!(
                matches!(validate_members(&plan, &list), Err(WireError::Protocol(_))),
                "{what} was accepted"
            );
        }
    }

    /// A held block is attributed to the member that actually signed it, and an
    /// envelope from outside the set is refused - never given somebody else's
    /// index.
    #[test]
    fn an_envelopes_sender_resolves_to_its_own_member_index() {
        let (members, _store, head) = genesis_world();
        for (index, member) in members.iter().enumerate() {
            let envelope = Envelope::sign(
                EnvelopeBody {
                    sender: member.envelope_id,
                    round: 1,
                    view: 0,
                    payload: Payload::BlockVote {
                        block: head.digest,
                        height: 1,
                    },
                },
                &member.device(),
            );
            assert_eq!(
                sender_index(&members, &envelope).expect("a member"),
                index,
                "member {index}'s envelope resolved to another index"
            );
        }
        let stranger = member(9, 7);
        let envelope = Envelope::sign(
            EnvelopeBody {
                sender: stranger.envelope_id,
                round: 1,
                view: 0,
                payload: Payload::BlockVote {
                    block: head.digest,
                    height: 1,
                },
            },
            &stranger.device(),
        );
        assert!(matches!(
            sender_index(&members, &envelope),
            Err(WireError::Protocol("a held block is not from a member"))
        ));
    }

    /// A held block is replayed in the round it names and in no other.
    ///
    /// Equality is the round the block belongs to, and that is the whole
    /// decision: a block naming a LATER round is still ahead of this node's
    /// head, one naming an EARLIER round was already applied, and re-holding
    /// the equal one costs the round it belongs to - the failure the hold
    /// exists to prevent.
    #[test]
    fn a_held_block_is_replayed_in_the_round_it_names() {
        assert!(
            held_block_is_current(3, 3),
            "its own round replays the block"
        );
        assert!(!held_block_is_current(4, 3), "a later round stays held");
        assert!(
            !held_block_is_current(2, 3),
            "an earlier round is not replayed"
        );
    }

    /// A held block that is not for this round stays held only while its round
    /// is still to come: one for a round already behind frees the slot.
    #[test]
    fn a_held_block_for_a_round_already_behind_frees_the_slot() {
        assert!(held_block_is_ahead(4, 3), "a later round stays held");
        assert!(!held_block_is_ahead(2, 3), "an earlier round is dropped");
        assert!(
            !held_block_is_ahead(3, 3),
            "its own round is replayed, not kept for later"
        );
    }

    /// A round is skipped only when the node's head is already above the
    /// height the round starts from: at that height the round must run.
    #[test]
    fn a_round_whose_height_is_already_held_is_skipped() {
        assert!(
            round_is_already_held(3, 2),
            "a head past the round skips it"
        );
        assert!(
            !round_is_already_held(2, 2),
            "a head at the round's starting height runs it"
        );
        assert!(
            !round_is_already_held(1, 2),
            "a head behind the round is not a reason to skip it"
        );
    }

    /// A certificate naming a height BEYOND this node's next one carries it
    /// forward: the node rebuilds the missed rounds itself and adopts the head
    /// the quorum certified. Without that path a member that fell behind would
    /// be stuck (the later views of its round belong to leaders that have moved
    /// on), which is exactly what the catch-up exists to prevent.
    #[test]
    fn a_node_behind_a_certificate_catches_up_to_the_certified_head() {
        let (members, mut store, mut head) = genesis_world();
        // The chain the pack holds after three rounds, built here.
        let mut state = head.state.clone();
        let mut digest = head.digest;
        for round in 0..3usize {
            state = apply_batch(&state, &batch_for(round)).expect("the recipe applies");
            digest = Block::new(digest, state.commitment(), round as u64 + 1).digest();
        }
        // A quorum's votes for that height, and the certificate carrying them.
        let vote = |signer: usize| {
            Envelope::sign(
                EnvelopeBody {
                    sender: members[signer].envelope_id,
                    round: 2,
                    view: 0,
                    payload: Payload::BlockVote {
                        block: digest,
                        height: 3,
                    },
                },
                &members[signer].device(),
            )
        };
        let certificate = Envelope::sign(
            EnvelopeBody {
                sender: members[0].envelope_id,
                round: 2,
                view: 0,
                payload: Payload::Certificate {
                    block: digest,
                    height: 3,
                    votes: vec![vote(1), vote(2), vote(3)],
                },
            },
            &members[0].device(),
        );
        let mut view = 0usize;
        let mut pending = BTreeMap::new();
        let mut committed = Vec::new();
        let mut writers = BTreeMap::new();
        let mut voted = None;
        let outcome = handle_as_follower(
            0,
            &certificate,
            0,
            0,
            &mut view,
            1,
            &members,
            &mut store,
            &mut head,
            &mut pending,
            &mut committed,
            &mut writers,
            3,
            &mut voted,
            3,
        )
        .expect("the catch-up certificate is processed");
        assert!(matches!(outcome, Reaction::RoundDone), "{outcome:?}");
        assert_eq!(head.height, 3, "the node caught up to the certified height");
        assert_eq!(head.digest, digest, "and to the certified block");
        assert_eq!(head.state.commitment(), state.commitment());
    }

    /// A certificate for this node's very NEXT height, when the block itself
    /// never reached it, carries the node forward too: it rebuilds the block
    /// from the recipe and the certificate is judged on its signatures. A node
    /// that voted for another block in this view still ignores it, and a
    /// certificate below the quorum is still refused.
    #[test]
    fn a_certificate_for_the_next_height_carries_a_member_that_missed_the_block() {
        let (members, mut store, mut head) = genesis_world();
        let genesis = head.digest;
        let state = apply_batch(&head.state, &batch_for(0)).expect("the recipe applies");
        let digest = Block::new(head.digest, state.commitment(), 1).digest();
        let vote = |signer: usize| {
            Envelope::sign(
                EnvelopeBody {
                    sender: members[signer].envelope_id,
                    round: 0,
                    view: 0,
                    payload: Payload::BlockVote {
                        block: digest,
                        height: 1,
                    },
                },
                &members[signer].device(),
            )
        };
        let certificate = |votes: Vec<Envelope>| {
            Envelope::sign(
                EnvelopeBody {
                    sender: members[0].envelope_id,
                    round: 0,
                    view: 0,
                    payload: Payload::Certificate {
                        block: digest,
                        height: 1,
                        votes,
                    },
                },
                &members[0].device(),
            )
        };
        let drive = |envelope: &Envelope,
                     store: &mut ChainStore,
                     head: &mut Head,
                     voted: &mut Option<(Hash32, u64)>| {
            let mut view = 0usize;
            let mut pending = BTreeMap::new();
            let mut committed = Vec::new();
            let mut writers = BTreeMap::new();
            handle_as_follower(
                0,
                envelope,
                0,
                0,
                &mut view,
                3,
                &members,
                store,
                head,
                &mut pending,
                &mut committed,
                &mut writers,
                3,
                voted,
                1,
            )
        };
        let quorum = certificate(vec![vote(0), vote(1), vote(2)]);

        // A node that voted for another block in this view does not join.
        let mut voted = Some((Hash32::from_bytes([9; 32]), 1u64));
        let outcome = drive(&quorum, &mut store, &mut head, &mut voted);
        assert!(matches!(outcome, Ok(Reaction::Idle)), "{outcome:?}");
        assert_eq!(head.digest, genesis, "its head does not move");
        assert_eq!(head.height, 0);

        // A node that cast no vote is not excused the quorum.
        let (_, mut short_store, mut short_head) = genesis_world();
        let mut voted = None;
        let below = certificate(vec![vote(0), vote(1)]);
        let outcome = drive(&below, &mut short_store, &mut short_head, &mut voted);
        assert!(
            matches!(
                outcome,
                Err(WireError::Protocol("a certificate is below the quorum"))
            ),
            "a below-quorum certificate must be refused by name: {outcome:?}"
        );

        // A node that cast no vote, shown a quorum: the round is done and its
        // head is the certified block, with the state the recipe gives.
        let mut voted = None;
        let outcome = drive(&quorum, &mut store, &mut head, &mut voted);
        assert!(matches!(outcome, Ok(Reaction::RoundDone)), "{outcome:?}");
        assert_eq!(head.height, 1, "the node reached the certified height");
        assert_eq!(head.digest, digest, "and the certified block");
        assert_eq!(head.state.commitment(), state.commitment());

        // The same certificate again names a height the node now holds: the
        // round is done and nothing moves.
        let mut voted = None;
        let outcome = drive(&quorum, &mut store, &mut head, &mut voted);
        assert!(matches!(outcome, Ok(Reaction::RoundDone)), "{outcome:?}");
        assert_eq!(head.height, 1);
        assert_eq!(head.digest, digest);
    }

    /// A certificate is taken from whoever sends it, whatever round this node
    /// is in: it is judged on its signatures, not on its sender. The measured
    /// case is a slow member still in round 0, listening to member 0, while
    /// members 1 and 2 certify the next two heights - the second of those
    /// certificates is one height above the head the first one gave it.
    #[test]
    fn a_certificate_is_taken_from_any_member_in_any_round() {
        let (members, mut store, mut head) = genesis_world();
        // The chain the pack certifies, one digest per height.
        let mut state = head.state.clone();
        let mut digest = head.digest;
        let mut chain: Vec<Hash32> = Vec::new();
        for round in 0..3usize {
            state = apply_batch(&state, &batch_for(round)).expect("the recipe applies");
            digest = Block::new(digest, state.commitment(), round as u64 + 1).digest();
            chain.push(digest);
        }
        // A certificate for `block` at `height`, sent by `sender`, carrying the
        // votes of members 0, 1 and 2.
        let certificate = |sender: usize, block: Hash32, height: u64| {
            let votes = (0..3usize)
                .map(|signer| {
                    Envelope::sign(
                        EnvelopeBody {
                            sender: members[signer].envelope_id,
                            round: height - 1,
                            view: 0,
                            payload: Payload::BlockVote { block, height },
                        },
                        &members[signer].device(),
                    )
                })
                .collect();
            Envelope::sign(
                EnvelopeBody {
                    sender: members[sender].envelope_id,
                    round: height - 1,
                    view: 0,
                    payload: Payload::Certificate {
                        block,
                        height,
                        votes,
                    },
                },
                &members[sender].device(),
            )
        };
        // Member 3, in round 0 and view 0, whose leader is member 0.
        let receive = |peer: usize,
                       envelope: &Envelope,
                       store: &mut ChainStore,
                       head: &mut Head,
                       pending: &mut BTreeMap<Hash32, State>,
                       voted: &mut Option<(Hash32, u64)>| {
            let mut view = 0usize;
            let mut committed = Vec::new();
            let mut writers = BTreeMap::new();
            handle_as_follower(
                peer,
                envelope,
                0,
                0,
                &mut view,
                3,
                &members,
                store,
                head,
                pending,
                &mut committed,
                &mut writers,
                3,
                voted,
                3,
            )
        };

        // Member 1's certificate for height 2 carries the node past a round.
        let mut pending = BTreeMap::new();
        let mut voted = None;
        let second = certificate(1, chain[1], 2);
        let outcome = receive(1, &second, &mut store, &mut head, &mut pending, &mut voted);
        assert!(matches!(outcome, Ok(Reaction::RoundDone)), "{outcome:?}");
        assert_eq!((head.height, head.digest), (2, chain[1]));

        // Member 2's certificate for height 3 - the very next height, from a
        // member that does not lead this node's round - is taken as well.
        let third = certificate(2, chain[2], 3);
        let outcome = receive(2, &third, &mut store, &mut head, &mut pending, &mut voted);
        assert!(matches!(outcome, Ok(Reaction::RoundDone)), "{outcome:?}");
        assert_eq!((head.height, head.digest), (3, chain[2]));
        assert_eq!(head.state.commitment(), state.commitment());

        // A vote for another block at height 1 declines a certificate for
        // height 1 only: one that is two heights ahead still carries the node.
        let (_, mut store, mut head) = genesis_world();
        let mut pending = BTreeMap::new();
        let mut voted = Some((Hash32::from_bytes([9; 32]), 1u64));
        let outcome = receive(1, &second, &mut store, &mut head, &mut pending, &mut voted);
        assert!(matches!(outcome, Ok(Reaction::RoundDone)), "{outcome:?}");
        assert_eq!((head.height, head.digest), (2, chain[1]));

        // The block this node applied and voted for is certified as it is, not
        // rebuilt: its digest need not be the one the recipe gives.
        let (_, mut store, mut head) = genesis_world();
        let applied = Block::new(head.digest, Hash32::from_bytes([9; 32]), 1);
        let applied_digest = store.insert_block(applied);
        assert_ne!(applied_digest, chain[0], "not the recipe's block");
        let mut pending = BTreeMap::new();
        pending.insert(applied_digest, head.state.clone());
        store
            .record_vote(3, applied_digest)
            .expect("this node's own vote");
        let mut voted = Some((applied_digest, 1u64));
        let first = certificate(0, applied_digest, 1);
        let outcome = receive(0, &first, &mut store, &mut head, &mut pending, &mut voted);
        assert!(matches!(outcome, Ok(Reaction::RoundDone)), "{outcome:?}");
        assert_eq!((head.height, head.digest), (1, applied_digest));

        // A certificate from an EARLIER round, for a height this node already
        // holds, is a late message: it must not end the round the node is in
        // now, even when its sender is that round's leader. (Ending it would
        // leave the round without its own certificate.)
        let (_, mut store, mut head) = genesis_world();
        let mut pending = BTreeMap::new();
        let mut voted = None;
        let late = certificate(1, chain[0], 1);
        let outcome = receive(1, &late, &mut store, &mut head, &mut pending, &mut voted);
        assert!(matches!(outcome, Ok(Reaction::RoundDone)), "{outcome:?}");
        assert_eq!((head.height, head.digest), (1, chain[0]));
        // The node is now in round 1, which member 1 leads, and member 1's
        // round-0 certificate arrives a second time.
        let mut view = 0usize;
        let mut committed = Vec::new();
        let mut writers = BTreeMap::new();
        let outcome = handle_as_follower(
            1,
            &late,
            1,
            1,
            &mut view,
            3,
            &members,
            &mut store,
            &mut head,
            &mut pending,
            &mut committed,
            &mut writers,
            3,
            &mut voted,
            3,
        );
        assert!(matches!(outcome, Ok(Reaction::Idle)), "{outcome:?}");
        assert_eq!((head.height, head.digest), (1, chain[0]));
    }

    /// `run_member` refuses a plan it cannot serve before it dials anything.
    #[test]
    fn run_member_refuses_a_mismatched_plan() {
        let plan = WirePlan::honest(7, 4, 0, 50);
        let listener = Listener::bind("127.0.0.1:0").expect("bind");
        let short = vec!["127.0.0.1:1".to_owned()];
        assert!(matches!(
            run_member(&plan, 0, &short, listener),
            Err(WireError::Protocol(_))
        ));

        let full: Vec<String> = (0..4).map(|_| "127.0.0.1:1".to_owned()).collect();
        let listener = Listener::bind("127.0.0.1:0").expect("bind");
        assert!(matches!(
            run_member(&plan, 9, &full, listener),
            Err(WireError::Protocol(_))
        ));
    }

    /// A certificate is judged on the signatures it carries: exactly a quorum
    /// commits, one fewer is refused, and a vote naming another block is
    /// refused rather than counted.
    #[test]
    fn a_certificate_is_judged_on_its_signatures() {
        // The block every node voted for, and a second block nobody did.
        let (members, mut store, mut head) = genesis_world();
        let candidate = apply_batch(&head.state, &batch_for(0)).expect("the batch applies");
        let block = Block::new(head.digest, candidate.commitment(), 1);
        let digest = store.insert_block(block);
        let other = store.insert_block(Block::new(head.digest, Hash32::from_bytes([9; 32]), 1));

        // This node has applied the block and voted for it.
        let mut pending = BTreeMap::new();
        pending.insert(digest, candidate);
        store.record_vote(1, digest).expect("this node's own vote");

        let vote_for = |signer: usize, block: Hash32| {
            Envelope::sign(
                EnvelopeBody {
                    sender: members[signer].envelope_id,
                    round: 0,
                    view: 0,
                    payload: Payload::BlockVote { block, height: 1 },
                },
                &members[signer].device(),
            )
        };
        let certificate = |votes: Vec<Envelope>| {
            Envelope::sign(
                EnvelopeBody {
                    sender: members[0].envelope_id,
                    round: 0,
                    view: 0,
                    payload: Payload::Certificate {
                        block: digest,
                        height: 1,
                        votes,
                    },
                },
                &members[0].device(),
            )
        };
        let drive = |envelope: &Envelope,
                     store: &mut ChainStore,
                     head: &mut Head,
                     pending: &mut BTreeMap<Hash32, State>,
                     voted: &mut Option<(Hash32, u64)>| {
            let mut view = 0usize;
            let mut committed = Vec::new();
            let mut writers = BTreeMap::new();
            handle_as_follower(
                0,
                envelope,
                0,
                0,
                &mut view,
                1,
                &members,
                store,
                head,
                pending,
                &mut committed,
                &mut writers,
                3,
                voted,
                1,
            )
        };

        // One fewer than the quorum: refused, with the reason named.
        let mut voted = Some((digest, 1u64));
        let below = certificate(vec![vote_for(2, digest), vote_for(3, digest)]);
        let outcome = drive(&below, &mut store, &mut head, &mut pending, &mut voted);
        assert!(
            matches!(
                outcome,
                Err(WireError::Protocol("a certificate is below the quorum"))
            ),
            "a below-quorum certificate must be refused by name: {outcome:?}"
        );
        assert_eq!(head.digest, store.block(digest).expect("the block").parent);

        // A vote naming another block is refused, not counted.
        let mut store_without = store.clone();
        let mut head_without = Head {
            digest: head.digest,
            height: head.height,
            state: head.state.clone(),
        };
        let mut pending_without = pending.clone();
        let mut voted = Some((digest, 1u64));
        let mixed = certificate(vec![
            vote_for(2, digest),
            vote_for(3, digest),
            vote_for(0, other),
        ]);
        let outcome = drive(
            &mixed,
            &mut store_without,
            &mut head_without,
            &mut pending_without,
            &mut voted,
        );
        assert!(
            matches!(
                outcome,
                Err(WireError::Protocol(
                    "a certificate vote names another block"
                ))
            ),
            "a vote for another block must be refused by name: {outcome:?}"
        );

        // Exactly the quorum: committed, and the head moves.
        let mut voted = Some((digest, 1u64));
        let at_quorum = certificate(vec![
            vote_for(2, digest),
            vote_for(3, digest),
            vote_for(0, digest),
        ]);
        let outcome = drive(&at_quorum, &mut store, &mut head, &mut pending, &mut voted);
        assert!(
            matches!(outcome, Ok(Reaction::RoundDone)),
            "a quorum certificate must commit: {outcome:?}"
        );
        assert_eq!(head.digest, digest, "the head moved to the certified block");
        assert_eq!(head.height, 1);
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
