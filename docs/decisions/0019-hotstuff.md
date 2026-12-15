# GD-0019 - The network layer's protocol is HotStuff, and its proof here is a bounded model

- **ID:** GD-0019 (see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-15
- **Status:** accepted
- **Decided by:** owner (2026-12-15), recorded by the agent
- **Affects:** `../../governance/DECISIONS.md` (GD-0012, GD-0019),
  `../../spec/consensus/network.md` (UVO-0008, build state),
  `../../spec/consensus/finality.md` (UVO-0007 sections 3-5),
  `../../docs/limitations.md`, `../../crates/uvo-transport/`,
  `../../crates/uvo-hotstuff/`, `../../formal/tla/UvoHotstuff.tla`,
  `../../formal/tla/UvoPartition.tla`

## Decision

The protocol for the **network layer** of WP-7 is **HotStuff** (chained BFT). This
is the first time UVO **names** a consensus protocol: UVO-0007 section 4 forbids
citing "BFT" generically - any consensus claim must name **one protocol and its
proof** - and this record supplies the name and the proof that claim rests on.

The protocol is fixed in the shape modelled this round:

- **The commit rule is the direct 3-chain.** A leader proposes a block; a **quorum
  certificate (QC)** is a `2f + 1` of `3f + 1` votes for one block; a block is
  **committed** when it is the head of a chain of **three** consecutive QCs (the
  block, its child and its grandchild each carry a QC) - the *direct 3-chain* rule.
- **The fault threshold is `f = floor((n - 1) / 3)`**, i.e. `n >= 3f + 1`: safety
  holds while fewer than a third of the `n` validators are Byzantine.
- **The agreement value** is UVO's **state commitment**
  (`uvo_state::State::commitment`), the 32-byte SHA-256 of the canonical state
  encoding - not the transactions themselves.

## The proof, and what is proved here

HotStuff's safety and liveness are proved in the paper, and UVO cites that paper
as the protocol's proof:

> Maofan Yin, Dahlia Malkhi, Michael K. Reiter, Guy Golan Gueta, Ittai Abraham,
> "HotStuff: BFT Consensus with Linearity and Responsiveness", in *Proceedings of
> the 2019 ACM Symposium on Principles of Distributed Computing (PODC '19)*,
> Toronto, ON, Canada, July 2019, pp. 347-356. doi:10.1145/3293611.3331591.

**What is machine-checked in this repository is NOT that proof.** Here UVO carries
a **bounded TLA+ model** of the commit rule - not the paper's full safety/liveness
argument for the whole protocol, and not a refinement proof of the Rust. The model
checks, over a small fixed validator set and a bounded chain depth, that the direct
3-chain rule does not commit two conflicting blocks and that a QC is not assembled
below `2f + 1` votes. It is a regression guard on the rule **as UVO states it**,
and `docs/limitations.md` says exactly that.

## What was built this round

Two kinds of artefact move the network layer from "nothing" to "a foundation", and
neither one is a network:

1. **A conforming-peer foundation, `crates/uvo-transport`.** A deterministic,
   in-process crate that implements the peer requirements of UVO-0008 as code:
   peer authentication (**NR-1..NR-8**), canonical framing (**NR-9..NR-12**),
   synchronisation (**NR-13..NR-16**), a **static** peer list and the typed
   refusals **R-1..R-11**. It binds no socket outside its own tests and is never
   deployed; it is a foundation, not a conforming peer.
2. **A deterministic model of the commit rule, `crates/uvo-hotstuff`.** An
   in-process, single-threaded model of the direct 3-chain rule - the QC quorum and
   the three-chain commitment - built so a test can freeze the trace. It is not a
   running consensus protocol.
3. **Two bounded TLA+ models.** `formal/tla/UvoHotstuff.tla` models the 3-chain
   commit rule (no two conflicting blocks both committed; a QC needs a `2f + 1` of
   `3f + 1`), and `formal/tla/UvoPartition.tla` models partition behaviour
   (**NR-17..NR-19**). Both run over a bounded validator set.

## Why this shape

**Naming the protocol is the decision, not a preference.** GD-0012 recorded, on
2026-12-11, that **no protocol was named** - deliberately, because UVO-0007
section 4 obliges any consensus claim to name **one protocol and its proof**. WP-7
asks for the network layer, and that question cannot be answered without a
protocol. HotStuff was chosen because it fits a **fixed validator set** (the
profile UVO-0007 section 1 contemplates first), it has linear view change and a
clean safety proof, and - decisively - its **commit rule can be modelled
honestly**: the 3-chain rule is small enough to state both as a deterministic Rust
model and as a bounded TLA+ model, so the repository can carry evidence that is
real rather than assert the paper's proof by name.

**The alternative - adopting the name and asserting the paper's proof - was
rejected.** A name is not a proof. The paper's argument is about the **full**
protocol (pipelining, view change, leader election, responsiveness), and none of
that is built. What is built is the **commit rule**; the proof cited is the
paper's, and the model here is offered only as a bounded check of the rule.

## What this decision does NOT change

- **`spec/registry.json` keeps UVO-0007 and UVO-0008 at their current tokens.** No
  conforming peer is deployed, so neither `build` axis moves: UVO-0008 stays
  `not built`. The "what now exists" is recorded in prose - this record and the two
  spec documents - not by overstating the registry.
- **The reference implementation issues nothing, deploys no network and holds
  nothing for anyone** (D2, GD-0002 and GD-0018 stand). The two crates bind no
  socket outside their tests and run no validator set.
- **`uvo-execution::apply` stays the only transition function** and stays pure; the
  commit-rule model decides *nothing* about a state transition.
- **UVO-0008's own section 2 remains the normative requirement on a *future*
  peer.** The foundation implements those rules as code; the document does not
  become "built", because a conforming peer is still absent and it is still
  `specified, not built`.
- It changes **no NR- or R- rule text** and no wire format.

## What is still not built (stated, not hidden)

- **A real transport, and any deployment.** No socket is bound outside tests, no
  peer is dialled and no node runs anywhere.
- **Discovery beyond a static list.** Only an explicit, configured peer list
  exists; there is no DHT and no permissioned-directory discovery, and no Sybil
  resistance for an open set.
- **Partition protection beyond a model.** `UvoPartition.tla` checks
  **NR-17..NR-19** over a bounded set; no running peer protects against a real
  partition.
- **The full HotStuff protocol.** Pipelining, view change and leader election, the
  responsiveness mechanism and the paper's liveness argument are **not** built -
  only the commit rule is modelled.
- **Message loss, re-ordering and asynchrony.** The model is synchronous and
  lossless; no adversary in the model drops, delays or reorders a message.
- **No audit, no operated transparency service and no hardware key.** The three
  conditions of GD-0014 are unchanged.

## Evidence

- `crates/uvo-transport/` - the conforming-peer foundation: peer authentication
  (NR-1..NR-8), canonical framing (NR-9..NR-12), synchronisation (NR-13..NR-16),
  static discovery and the R-1..R-11 refusals.
- `crates/uvo-hotstuff/` - the deterministic commit-rule model (the QC quorum and
  the direct 3-chain).
- `formal/tla/UvoHotstuff.tla` - the 3-chain commit rule, model-checked over a
  bounded validator set; `formal/tla/UvoPartition.tla` - NR-17..NR-19.
- `spec/consensus/network.md` (Build state, 2026-12-15) and
  `spec/consensus/finality.md` (sections 3-5) - the honest build state in the
  specification.
- `docs/limitations.md` - the limitations this round does **not** remove.
