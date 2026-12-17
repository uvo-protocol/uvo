# GD-0023 - The wire exists: a loopback TCP transport and the named protocol's driver over it

- **ID:** GD-0023 (see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-16
- **Status:** accepted
- **Decided by:** recorded by the agent from the owner's instruction to take the network layer
  as far as the repository can honestly go, in the wake of the 2026-12-15 audit (GD-0012 and
  GD-0019 name the gaps this record closes)
- **Affects:** `../../governance/DECISIONS.md`, `../../crates/uvo-transport/src/lib.rs`,
  `../../crates/uvo-transport/src/stream.rs`, `../../crates/uvo-net/src/lib.rs`,
  `../../crates/uvo-net/src/wire.rs`, `../../crates/uvo-net/src/envelope.rs`,
  `../../crates/uvo-net/src/bin/wire-node.rs`, `../../crates/uvo-net/Cargo.toml`,
  `../../crates/uvo-net/tests/{wire,wire_process,wire_cross_domain}.rs`,
  `../../apps/uvo-cli/src/main.rs`, `../../apps/uvo-cli/tests/cli.rs`, `../../Cargo.toml`,
  `../../.cargo/mutants.toml`, `../../spec/registry.json`, `../../spec/consensus/network.md`,
  `../../spec/interoperability/cross-domain-finality.md`, `../../docs/limitations.md` and its
  site mirror, `../../governance/LEVELS.md`, `../../docs/README.md`, `../../docs/audit-scope.md`,
  `../../crates/uvo-format/src/kani_proofs.rs` and
  `../../docs/status/2026-12-16-kani-codec-proofs.md` (the same round's Kani bound work), and the
  status note `../../docs/status/2026-12-16-wire-transport-and-driver.md`

## Decision

The transport is **real**, and the named protocol runs **over it**, both inside the repository and
inside its tests - and neither is a deployment. This record states what exists, the shape chosen
where a choice was available, and what stays absent, so that no reader upgrades "loopback" into
"network".

1. **A socket exists: `crates/uvo-transport/src/stream.rs`.** `Listener::bind` /
   `Connection::connect` / `Connection::accept` carry the canonical frame over TCP behind a
   four-byte big-endian length, bounded **before** any buffer is allocated
   (`LinkError::Oversized`), and the NR-5 mutual challenge–response is run over that byte stream
   in the fixed order `challenge(dialer)`, `response(acceptor)`, `challenge(acceptor)`,
   `response(dialer)` - both directions authenticated before one application byte is read
   (NR-6). A link failure is a `LinkError`, never a `Refusal`: a peer that sends malformed,
   non-canonical, oversized or unauthenticated bytes is refused by the **same typed rows** as an
   in-memory peer (pinned by `tests/stream.rs`, five cases, including a non-canonical integer on
   the wire).
2. **The named protocol runs over it: `crates/uvo-net/src/wire.rs`.** Chained HotStuff, one
   block per round: the round's leader applies the round's batch, builds
   `Block { parent, payload: commitment, height }`, records its own vote and broadcasts; every
   follower checks parent/height against **its own head**, applies the batch, votes with its own
   signature and records its vote; the leader collects signed votes to a quorum, appends **its
   own signed vote** and broadcasts the certificate - the **signed votes themselves**, which
   every receiver re-verifies (signature + sender binding), counts for distinctness and refuses
   below the quorum; `ChainStore::commit_rule` (the direct 3-chain) then reports what commits.
   A silent leader is survived by a view change; a round that exhausts one full leader rotation
   **refuses** (`WireError::Protocol`) rather than stalling. That the certificate travels as
   signed votes (not as a count) is the deliberate binding of what the `uvo-hotstuff` model
   leaves opaque: the wire names its voters.
3. **The clock is a liveness bound and nothing else (NR-19).** The per-view deadline decides
   **when** a view advances, never **what** is agreed: a block is a pure function of its height
   and the seeded world, and the agreed outcome is pinned by a report digest that is **identical
   across repeated runs** (`ef7706e1…21ac7`) and across carriers (see 4). No state transition
   reads a clock; `uvo-execution::apply` remains the only transition function.
4. **Two carriers, one outcome: threads and processes.** `run_plan` runs every member as a
   thread; `run_member` runs **one** member with the caller owning the listener, and
   `crates/uvo-net/src/bin/wire-node.rs` is a process-per-member binary over it (it binds, prints
   its address, takes the member list on stdin). `tests/wire_process.rs` starts four real
   processes and pins that all four agree on the state, the tip and the commit log - and that the
   in-process run of the same plan lands on the **same** state.
5. **The cross-domain proof crosses a socket too.** `tests/wire_cross_domain.rs` sends the
   UVO-0015 §4 proof **and the source's applied log** over a connection; the destination
   **re-executes the log** to rebuild the committed head itself (it never trusts the relayer's
   state bytes), imports once, refuses the second claim as a `Duplicate`, and refuses a log with
   the consuming transaction stripped (the rebuilt head cannot support the proof).
6. **The CLI carries both modes.** `uvo net --simulate` and `uvo net --tcp` (both behind the
   existing `--unsafe-admin` gate), with byte-exact frozen stdout pinned in the CLI's own package
   (the package that owns `fn main`), including the refusal of both modes at once.

### Addendum (2026-12-17): one hop of discovery, and synchronisation, over the wire

7. **A joiner that knows one identity can find the world and catch up: `crates/uvo-net/src/join.rs`.**
  The two halves item 2 and the limits below left open are now built, still without a deployment
  and still inside the loopback constraint. **Discovery is one hop**: a **bootstrap** peer serves
  its world - the ordered member list (`auth_root`, `device_key`, address), signed with the
  bootstrap's HIDE key under its own domain-separated context (`JOIN_CONTEXT`, distinct from the
  voting and block contexts, so a signature from one protocol cannot be replayed into another).
  The joiner holds **one pinned identity** and performs three checks in order, each refusing with
  its own sentence: the world's signature verifies under the key the world itself names for that
  identity; the identity is **present** in the world; and that key **derives** the pinned identity
  (`derive_identity_root`) - the binding, not the signature, closes the key-substitution gap
  (R-11). Pinning is therefore out of band and one hop wide, and the caveat is stated: a joiner
  that can be kept from its one pinned bootstrap is eclipsed by construction; multi-hop
  discovery, a DHT and competing views of the world are absent. **Synchronisation is carried over
  the wire**: the joiner asks for the committed log, receives it as the plan's rounds, and
  **replays it with `uvo_transport::sync::replay_log`** - each transaction re-authorised by the
  execution engine - then requires the replayed state's commitment to equal the head the
  bootstrap declared. A log that does not reproduce the declared head is a typed `Refusal`, not a
  guess, and everything here is exercised by `tests/join.rs` (six cases: the happy path with
  explicit identities, a wrong pin, a stranger at the bootstrap, a head that does not recompute,
  a replayed log refused by replay, and `world_of`'s order) plus the anchor and frame round-trip
  tests in the module. A joiner still starts **from genesis**: compaction and snapshots are not
  served, so catching up is bounded by the log the bootstrap holds.

## Registry calls made by this record

- **UVO-0008 (network foundation): `build: not built` -> `partial`.** A conforming peer is still
  not built in full - discovery is **one hop from a pinned bootstrap** (the addendum above), not a
  network walk, there is no deployment, no TLS and no NR-8 key exchange (the stream is
  authenticated, not encrypted), and synchronisation replays the bootstrap's log from genesis
  rather than serving snapshots. What is built is the carrier, its authentication, one hop of
  signed discovery and a log-replay catch-up. `spec/consensus/network.md` carries the matching
  Build-state line; its normative MUSTs remain requirements on a future peer.
- **UVO-0015 (per-domain finality proofs, cross-domain duplication prevention):
  `build: not built` -> `partial`.** Its first clause - proofs and duplication prevention,
  implemented and tested - now holds **over a real connection**, with the honest caveat that the
  verifier reconstructs the head by replaying the transmitted log rather than by checking an
  inclusion proof against a published head. The settlement instruction that moves value between
  domains does not exist, so the level-6 clause "atomic exchange is complete" stays unmet and
  `governance/LEVELS.md` says so.
- **UVO-0007 (finality and conflict resolution): stays `partial`** - unchanged token, but its
  "consensus not" qualifier is now "a bounded consensus driver runs over loopback; nothing is
  deployed".

## What this record does NOT claim

- **Not a deployment.** Loopback sockets only; no host outside `127.0.0.1` is ever dialled, no
  long-running node, no operated validator set, and the repository still deploys nothing
  (GD-0012's constraint stands).
- **Discovery is one hop, not a network.** A joiner learns the world from **one pinned
  bootstrap** and nothing else; a dynamic membership change, a second hop, a relay, NAT
  traversal and TLS are absent. A peer outside the world the bootstrap serves is refused, and an
  eclipsed joiner is refused *nothing* - it never reaches a competing world to compare against.
- **Catch-up is a from-genesis replay, not incremental synchronisation.** A member that falls
  behind is caught up by replaying the bootstrap's committed log over the wire; snapshots,
  compaction and NR-13..NR-16's incremental forms are not served.
- **Not a Byzantine-fault campaign.** The driver's tests pin the honest path, one silent member,
  a silent leader (view change) and the no-quorum refusal. An equivocating **leader** over the
  wire, message-order attacks, and long-run liveness are the model's territory
  (`uvo-hotstuff`, the TLA+ models), not measured here.
- **Not an audit, not legal, not operated.** Nothing in the levels 7-10 column moves.

## Why this shape

The alternatives were to keep the transport in memory (`LoopbackTransport`, which GD-0012
chose) or to build a deployment. The first leaves the largest honest gap in the specification
untested - a refusal that only ever runs in a test harness is not a refusal a peer can
encounter. The second would contradict GD-0002 (this repository deploys nothing) and the
level-5 column would still be short of discovery and synchronisation. A loopback socket is the
smallest change that makes every wire claim executable by a peer process while keeping the
repository's "issues nothing, deploys nothing" constraint intact - and the process-per-member
test is what makes that claim measurable rather than asserted.
