# UVO-0008 — Network foundation

- **Identifier:** UVO-0008
- **Status:** specified, not built — this document is a complete normative specification of the network layer; no **conforming peer** implements it (a conforming-peer *foundation* now exists, see *Build state* below, but the peer this document requires does not). There is no deployed transport, no dynamic discovery beyond one pinned bootstrap, no snapshot or incremental synchronisation over a wire and no partition protection beyond a model. The only application is `apps/uvo-cli`; `apps/uvo-node` exists but is a local, loopback-only wrapper over the CLI, **not a network node**. Every MUST / MUST NOT below is a requirement on a *future conforming peer* (RFC 2119), not a description of running code.
- **Build state (2026-12-17, GD-0023 addendum):** the same sockets now carry **one hop of discovery** and **synchronisation**, still without a deployment. `crates/uvo-net/src/join.rs`: a **bootstrap** peer serves its **signed world** (an ordered `auth_root` -> `device_key` -> address list, signed under a domain-separated `JOIN_CONTEXT`), and a joiner holding **one pinned identity** verifies the world's signature under the key the world names for it, requires the identity to be **present**, and requires that key to **derive** the pinned identity (`derive_identity_root`) — a wrong pin, a missing identity and a substituted key each refuse with their own sentence. Discovery is therefore **one hop wide**: pinning is out of band, there is no second hop, no DHT and **no membership change**, and an eclipse of that single hop is possible by construction. The same connection carries the bootstrap's committed **log**, which the joiner **re-executes** (`uvo_transport::sync::replay_log`, every transaction re-authorised) and **must land on the declared head**; a mismatch is a typed `Refusal`, and the catch-up is **from genesis** (no snapshots). `tests/join.rs` pins six cases. This entry **supersedes** the two clauses of the entry below that read "no discovery" and "no synchronisation over the wire"; everything else there stands.
- **Build state (2026-12-16, GD-0023):** the **socket half of the foundation is now real code**. `crates/uvo-transport/src/stream.rs` binds a TCP listener and dials one over **loopback**, carries the canonical frame behind a four-byte big-endian length that is bounded **before** any buffer is allocated (NR-11), and runs the **NR-5** mutual challenge-response over that byte stream in one fixed order (`challenge(dialer)`, `response(acceptor)`, `challenge(acceptor)`, `response(dialer)`) so **NR-6** holds by construction. A link failure is a `LinkError`, never a refusal, and a peer that sends a malformed, non-canonical, oversized or unauthenticated frame is refused by the **same typed rows** (R-1..R-11) as an in-memory peer. The **named protocol's driver** (`crates/uvo-net/src/wire.rs`) runs over those sockets: blocks, signed block votes and certificates that carry the signed votes themselves; four members agree on one state as four threads and as four **processes**. This is **still not a conforming peer**: no deployment, no host outside `127.0.0.1`, **no discovery** (every member is handed the fixed list), **no membership change**, no TLS and **no NR-8 transport key exchange** (the stream is authenticated, **not encrypted**), and **no synchronisation over the wire** (NR-13..NR-16 stay in-process). `spec/registry.json` moves UVO-0008 from `not built` to **`partial`**; the normative MUSTs in this document, including every `not built` verdict in sections 8-12 for a conforming peer, stand unchanged.
- **Build state (2026-12-15):** a **conforming-peer foundation** now exists as **`crates/uvo-transport`**, a deterministic, in-process crate implementing the peer requirements of this document as code: peer authentication (**NR-1..NR-8**), canonical framing (**NR-9..NR-12**), synchronisation (**NR-13..NR-16**), a **static** peer list and the typed refusals **R-1..R-11**. The protocol for the network layer is now **named: HotStuff** (chained BFT; **GD-0019**), and its commit rule (the **direct 3-chain**) is modelled: a deterministic in-process model in **`crates/uvo-hotstuff`**, and two bounded TLA+ models, **`formal/tla/UvoHotstuff.tla`** (the 3-chain commit rule: no two conflicting blocks both committed) and **`formal/tla/UvoPartition.tla`** (**NR-17..NR-19**). A **loopback-only, non-deployed prototype of one ordering round** also exists in **`crates/uvo-net`** (a fixed leader proposes a batch, every node applies it with `uvo_execution::apply`, a `2f + 1` of `3f + 1` quorum signs the same `State::commitment`, a silent leader triggers a view change, and an equivocating leader is refused as a split view), and the ordering shape is model-checked by **`formal/tla/UvoOrdering.tla`**. **None of this builds a conforming peer**: the foundation binds **no socket outside its tests**, is never deployed, discovers no peer beyond a static list and protects against no partition outside the model. UVO-0008's own **section 2** remains the normative requirement on a *future* peer, the **not built** verdicts of **sections 8-12** below stand for a conforming peer, and this document is **still specified, not built**.
- **Normative:** yes — normative for any peer that claims UVO network conformance. No such peer exists today.
- **Scope:** the network layer the protocol will need — node identities, authenticated peer-to-peer transport, discovery, synchronisation, partition protection — written down now so the requirements are explicit, with each part marked built or not built.
- **Invariants it must preserve once built:** INV-05 (determinism), INV-07 (history integrity), INV-10 (domain separation), INV-12 (no reuse of finalized transactions).
- **Related:** UVO-0007 (`finality.md`), UVO-0010 (`domains.md`), `docs/00-master-plan.md` §5 (G7 "Network foundation") and §9, `docs/limitations.md`.

---

## 1. Definitions

Every term used normatively below. Where a term is fixed elsewhere, this is a
pointer, not a second source of truth.

- **Node** — a process that participates in a UVO network: it holds a node
   identity, runs an authenticated transport, and applies UVO transitions to a
   state it stores. A node is a *role*, not an economic identity (see below). No
   node exists in Genesis.
- **Node identity** — the identity a node authenticates with: the **log root** of
   a HIDE identity (`hide-identity`, pinned `0.10.0`), a hash-linked log of signed
   device events whose root is a 32-byte value — the same construction that names
   an economic `EntityId` (UVO-0004; glossary *Identity*, *Entity*).
- **Peer** — another node a given node is connected to.
- **Peer authentication** — a challenge–response in which each side proves
   possession of a device key whose HIDE log root equals the node identity it
   claims. The proof signature is the HIDE **hybrid suite 1**: Ed25519 + ML-DSA-65,
   both halves required (glossary *Signature suite*).
- **Frame** — one application message on the wire: a single canonical CBOR value
   (UVO-0002, `uvo_format::to_canonical`). The bytes on the wire are byte-identical
   to the bytes that are hashed and signed.
- **Message** — the decoded content of a frame.
- **Synchronisation** — the process by which a joining or recovering peer rebuilds
   its view of a domain's state, from a transaction-log replay or a snapshot plus
   commitment.
- **Partition** — a network condition in which two subsets of nodes cannot
   communicate; its safety hazard is two conflicting successors of one parent both
   being finalised.
- **Commitment** — `uvo_state::State::commitment`, the SHA-256 of the canonical
   state encoding; the 32-byte value two peers compare to prove they agree on a
   whole state (glossary *Commitment*).
- **Built / not built** — *built* means the primitive exists and is tested in the
   local engine; *not built* means nothing implements it. Every network-layer item
   below is **not built**.

## 2. Normative rules

The key words **MUST**, **MUST NOT**, **SHOULD** and **MAY** are to be interpreted
as described in RFC 2119. Every rule is a requirement on a **future conforming
peer**; none is enforced today, because no peer exists. Each rule names the
primitive it reuses and its build status.

### 2.1 Node identity (not built)

- **NR-1** A node **MUST** authenticate as a HIDE identity log root (a 32-byte
   `EntityId`-shaped value); it **MUST NOT** present a bare raw key as its identity.
- **NR-2** A node **MUST** hold its key material as the HIDE hybrid suite (Ed25519
   **and** ML-DSA-65, suite 1); a node offering only one half is refused (R-2).
- **NR-3** A node identity **SHOULD** be dedicated to the node role. Where a node
   identity and an economic identity coincide, the operator **MUST** treat node
   compromise as value-identity compromise — the blast radius widens. The standard
   neither requires nor forbids coincidence; it requires the consequence be stated
   per deployment.
- **NR-4** A node's identity root **MUST** be stable across device recovery (a
   recovered node keeps its root; INV-18 is the same property at the identity
   layer).

### 2.2 Peer authentication (not built)

- **NR-5** Two peers **MUST** perform a mutual challenge–response before any
   application message; each side **MUST** prove possession of a device key whose
   log root equals the claimed node identity.
- **NR-6** A peer **MUST** be dropped — not degraded, not queued — if
   authentication fails; no unauthenticated application message **MAY** be applied
   to any state.
- **NR-7** The challenge **MUST** be bound to the session and **MUST** be
   single-use; a replayed authentication message **MUST** be refused — INV-12's
   principle at the transport layer (no reuse of a consumed authenticator).
- **NR-8** A transport key exchange **SHOULD** be hybrid (X25519 + ML-KEM-768, as
   HIDE uses); a classical-only key exchange **MUST** be treated as a downgrade
   relative to the signature layer.

### 2.3 Framing (not built)

- **NR-9** Every application message **MUST** be a single canonical CBOR frame
   (`uvo_format::to_canonical`); the bytes a peer verifies **MUST** be the bytes it
   hashed and signed.
- **NR-10** A frame that is not canonical **MUST** be refused exactly as the local
   codec refuses non-canonical input (UVO-0002 §4): non-shortest integers,
   indefinite lengths, unsorted or duplicate keys, floats, forbidden tags, trailing
   bytes — each a refusal, never a normalisation.
- **NR-11** A frame **MUST** be bounded: declared string lengths **MUST** be
   bounded by `MAX_BYTES` and collection item counts by `MAX_ITEMS` (UVO-0002 §8),
   and nesting depth **MUST** be bounded at the transport boundary; a peer **MUST**
   refuse a frame that exceeds a bound rather than allocate it.
- **NR-12** Exactly one message **MUST** occupy one frame; a frame carrying more
   than one top-level CBOR value **MUST** be refused (UVO-0002 §4.6, C-9).

### 2.4 Synchronisation (not built)

- **NR-13** A peer that replays a transaction log **MUST** verify each
   transaction's signature and authority and re-apply it with the pure transition
   (`uvo_storage::Store::read_log` → `apply`); a transaction whose signature does
   not verify **MUST** be refused, and the log **MUST NOT** be accepted past it.
- **NR-14** A peer that accepts a snapshot **MUST** recompute its commitment
   (`State::commitment`) and **MUST** accept it only if the commitment equals a
   value it already trusts (`uvo_storage::Store::load_commitment`); a snapshot
   whose commitment does not match **MUST** be refused.
- **NR-15** A peer that has applied a transaction **MUST** record its `TxId` in
   `State::applied` and **MUST** refuse a second application (INV-12);
   synchronisation **MUST NOT** be a path that bypasses the `applied` set.
- **NR-16** Two peers that have applied the same ordered transactions **MUST**
   reach the same `State` and the same `State::commitment` (INV-05); a divergence
   **MUST** be treated as a protocol fault, never reconciled silently.

### 2.5 Partition protection (not built)

- **NR-17** A domain that permits more than one writer **MUST** run an ordering
   layer whose safety guarantee holds under partition — no two conflicting
   successors of one parent **MAY** both be final (the per-domain finality rule of
   UVO-0007, not a property of the transport).
- **NR-18** A transport **MUST NOT** present two conflicting finalised histories
   as both acceptable; where a partition heals, the domain's finality rule — not
   the transport — decides which history survives.
- **NR-19** Time **MUST** be a value carried in a message (a `timestamp` field),
   never a clock read; no rule in this document **MAY** consult a wall clock, and no
   state transition **MAY** read the network (INV-05).

## 3. Refusals

A conforming peer **MUST** refuse each row below with a typed refusal, and **MUST
NOT** degrade, queue or partially accept it.

| # | Refused input | Reason |
|---|---|---|
| R-1 | an application message from an unauthenticated peer | mutual authentication is a precondition (NR-5, NR-6) |
| R-2 | an authentication proof carrying only one half of the hybrid suite | suite 1 requires Ed25519 **and** ML-DSA-65 (NR-2) |
| R-3 | a replayed authentication message (challenge reused) | authenticators are single-use (NR-7) |
| R-4 | a frame that is not canonical CBOR | the wire bytes must equal the hashed bytes (NR-9, UVO-0002) |
| R-5 | a frame with non-shortest integers, indefinite lengths, unsorted/duplicate keys, floats, a forbidden tag, or trailing bytes | each is a codec refusal (NR-10) |
| R-6 | a frame exceeding `MAX_BYTES`, `MAX_ITEMS`, or the declared nesting bound | resource-exhaustion guard (NR-11) |
| R-7 | a frame carrying more than one top-level value | one message per frame (NR-12) |
| R-8 | a replayed transaction already in `State::applied` | INV-12 (NR-15) |
| R-9 | a snapshot whose commitment does not match a trusted value | the trust anchor is the commitment (NR-14) |
| R-10 | a transaction signed for another domain or chain | replay binding (INV-10, INV-12; UVO-0012 §8) |
| R-11 | a node whose claimed identity root does not match its device keys | NR-1, NR-5 |

## 4. Worked example

**A framed message and its identifier.** The message carries a UVO transaction —
here an `Unlock`. Because the frame is canonical CBOR, the bytes below are
simultaneously the wire bytes and the hashed bytes; the transaction id is SHA-256
over them.

Transaction (the exact fixture of the test `different_domains_change_the_id`,
`crates/uvo-transaction/src/lib.rs`):

```
domain    = DomainId([0x01; 32])
chain     = ChainId([0x01; 32])
timestamp = 0
nonce     = 0
body      = TxBody::Unlock { lock = LockId([0x01; 32]) }
signers   = []
```

Canonical encoding (`uvo_format::to_canonical`), 116 bytes, field by field:

```
a6                          map(6)
   01 5820 01…(32×01)        field 1: domain
   02 5820 01…(32×01)        field 2: chain
   0300                      field 3: timestamp 0
   0400                      field 4: nonce 0
   05 a2 0106 02 5820 01…(32×01)
                                          field 5: body = map(2){1: kind=6 (Unlock), 2: lock}
   0680                      field 6: signers = [] (array(0))
```

The full hex (concatenated, no newlines; each `5820` is followed by the 32 bytes
shown as `01…`):

```
a6015820010101010101010101010101010101010101010101010101010101010101010102582001010101010101010101010101010101010101010101010101010101010101010300040005a2010602582001010101010101010101010101010101010101010101010101010101010101010680
```

`Transaction::id` = SHA-256 of those 116 bytes:

```
211e0b6e479a584c280a20eda1dc4b49fdf013cf196874852221e2263e80cbbd
```

A conforming peer that receives this frame in a domain other than `[0x01;32]`
**MUST** refuse it (R-10), because the domain is inside the hashed body.

## 5. Testability

None of this is built, so the falsifier is stated as the **exact assertion a
future network test MUST make**, using primitives that already exist. The
network-layer suite is falsified (fails) if any of these does not hold:

- **Frame equality** — the bytes a peer signs and the bytes it sends are
   byte-identical: `to_canonical(msg) == wire_bytes`. Falsifier: mutate one byte of
   a valid frame and assert the peer refuses it (the codec already pins this with
   `single_byte_mutation_is_never_the_same_value`,
   `crates/uvo-format/tests/properties.rs`).
- **Message identity** — the id a peer computes over a received transaction equals
   `Transaction::id` of the sender's transaction. Falsifier: replay the §4 frame
   and assert the id is `211e0b6e…3e80cbbd`.
- **Refusal set** — each of R-1 … R-11 is refused with the named typed refusal; a
   peer that accepts any is non-conforming. R-4/R-5/R-6 reuse the frozen codec
   vectors in `conformance/vectors/rejections.json`.
- **Determinism across peers** — after applying the same ordered transactions, two
   peers report equal `State::commitment` (`crates/uvo-state/src/lib.rs`).
   Falsifier: apply two different orders and assert the commitments differ.
- **Log replay** — a peer that replays `Store::read_log`
   (`crates/uvo-storage/src/lib.rs`) reaches the same state as the writer.
   Falsifier: tamper with one transaction's signature and assert replay stops there
   (NR-13).

Until a network exists, the only runnable checks today are the local half —
`cargo run -p uvo-cli -- genesis` and
`node conformance/harness/run.mjs --require-complete` — which prove the primitives
(canonical encoding, ids, commitments, replay) every rule above relies on. They
prove nothing about a peer, because there is no peer.

---

## 6. Scope and honest status

`docs/00-master-plan.md` §5 places the network layer at **G7 — Network
foundation**: *"node identities, authenticated P2P, discovery, sync, partition
protection. *(Bring in consensus only AFTER G1–G6 are solid.)*"*

**G7 as a conforming peer is not built.** A foundation of it now exists (the `crates/uvo-transport` peer foundation and the `crates/uvo-hotstuff` commit-rule model, see *Build state* above), but no conforming peer does. The current system is a single local process:

- the engine (`uvo-execution::apply`) is a pure function that reads no network;
- persistence is a directory (`uvo-storage::Store`), not a peer;
- the only application is a CLI (`apps/uvo-cli`);
- `apps/uvo-node` exists, but only as a local loopback HTTP wrapper over the CLI —
   it is **not** a network node (it opens no transport, discovers no peer and runs
   no consensus).

`docs/limitations.md` states it directly:

> *No network. No deployed P2P transport, no dynamic discovery, no synchronisation
> protocol over a wire, no partition protection beyond a model.*
>
> A foundation of that layer now exists (`crates/uvo-transport`) and the protocol
> is named (HotStuff, GD-0019), but the peer this document requires is still
> absent.

Everything in §§8–12 below is therefore **specified, not built**. Nothing here is
an unfinished-work item hidden in prose; each section names the building blocks
that exist in the local engine and the parts that do not.

## 7. What the local engine already provides to a future network

The network layer is not written from nothing — the local engine already has the
primitives a synchronising peer needs, and they are the only ones:

| Primitive | Symbol | Purpose in a network |
|---|---|---|
| Canonical encoding | `uvo_format::to_canonical` / `from_canonical` | wire bytes equal hashed bytes; a peer can verify what it receives |
| Transaction identity | `uvo_transaction::Transaction::id` | a message carrying a transaction is self-describing and self-checking |
| State commitment | `uvo_state::State::commitment` | a 32-byte value two peers can compare to prove they agree on a whole state |
| Transaction log | `uvo_storage::Store::read_log` | a peer can replay transactions to rebuild a state |
| Snapshot + commitment | `Store::load_state`, `Store::load_commitment` | a peer can accept a state snapshot and check it against a commitment |

What is missing is the layer that carries these between machines. The primitives
are necessary and not sufficient.

## 8. Node identities (specified, not built)

A network node is itself an identity. The intended construction is to **reuse HIDE**
(`hide-identity`, pinned `0.10.0`, UVO-0004) rather than invent a node key scheme:

- a node identity is a hash-linked log of signed device events, stable across
  recovery (the same primitive that names an economic `EntityId`);
- a node's key material is the HIDE hybrid signature — **Ed25519 + ML-DSA-65**,
  both halves required;
- authentication between peers is a challenge–response in which each side proves
  possession of a device key whose log-root it claims.

**Not built.** There is no node key, no node log, no handshake. A decision the
standard still owes: whether a node identity is a *dedicated* identity distinct
from any economic identity, or may coincide with one (the security consequences
differ — a node key that is also a value-owning identity widens the blast radius
of a node compromise).

## 9. Authenticated peer-to-peer transport (specified, not built)

Requirements such a transport must meet:

1. **Mutual authentication** — both peers prove a HIDE identity before any
   application message; an unauthenticated peer is dropped, not degraded.
2. **Message integrity and framing** — every application message is a canonical
   CBOR frame (`uvo-format`), so the bytes a peer verifies are the bytes that were
   hashed and signed. A frame that is not canonical is refused, exactly as the
   codec refuses non-canonical input locally.
3. **Confidentiality and post-quantum readiness** — a transport key exchange
   should be hybrid (X25519 + ML-KEM-768, as HIDE uses), matching the
   post-quantum posture of the signature layer; a classical-only key exchange
   would be a downgrade relative to the rest of UVO.
4. **Bounded resource use** — declared lengths and nesting are bounded at the
   transport boundary, mirroring the codec's resource-exhaustion defences
   (RFC 8949 §10, UVO-0002).

**Not built.** No transport library is chosen, no framing is defined, no
handshake exists. A candidate direction (QUIC with a hybrid TLS 1.3 group) is a
research note, not a decision.

## 10. Discovery (specified; build: partial since 2026-12-17)

Three families exist; UVO commits to none:

- **Static peer list** — a federated profile names its peers explicitly. Simplest,
  and the only family consistent with a permissioned validator set.
- **Distributed hash table** — an open profile finds peers without a directory.
  Inherits the Sybil and eclipse-attack surface of DHTs (`docs/00-master-plan.md`
  §8 lists Sybil; the research dossier cites Heilman et al., *Eclipse Attacks on
  Bitcoin's P2P Network*, USENIX 2015).
- **Permissioned directory** — a signed, published set of peers.

**Build: partial (2026-12-17).** The **permissioned-directory** family now has a
coded, tested one-hop form: a bootstrap serves its signed world under
`JOIN_CONTEXT` and the joiner's three anchor checks pin the bootstrap's identity
(`crates/uvo-net/src/join.rs`, the *Build state* entry above). What remains
unchosen and uncoded is everything past the first hop: a second hop, a DHT, the
**static peer list** as a distributed mechanism and any Sybil-resistant open
method. The coupling named below still holds — an open discovery method without
Sybil resistance is an open invitation to eclipse — and so does the eclipse
caveat on the one hop that exists.

## 11. Synchronisation (specified; build: partial since 2026-12-17)

A joining or recovering peer must rebuild its view of a domain's state. The
existing design offers two mechanisms; the **first is now wired to a network**
(2026-12-17) and the second is not:

1. **Replay from the log.** A peer receives transactions, verifies each
   signature and authority, and re-applies them with the pure transition
   (`Store::read_log` → `apply`). Fully verifiable, linear in the history.
   **Built over the wire**: `crates/uvo-net/src/join.rs` serves the committed log
   on the joiner's request and the joiner replays it with
   `uvo_transport::sync::replay_log`, requiring the replayed state's commitment to
   equal the head the bootstrap declared; a mismatch is a typed `Refusal`
   (`tests/join.rs`). The catch-up is **from genesis** — no snapshot shortcut is
   served.
2. **Snapshot + commitment.** A peer receives a state snapshot
   (`State::from_bytes`) plus its commitment, and accepts it if the commitment
   matches a value it already trusts (`Store::load_commitment`). Fast, but the
   trust anchor — *which* commitment the peer may trust — is the open problem, and
   is exactly what a transparency service would supply (`docs/limitations.md`:
   no transparency service is operated). Still **not built over a wire**, and the
   trust anchor stays the open problem.

**Not built.** There is no peer protocol, no message for "send me your state",
no fork-choice or gap-filling rule. What exists is only the ability to encode,
commit and replay a state *locally*.

## 12. Partition protection (specified, not built)

Under a network partition, the danger is that the two sides each finalise a
conflicting successor of the same parent, and the conflict must later be resolved
without violating safety. This is a property of the **ordering layer** (UVO-0007):
only a BFT protocol's safety guarantee prevents two conflicting states from both
being final. There is no ordering layer, so there is nothing to protect against
today; the requirement is recorded here so that no future network is built without
it. **Not built.**

## 13. Why consensus and network are deliberately deferred

The master plan is explicit (`docs/00-master-plan.md` §5): *"Bring in consensus only
AFTER G1–G6 are solid."* The reasoning, stated as the project holds it:

1. **The transition function must be right before anything orders it.** A network
   duplicates and orders `F(S,T)=S'`; if `F` is wrong, the network faithfully
   replicates a wrong answer, and the bug is now a consensus bug. Determinism
   (INV-05), the twenty invariants, and the local engine come first.
2. **The launch gate is independence, not distribution.** The definition of done
   for Genesis is *≥ two independent implementations that accept the same valid
   vectors, reject the same invalid vectors, and produce identical results for the
   same transitions* (`docs/00-master-plan.md` §11). That gate is met — or not — on
   frozen conformance vectors, not over a network.
3. **The local registry is a legitimate, complete profile.** A bank, a device or a
single operator may run UVO as a local service with the guarantees of §7 and
   `finality.md` §2, and never need a network at all.

A network multiplies the failure surface; it must be added to a proven core, not
used to discover one.

## 14. Requirements the network layer must preserve (the acceptance test for G7)

When the network layer is built, it is correct only if all of the following still
hold across peers, verified by tests, not asserted:

- **Determinism** — two peers that apply the same ordered transactions reach the
  same `State` and the same `State::commitment` (INV-05).
- **The replay binding** — a transaction signed for `(domain, chain)` is never
  accepted in another domain or chain, on any peer (INV-10, INV-12; §3 of
  `domains.md`).
- **Domain separation** — an object is consumed in exactly one domain (INV-20).
- **Conservation** — an issue/transfer never changes the total supply of an asset
  class, on any peer (INV-01).
- **History integrity** — a peer cannot be fed a rewritten history without
  detection by a holder of an earlier commitment (INV-07).
- **Resource bounds** — an adversarial peer cannot exhaust a node's memory or CPU
  through declared lengths, deep nesting or message floods.

None of these is enforced over a network today, because there is no network.

## 15. Code map

| Concept | Symbol | State |
|---|---|---|
| Engine reads no network | `uvo_execution::apply` (pure) | built |
| Local persistence (not a peer) | `uvo_storage::Store` | built |
| The CLI application | `apps/uvo-cli` | built |
| `apps/uvo-node` | local loopback HTTP wrapper (not a network node) | built |
| Network node application | (none) | **not built** |
| Node identity / handshake | `uvo_transport::auth`, `stream::mutual_handshake` | **partial** (loopback) |
| Authenticated P2P transport | `crates/uvo-transport/src/stream.rs` | **partial** (loopback, not encrypted) |
| Discovery | `uvo_net::join::join` (one hop from a pinned bootstrap) | **partial** |
| Synchronisation protocol | `uvo_net::join::join` + `uvo_transport::sync::replay_log` (from genesis) | **partial** |
| Partition protection | (none) | **not built** |
