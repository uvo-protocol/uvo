# UVO-0015 — Cross-domain finality and duplication prevention

**Status: not built.** This document is a specification, not a description of
running code. No per-domain finality proof, no finality bulletin, no cross-domain
duplication guard and no cross-domain move instruction exist in the reference
implementation. `apps/uvo-node` is not implemented, there is no network and no
consensus, and the engine has no instruction that moves value from one domain to
another. Everything below describes the design a future implementation must
satisfy.

Related: `spec/interoperability/settlement.md` (UVO-0012, the replay binding),
`spec/consensus/finality.md` (UVO-0007, finality inside one domain),
`spec/consensus/domains.md` (UVO-0010), `docs/invariants-status.md` (INV-02,
INV-07, INV-10, INV-12, INV-20), `docs/limitations.md`.

---

## 1. The problem

UVO is a *set of separately-finalised economic domains* (`docs/glossary.md`:
*Domain* — value and authority do not silently cross between domains; INV-10,
INV-20). Separation is a feature: a bank's domain and a public network's domain
each finalise on their own terms and neither can rewrite the other.

Separation creates the hardest problem in the whole protocol: **how does domain B
come to believe that a value object on domain A is final, and gone, so that B can
credit a claim on it without the object later being used again on A?** Get this
wrong and the same asset is spent on both sides — the failure mode that has
destroyed every large bridge.

Two failure classes must both be closed:

1. **Reversal** — B credits a value whose A-side "finality" was not, in fact,
   final (a reorg, a withheld validium, a rollback).
2. **Duplication** — B credits a value whose A-side object was never consumed, so
   it can be spent on A and redeemed on B (or redeemed twice on two destinations).

Solving only the first (a signature, a trusted relayer) leaves the second open,
and vice versa. A correct design closes both **in one atomic construction**.

## 2. Why bridges die

Cross-domain exchange is where every large bridge has failed. The recorded
losses (`docs/00-master-plan.md` §8) make the point that this is not a
hypothetical risk:

| Bridge | Loss | Class |
|---|---|---|
| Ronin | $625M | key/validator compromise — a signature that "proved finality" was forged |
| Poly | $611M | verification gap between on-chain proof and off-chain keeper |
| BNB | $586M | forged proof accepted by the verifier |
| Wormhole | $326M | malformed/forged message accepted as a valid attestation |

Read as UVO threats, the four are variations of the **same** mistake: the
receiving side trusted an **assertion** of what happened on the source side —
a signature, a keeper, a message — instead of a **proof** it could verify
against the source domain's own finality rule, and none of them had a
**duplication guard bound to the source object**. Attackers did not break the
cryptography; they fed the verifier a statement it could not falsify.

UVO's position follows: a cross-domain move MUST carry a **proof of finality**
that the destination verifies against the source domain's published rule, and
MUST be gated by a **duplication guard keyed by the source object id**. Trusting
a peer's assertion is not permitted by this specification.

## 3. Design

### 3.1 Foundation already in place (implemented)

The local half is real and is what a cross-domain proof would be built on:

- **Deterministic, hash-linked identity of a transaction.** A transaction id is
  SHA-256 over the canonical body, which contains the domain and the chain
  (`crates/uvo-transaction/src/lib.rs`, `Transaction::id`; fields 1 and 2 of the
  hashed map). The id commits to *which domain and chain* produced it (INV-07),
  so a proof can name an object and a domain unambiguously.
- **Spent tombstones within a domain.** A finalized object leaves a spent marker,
  so it cannot be spent twice inside its domain (INV-02).
- **A domain gate on transfer.** The engine refuses to move an object outside its
  domain (INV-20, `apply_transfer` object-domain gate), and the domain is part of
  the hashed id (INV-10), so a transaction for one domain cannot be replayed in
  another (INV-12, the replay binding in UVO-0012).

What is missing is the *connection*: no component publishes a domain's finality,
none consumes it, and nothing guards a value object against being claimed on a
second domain.

### 3.2 Each domain publishes its finality

A domain MUST be able to publish, for any finalized object, a **finality proof**
that a different party can verify **without trusting the domain's operator** and
without reading the domain's whole history.

The proof commits to:

- the **source domain id** and **chain id** (so it cannot be replayed in another
  domain — the same binding the transaction id already provides);
- the **source object id** (`ObjectId`) whose finalization is proven;
- the **transaction id** in which that object was consumed, and its position in
  the domain's hash-linked history (INV-07);
- the domain's **finality rule** — the stated, verifiable condition under which
  the domain considers the object final (this is the per-domain "consensus"
  property from `spec/consensus/finality.md`; in Genesis there is a single writer
  and finality is trivial, which is why none of this is exercised).

The proof is a **proof**, in the sense the bridges above lacked: the destination
recomputes the commitment from the source domain's published finality rule and
accepts it only if it verifies. A signature by a relayer is not the proof; a
message that merely asserts "final" is not the proof.

> A domain that cannot state a machine-checkable finality rule cannot be a source
> of a cross-domain move under this specification.

### 3.3 A cross-domain move requires a proof AND a duplication guard

A move of value from domain A to domain B is **two coupled obligations**, and
this specification requires both:

1. **Proof of finality (closes reversal).** B accepts a claim on the source
   object only when presented with a finality proof (§3.2) that B verifies
   against A's published rule. If A's object is not final, or the proof does not
   verify, B rejects.

2. **A duplication guard keyed by the source object id (closes duplication).**
   B records, atomically with crediting, a marker keyed by the **source object
   id**. The guard is *keyed by the source object*, not by a destination id, so it
   is the *same key* regardless of which domains try to redeem the object. A
   second claim naming the same source object — on B, on C, or the same object
   reused on A — is refused. This is the cross-domain analogue of the spent
   tombstone (INV-02): the object is consumed **once, globally**, not once per
   domain.

The two are **atomic**: B credits the claim *and* writes the guard in one
transition, or it does neither. Writing the guard without crediting would lock
value; crediting without the guard would open the duplication hole. Neither
obligation alone is a settlement.

### 3.4 Why this differs from Interledger

Interledger (UVO-0012 §4) routes value conditionally across independent ledgers,
but as of v4 its hashlocks are **not enforced by the ledger** and net positions
are settled periodically **off-ledger** between peers who trust each other's
settlement engines. It therefore does **not** provide per-packet finality. UVO's
cross-domain rule replaces "trust the peer's settlement" with "verify the source
domain's finality proof and key a duplication guard to the source object" — a
strictly stronger obligation, and a strictly larger one to implement. On current
evidence, UVO is the one that is not built.

## 4. What is NOT built

Restating the status without decoration:

- **No finality proof exists.** A domain cannot today emit a verifiable proof of
  an object's finality; there is no proof format, no verifier and no test.
- **No finality bulletin / publication.** No component publishes a domain's
  finalized history for another party to read.
- **No duplication guard.** There is no cross-domain structure keyed by source
  object id. The spent tombstone is **within a domain** (INV-02); nothing prevents
  the same value object being claimed on a second domain, because there is no
  second domain to claim it on yet.
- **No cross-domain move instruction.** The instruction registry has no
  instruction that transfers value between domains; a transfer is confined to the
  object's own domain (INV-20).
- **No network, no consensus.** With no peers and no network (`docs/limitations.md`:
  *No consensus*, *No network*), a cross-domain proof has no channel to travel on
  and no independent domain to verify against. The whole layer is inert until
  those exist.
- **No external-domain finality adapter.** Nothing reads a non-UVO domain's
  finality rule (e.g. a chain's reorg/finality rule); `cross-repo-docs/` and
  `research/web-research.md` note the adapter as future work only.

The replay binding in UVO-0012 is the only piece of this family that runs today;
it is local and does not, by itself, prevent cross-domain duplication. Do not
read one as the other.

## 5. Tests a future implementation must pass

For the ripple to be closed, a build of this layer must demonstrate at least:

- a **positive** cross-domain move: A publishes a finality proof for a consumed
  object; B verifies it, credits once, and writes the guard — accepted;
- a **negative reversal** case: a proof for a **non-final** (or reorged) source
  object is refused by B;
- a **negative duplication** case: after a successful move of object `o` from A
  to B, a second claim naming `o` — on B, or on any third domain — is refused by
  the guard keyed by `o`;
- a **negative replay-across-domain** case: a finality proof minted for one source
  domain is refused when presented as if for another (the domain is inside the
  committed bytes; INV-10/INV-12).

None of these tests exist. They are stated here as the acceptance condition for
moving this document from **not built** to **specified** and then **implemented**.
