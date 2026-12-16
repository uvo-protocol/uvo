# GD-0012 — The networked prototype is `crates/uvo-net`, and it deploys nothing

- **ID:** GD-0012 (see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-11
- **Status:** accepted
- **Decided by:** owner (2026-12-11), recorded by the agent
- **Affects:** `../../crates/uvo-net/README.md`,
  `../../spec/consensus/network.md` (UVO-0008, build state),
  `../../spec/consensus/finality.md` (UVO-0007 §3, §4),
  `../../spec/registry.json` (UVO-0007, UVO-0008), `../../governance/DECISIONS.md`
  (D2, GD-0002) and `../../docs/limitations.md`

## Decision

A **loopback-only, in-process prototype of one multi-writer ordering round** is
built as `crates/uvo-net`. It is a deterministic, single-threaded simulator: one
fixed leader proposes a batch, every node applies it with `uvo_execution::apply`
and publishes its `State::commitment`, a round commits when a quorum of `2f + 1`
of the `3f + 1` validators signs the **same** commitment, a silent leader triggers
a view change after its logical-tick timeout (`view_timeout`, one tick by
default), and an equivocating leader is detected as a split view
(`NetError::SplitView`), for which **agreement is never reported**.

**Superseded in part by GD-0023** (2026-12-16): the carrier and the driver it
lacked now exist in the repository - a real TCP socket over loopback
(`crates/uvo-transport/src/stream.rs`) with the named protocol's driver over it
(`crates/uvo-net/src/wire.rs`) - while everything this record decided about
**deployment** still stands: no public validator set, no host outside `127.0.0.1`,
nothing operated, and `uvo-execution::apply` remains the only transition function.

It **binds no socket outside its own tests, runs no public validator set and is
never deployed**. `uvo-execution::apply` stays the only transition function, and
the `genesis` path is unchanged.

The questions UVO-0007 §3 requires of any concurrent-writer profile are answered
**for the prototype only**:

| UVO-0007 §3 question | The prototype's answer |
|---|---|
| Membership — who may propose | a **fixed, in-process** set of `n = 3f + 1` nodes |
| Ordering — what fixes the serial order | **leader-proposed** (leader index `(round + view) mod n`) |
| Leader / view change | a **view change on silence** (after the logical-tick timeout) |
| The fault threshold | `f = floor((n - 1) / 3)`, i.e. `n >= 3f + 1` |
| The agreement value | the **state commitment** (`State::commitment`) |

**No protocol is committed to.** UVO-0007 §4 is explicit that any future UVO
consensus claim must name **one protocol and its proof**, never "BFT"
generically; this record names none, and the crate reproduces no published
protocol's proof (PBFT, HotStuff, CometBFT).

## Why this shape

**The alternative considered and rejected was adopting a named BFT protocol
now.** That would oblige the repository to carry a safety/liveness proof it does
not have — the crate explicitly reproduces no published protocol's proof — and
UVO-0007 §4 forbids citing "BFT" without one. A model of the **shape** (proposal,
a quorum over a commitment, a view change, a detected split) is honest about what
it is; a named protocol adopted without its proof would not be.

**Nothing here changes the network specification to "built".** UVO-0008 still
builds none of its own document: there is no transport, no discovery, no peer
authentication, no synchronisation and no partition protection, and the prototype
binds no socket. The registry keeps UVO-0007 and UVO-0008 at `build: not built`.

## What this decision does NOT change

- It ships **no coin, no network and no custody** (D2 stands; GD-0002 is about the
  standard only). The prototype is not deployed and holds no value.
- It does **not** make `uvo-execution::apply` anything other than pure: the
  simulator supplies the oracle that chooses the batch, exactly as Genesis does.
- It does **not** model message loss, re-ordering, asynchrony, membership change,
  checkpointing/state-sync, non-repudiation or a transparency service, and it has
  no liveness guarantee beyond the modelled view change.

## Evidence

- `crates/uvo-net/src/lib.rs`, `src/sim.rs`, `src/envelope.rs`, `src/transport.rs`
  — `Sim`, `Config`, `NetError` (`SplitView`, `NoProgress`), the signed canonical
  CBOR `Envelope`, and the in-process `LoopbackTransport`.
- `crates/uvo-net/tests/ordering.rs` — seven tests, each failing if its rule
  breaks (`honest_nodes_agree_on_one_commitment`,
  `an_equivocating_leader_is_detected_as_a_split_view`,
  `a_silent_leader_triggers_a_view_change`,
  `a_finalized_object_cannot_be_double_spent_across_nodes`, ...).
- `cargo run -q -p uvo-cli -- net --simulate --nodes 4 --seed 7 --unsafe-admin`
  prints a frozen commitment and trace digest; `crates/uvo-net/tests/cli.rs`
  freezes the bytes. (Since 2026-12-16 the CLI's safe-mode gate refuses `net`
  without `--unsafe-admin`; the gate is a guardrail against accidental
  administrative action, not a sandbox - GD-0022.)
