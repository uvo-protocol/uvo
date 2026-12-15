# UVO-0007 — Finality and conflict resolution

- **Identifier:** UVO-0007
- **Status:** specified, not built — **no consensus is implemented in Genesis**. The reference engine is a single-writer local engine. This document defines what *final* means per profile and names the protocols a networked profile would have to adopt.
- **Build state (2026-12-15):** the protocol for the network layer is now **named: HotStuff** (chained BFT; **GD-0019**) - a leader proposes a block, a quorum certificate is a `2f + 1` of `3f + 1` votes for one block, and a block is committed by the **direct 3-chain** (three consecutive QCs); the fault threshold is `f = floor((n - 1) / 3)`. An in-process model of the commit rule (`crates/uvo-hotstuff`) and two bounded TLA+ models (`formal/tla/UvoHotstuff.tla`, `formal/tla/UvoPartition.tla`) exist, but **no consensus protocol runs**: nothing is deployed, no validator set is operated, and the reference engine remains the single-writer local engine of section 2 below. The protocol's proof is the paper's (PODC 2019); what is machine-checked here is the bounded model only.
- **Scope:** the meaning of finality per deployment profile; what conflict resolution requires; the candidate BFT protocols as prior art; why none is built.
- **Invariants touched:** INV-02 (no double-spend of finalized objects), INV-07 (history integrity), INV-12 (no reuse of finalized transactions).
- **Code that exists:** `uvo-execution` (the pure transition), `uvo-state` (`State`, `State::commitment`, `State::applied`), `uvo-storage` (the durable write).
- **Related:** UVO-0010 (`domains.md`), UVO-0008 (`network.md`), `docs/limitations.md`, `docs/00-master-plan.md` §5 (G7) and §8.

---

## 1. What "final" means

A transaction is **final** when its effect on the authoritative state can never be
reversed or replaced by any later act of the system. "Final" is therefore a
statement about *who else can write*, not about the transaction itself: a
transition is final only once no competing writer can produce a conflicting
state from the same parent.

UVO does **not** define one finality. It defines finality **per deployment
profile**, because the whole point of the layered architecture
(`docs/00-master-plan.md` §2) is that a local registry may be stable long before
a public network exists:

| Profile | A state is final when … | Mechanism | Built today |
|---|---|---|---|
| **Local registry** (Genesis) | the resulting state snapshot is durably written, its commitment stored, and the store exclusively claimed | `uvo-storage::Store` (atomic write, single-writer claim) | **built** |
| **Bank / single operator** | as local, but the writer is a separate legal entity | same write, plus the audit trail | specified, not built |
| **Federated** | a fixed validator set has ordered the transition under a BFT protocol | consensus among known nodes | specified, not built |
| **Public** | an open proposer/validator set has ordered it under a BFT protocol with Sybil resistance | consensus + an admission rule | specified, not built |

Levels are granted per profile (`docs/00-master-plan.md` §11): the local registry
is the only profile that exists, and it is the profile all of the code targets.

## 2. Local-registry finality (the only finality that exists)

In Genesis a transaction becomes final through one durable write:

1. `uvo-execution::apply(state, tx, auth)` returns the next `State` or a typed
   `Rejection`. It is a **pure function** — no clock, no I/O, no float — so the
   decision it makes is reproducible on any machine (INV-05).
2. `uvo-storage::Store::save_state(&state)` replaces the state pair as **one
   atomic unit**. `state.cbor` (the canonical encoding of the state,
   `State::to_bytes`) is written to a temporary file in the same directory,
   flushed with `sync_all`, and renamed over the target — a single atomic
   `rename`. The commitment is **derived from those bytes** (`State::commitment`,
   the SHA-256 of the encoding) and the `state.commit` file is a mirror of it, so
   a reader can never observe the state and its commitment disagreeing because a
   crash landed between two writes. `uvo-storage::Store::open_checked` re-hashes
   the state and refuses a store whose `state.commit` mirror does not match
   (`StorageError::CommitmentMismatch`).
3. `uvo-storage::Store::open` takes an **exclusive claim** on the directory: it
   creates `store.lock` with `create_new`, recording the holder's pid and an
   OS-supplied process-start marker. A second opener of the same directory is
   refused (`StorageError::SecondWriter`, naming the holder), and the claim is
   released when the `Store` drops. `uvo-storage::Store::break_lock` reclaims a
   genuinely stale lock and **refuses** to break a lock whose holder process is
   still alive.
4. `uvo-storage::Store::append_tx(&tx)` appends the transaction, length-prefixed,
   to `transactions.log`.

When `save_state` returns `Ok`, the effect survives a process restart, and — this
is the clause that makes it *finality* rather than *durability* — **the store is
exclusively claimed**, so no second writer can open the same directory and
produce a conflicting successor. This is **single-writer finality**: the local
engine is one process over one store directory.

`state.commit` is the value a signature or an external audit pins: two parties
that agree on the 32-byte commitment agree on the entire state, because the
encoding is canonical (`uvo-format`, UVO-0002).

### What local finality does not provide

- **No conflicting-branch detection between writers that do not share a store.**
  The claim `Store::open` takes is a single-directory lock: it refuses a second
  writer only when that writer opens *the same* store directory. It is not a
  membership rule — a process that copies the directory, runs on another machine,
  or deletes `store.lock` is not detected, and two stores that never share a
  directory cannot see one another's branches.
- **The claim is local and unauthenticated, and can be broken.** `store.lock`
  records a pid and a process-start marker so a *stale* lock can be reclaimed
  deliberately (`Store::break_lock`); nothing cryptographically binds the lock to
  the process that wrote it, and an operator with access to the directory can
  break a live lock or remove `store.lock` altogether.
- **`transactions.log` appends are not individually crash-atomic.** `append_tx`
  writes a length prefix and then the frame; a crash between them leaves a
  partial frame, which `Store::read_log` **refuses** (a truncated frame is a
  malformed log, not a silent short read). The snapshot pair is atomic; the log
  is recovered by replaying it up to the last complete frame, and the caller must
  verify that replay — the store snapshots and appends, it does not judge.
- **No non-repudiation of the operator.** A dishonest single operator can rewrite
  its own store; the hash-linked history (INV-07) and the commitment make the
  rewrite *detectable by a holder of an earlier commitment*, but nothing stops it
  happening. Detecting a split view needs a transparency service, which is not
  operated (`docs/limitations.md`).

## 3. Conflict resolution — what it requires

A *conflict* is two valid transactions applied to the same parent state that
produce two different successor states, at least one of which must be discarded.
Genesis has none, because it has one writer. Any profile that permits concurrent
writers must answer, explicitly:

1. **Membership** — who may propose? An open set needs Sybil resistance; a closed
   set is a federated validator list.
2. **Ordering** — what decides the single serial order of accepted transactions?
3. **Leader / view change** — how is a faulty or silent leader replaced without
   losing safety?
4. **The fault threshold** — BFT protocols of the PBFT family guarantee safety
   while fewer than **⅓ of participants** are Byzantine (`n ≥ 3f + 1`); a profile
   must state the threshold it assumes.
5. **The agreement value** — what exactly do the participants agree on? In UVO
   the natural candidate is the **state commitment** (`State::commitment`), a
   32-byte value, not the transactions themselves; agreeing on the commitment is
   what makes two nodes provably agree on the whole state.

Genesis supplies two ordering facts and no more: `State.seq`, a monotone counter
bumped on every applied transaction, and `State.applied`, the set of every
applied `TxId` (the mechanism behind INV-12). Neither is a consensus device; both
assume a single writer. The *shape* of the answers above is modelled and
machine-checked (`formal/tla/UvoOrdering.tla`: quorum-intersection safety, the
equivocation refusal and the view change over a bounded validator set), which is
not a consensus protocol with its proof -- see `docs/limitations.md`.

The **protocol** for the network layer is now **named** - **HotStuff** (GD-0019) -
and its commit rule (the **direct 3-chain**) is modelled (`crates/uvo-hotstuff`,
`formal/tla/UvoHotstuff.tla`). Naming a protocol is not implementing one: no
consensus runs, nothing is deployed, and section 5 stands.

## 4. Candidate protocols (prior art)

The protocols below are the credible options a networked UVO profile would choose
between. All are **prior art**; **none is implemented in UVO**. UVO committed to
none until 2026-12-15, when the **network layer** named its protocol - see the note
below. BFT consensus is **not standardised by ISO or the IETF** — it lives in
academic papers and open-source implementations, each carrying its own
safety/liveness proof — so any future UVO consensus claim must name **one
protocol and its proof**, never "BFT" generically.

**Update 2026-12-15 (GD-0019).** The **network layer of WP-7 names HotStuff** as
its protocol: the **direct 3-chain** commit rule and the threshold
`f = floor((n - 1) / 3)`, with the paper's proof cited
(doi:10.1145/3293611.3331591). An in-process model of the commit rule
(`crates/uvo-hotstuff`) and two bounded TLA+ models exist; none of this runs as a
consensus protocol, and no consensus is implemented in the engine.

| Protocol | Family | How it orders | Used by | Note for UVO |
|---|---|---|---|---|
| **PBFT** (Castro & Liskov, OSDI 1999) | classic BFT | three-phase (pre-prepare/prepare/commit), `O(n²)` messages | the origin of practical BFT | the reference model; message-heavy at scale |
| **HotStuff** (Yin et al. 2019) | linear-view-change BFT | leader proposes, quorum certificates, pipelined; `O(n)` per view change | Diem/Libra lineage, Aptos | fits a fixed validator set; a clean safety proof |
| **CometBFT** (formerly Tendermint Core) | leader-based BFT | propose → prevote → precommit; a new round on failure | Cosmos ecosystem | production-grade, ABCI application interface |
| **Narwhal / Bullshark / Mysticeti** (Mysten Labs) | DAG-based BFT | a DAG mempool (Narwhal) disseminates, a BFT layer (Bullshark/Mysticeti) orders | **Sui** | the fastest-producing family today; separates dissemination from ordering |

Two object-model systems inform the *need* for consensus, not only its mechanism:

- **Sui** — *owned* objects execute in parallel **without** global consensus;
  only *shared* objects go through consensus (Narwhal/Bullshark). This is the
  single most important choice UVO must make per object class
  (`docs/00-master-plan.md` §2; UVO-0006): a class that is only ever moved by its
  owner needs no ordering at all.
- **Corda** — states are immutable and consumed whole (a UTXO-like model);
  **notaries** provide *uniqueness consensus* (double-spend prevention) while
  validation is local to the parties involved. The notary is the closest existing
  answer to "finality without broadcasting every transaction to every node".

A more recent, still-moving layer on top of these is **mempool/DAG separation**
(Narwhal, DAG-Rider): data dissemination is made reliable first, and ordering is
decided afterwards. It matters to UVO because it lets a federated profile keep
the transition function pure and put all the nondeterminism in one place.

## 5. Why no consensus in Genesis

**No consensus is implemented.** The reference engine
(`uvo-execution::apply`) is a pure function
`(State, &Transaction, &AuthReport) → Result<State, Rejection>`; the oracle that
chooses *which* transaction to apply is the caller, and in Genesis there is
exactly one. This is deliberate, and `docs/00-master-plan.md` §5 says so:
"Bring in consensus only AFTER G1–G6 are solid."

**Naming HotStuff (GD-0019) does not change this.** It names the protocol for the
*network* layer and models its commit rule; no consensus protocol runs, no
validator set is operated and nothing is deployed.

The reasons, stated plainly:

1. **Determinism first.** `F(S,T)=S'` (INV-05) must be understood and tested
   before anything orders multiple writers. Consensus answers *who* decides; it
   cannot make a wrong transition function right.
2. **The invariants are bespoke.** A BFT protocol proves agreement on an opaque
   value; it assumes the value is produced correctly. UVO's contribution —
   conservation, authorization, domain separation — is in that production, and it
   must be proven by tests and vectors (the launch gate) before a network is
   layered on top.
3. **The Genesis scenario needs none of it.** Emit → transfer → double-spend
   rejected → revoke → recover → delegate → conservation `660 + 300 + 40 = 1000`
   is a single-writer scenario. See `docs/00-master-plan.md` §5.
4. **A distributed layer over an unproven core multiplies the failure surface.**
   Bugs in the transition function become consensus bugs, which are the hardest
   to reproduce and the most expensive to get wrong.

## 6. Code map

| Concept | Symbol | Where |
|---|---|---|
| The pure transition | `apply(state, tx, auth) -> Result<State, Rejection>` | `crates/uvo-execution/src/lib.rs` |
| Conflict on a reused tx | `RejectionCode::Replay`, `State::applied` | `uvo-execution`, `uvo-state` |
| Double-spend refusal | `RejectionCode::DoubleSpend` (spent tombstone) | `uvo-execution::apply_transfer` |
| The agreement value | `State::commitment() -> Hash32` | `crates/uvo-state/src/lib.rs` |
| The durable write | `Store::save_state`, `Store::append_tx`, `state.cbor`, `state.commit`, `transactions.log` | `crates/uvo-storage/src/lib.rs` |
| Monotone ordering | `State.seq` | `crates/uvo-state/src/lib.rs` |

## 7. Decisions the standard must still take

These are open normative choices, each owned by the standard (not by any single
implementation), and each unanswered today:

- **Which protocol, per profile** — if a federated or public profile is ever
  specified, it names one protocol from §4 and one fault threshold.
- **The owned-vs-shared split** — which object classes require ordering at all
  (UVO-0006). A class that is only moved by its owner inherits the Sui owned-path
  and needs no consensus in any profile.
- **How finality meets cross-domain proofs** — a per-domain finality *proof* is
  what UVO-0015 needs and neither UVO-0007 nor any code provides it
  (`docs/limitations.md`).
