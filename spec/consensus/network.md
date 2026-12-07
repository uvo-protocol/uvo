# UVO-0008 — Network foundation

- **Identifier:** UVO-0008
- **Status:** **not built.** This is a research note. There is no transport, no discovery, no synchronisation and no partition protection. `apps/uvo-node` does not exist; the only application is `apps/uvo-cli`.
- **Scope:** the network layer the protocol will need — node identities, authenticated peer-to-peer transport, discovery, synchronisation, partition protection — written down now so the requirements are explicit, with each part marked built or not built.
- **Invariants it must preserve once built:** INV-05 (determinism), INV-07 (history integrity), INV-10 (domain separation), INV-12 (no reuse of finalized transactions).
- **Related:** UVO-0007 (`finality.md`), UVO-0010 (`domains.md`), `docs/00-master-plan.md` §5 (G7 "Network foundation") and §9, `docs/limitations.md`.

---

## 1. Scope and honest status

`docs/00-master-plan.md` §5 places the network layer at **G7 — Network
foundation**: *"node identities, authenticated P2P, discovery, sync, partition
protection. *(Bring in consensus only AFTER G1–G6 are solid.)*"*

**None of G7 is built.** The current system is a single local process:

- the engine (`uvo-execution::apply`) is a pure function that reads no network;
- persistence is a directory (`uvo-storage::Store`), not a peer;
- the only application is a CLI (`apps/uvo-cli`);
- there is no `apps/uvo-node`.

`docs/limitations.md` states it directly:

> *No network. No P2P transport, no discovery, no synchronisation, no partition
> protection. `apps/uvo-node` is not implemented in this phase.*

Everything in §§3–7 below is therefore **specified, not built**. Nothing here is
a "TODO" item hidden in prose; each section names the building blocks that exist
in the local engine and the parts that do not.

## 2. What the local engine already provides to a future network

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

## 3. Node identities (specified, not built)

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

## 4. Authenticated peer-to-peer transport (specified, not built)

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

## 5. Discovery (specified, not built)

Three families exist; UVO commits to none:

- **Static peer list** — a federated profile names its peers explicitly. Simplest,
  and the only family consistent with a permissioned validator set.
- **Distributed hash table** — an open profile finds peers without a directory.
  Inherits the Sybil and eclipse-attack surface of DHTs (`docs/00-master-plan.md`
  §8 lists Sybil; the research dossier cites Heilman et al., *Eclipse Attacks on
  Bitcoin's P2P Network*, USENIX 2015).
- **Permissioned directory** — a signed, published set of peers.

**Not built.** No discovery mechanism is chosen or coded, and the choice is
coupled to the admission model: an open discovery method without Sybil resistance
is an open invitation to eclipse.

## 6. Synchronisation (specified, not built)

A joining or recovering peer must rebuild its view of a domain's state. The
existing design offers two mechanisms, neither of which is wired to a network:

1. **Replay from the log.** A peer receives transactions, verifies each
   signature and authority, and re-applies them with the pure transition
   (`Store::read_log` → `apply`). Fully verifiable, linear in the history.
2. **Snapshot + commitment.** A peer receives a state snapshot
   (`State::from_bytes`) plus its commitment, and accepts it if the commitment
   matches a value it already trusts (`Store::load_commitment`). Fast, but the
   trust anchor — *which* commitment the peer may trust — is the open problem, and
   is exactly what a transparency service would supply (`docs/limitations.md`:
   no transparency service is operated).

**Not built.** There is no peer protocol, no message for "send me your state",
no fork-choice or gap-filling rule. What exists is only the ability to encode,
commit and replay a state *locally*.

## 7. Partition protection (specified, not built)

Under a network partition, the danger is that the two sides each finalise a
conflicting successor of the same parent, and the conflict must later be resolved
without violating safety. This is a property of the **ordering layer** (UVO-0007):
only a BFT protocol's safety guarantee prevents two conflicting states from both
being final. There is no ordering layer, so there is nothing to protect against
today; the requirement is recorded here so that no future network is built without
it. **Not built.**

## 8. Why consensus and network are deliberately deferred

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
   single operator may run UVO as a local service with the guarantees of §2 and
   `finality.md` §2, and never need a network at all.

A network multiplies the failure surface; it must be added to a proven core, not
used to discover one.

## 9. Requirements the network layer must preserve (the acceptance test for G7)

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

## 10. Code map

| Concept | Symbol | State |
|---|---|---|
| Engine reads no network | `uvo_execution::apply` (pure) | built |
| Local persistence (not a peer) | `uvo_storage::Store` | built |
| The only application | `apps/uvo-cli` | built |
| Node application | `apps/uvo-node` | **not built** |
| Node identity / handshake | (none) | **not built** |
| Authenticated P2P transport | (none) | **not built** |
| Discovery | (none) | **not built** |
| Synchronisation protocol | (none) | **not built** |
| Partition protection | (none) | **not built** |
