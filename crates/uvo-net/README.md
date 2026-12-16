# uvo-net — a loopback-only ordering prototype

A **prototype**, and nothing more: a deterministic, single-threaded,
in-process simulator of the *shape* of a multi-writer ordering round. It is the
first slice of the programme that `spec/consensus/` only specifies. It is **not
a network**, **not deployed**, and **not a safety proof** — read the two lists
below before citing it.

UVO-0007 (finality) and UVO-0008 (network) are *specified, not built*. This
crate is a small, testable local model of one piece of that: how a fixed
validator set could agree on a single `State::commitment` for a round.

## What it does

* `Sim::new(config, seed)` builds a validator set of `n = 3f + 1` nodes whose
  HIDE devices — and therefore their `NodeId`s — are a pure function of the seed.
  There is exactly one PRNG (a SplitMix64 written here); no clock, no I/O, no
  thread, no floating point.
* A **fixed leader** (`(round + view) mod n`) proposes a **batch** of UVO
  transactions for a round.
* Every node applies the batch with `uvo_execution::apply` and publishes its
  `uvo_state::State::commitment`.
* The round is **committed** when a quorum of `2f + 1` nodes sign the *same*
  commitment.
* A **silent leader** is replaced by a **view change** (leader index `+ 1`) and
  the round is retried; a silent non-leader does not stop the honest quorum.
* A **Byzantine leader** that sends two conflicting batches in one round is
  detected and refused as `NetError::SplitView`, naming the round and the two
  diverging commitments. Agreement is never reported for that round.

Messages are canonical-CBOR [`Envelope`]s signed with the HIDE hybrid suite
(Ed25519 + ML-DSA-65, via `uvo-hide`) over the envelope's canonical bytes, so the
bytes a peer verifies are the bytes that were signed.

## What it does **not** do

* **Not a network.** No TCP, no discovery, no synchronisation, no partition
  protection. The only `Transport` is an in-process `LoopbackTransport`; nothing
  binds a socket.
* **Not deployed, holds no value.** No token, no validator set, no mainnet — no
  consensus in Genesis (`governance/DECISIONS.md` D2, GD-0002;
  `docs/limitations.md`).
* **Not a safety proof.** It models proposal → quorum-over-a-commitment → view
  change; it does **not** model message loss, re-ordering, asynchrony, DDoS,
  membership change, checkpointing/state-sync, non-repudiation or a transparency
  service, and it reproduces **no** published protocol's proof (PBFT, HotStuff,
  CometBFT). It has no liveness guarantee beyond the modelled view change.
* **Transaction signatures are modelled, not checked.** As the engine's own split
  requires, the caller decides which declared signers had a valid signature
  (`uvo_execution::AuthReport`). The *envelope* signatures are real HIDE hybrid
  signatures; the transactions inside a batch are not author-verified here.
* **`NodeId` is a stand-in.** It is the SHA-256 of a node's HIDE device key, not a
  HIDE identity log root (UVO-0008 §8 specifies the log; this does not build one).

## API at a glance

| Item | Purpose |
|---|---|
| `Sim::new(config, seed)` | build the deterministic world |
| `Sim::run_round(batch)` | one round; commits on a quorum, changes view on a silent leader |
| `Sim::run_equivocating_round(first, second)` | one round with a Byzantine leader → `NetError::SplitView` |
| `Sim::demo(seed, nodes)` | the fixed CLI scenario |
| `Sim::evaluate_on_all(batch)` | apply a batch on every node without moving any (double-spend check) |
| `Sim::commitment()`, `Sim::trace_digest()` | the agreed commitment, and the frozen trace digest |
| `Envelope::{sign,verify}` | the signed canonical-CBOR message |
| `Transport`, `LoopbackTransport` | the transport seam and its in-process implementation |

## Run it

```powershell
cargo run -q -p uvo-cli -- net --simulate --nodes 4 --seed 7 --unsafe-admin
```

(The safe-mode gate refuses `net` without `--unsafe-admin` since 2026-12-16; the
flag unlocks an experimental surface, it does not make it safe - GD-0022.)

```text
net-prototype: nodes=4 seed=7
committed = 88cd635a395a448719eb3740eda77cffdd40d33a6024545c3d7e2addfe155310
trace_digest = 52b6e8ba6cd7b986ad195a14faa90ddb5ecf66fcd0bf64580a1178d2327a028c
```

Same seed ⇒ same trace digest (frozen in the tests).

## Tests

`crates/uvo-net/tests/ordering.rs` pins the behaviour, each test failing if its
rule breaks:

* `honest_nodes_agree_on_one_commitment`
* `an_equivocating_leader_is_detected_as_a_split_view`
* `a_finalized_object_cannot_be_double_spent_across_nodes`
* `a_silent_leader_triggers_a_view_change`
* `a_silent_node_does_not_stop_the_honest_quorum`
* `the_simulator_is_deterministic_for_a_seed`
* `an_envelope_is_signed_verified_and_refused_when_tampered`

`crates/uvo-net/tests/cli.rs` freezes the exact bytes the CLI prints.

```powershell
cargo test -p uvo-net
```
