# UVO-0015 — Cross-domain finality and duplication prevention

- **Identifier:** UVO-0015
- **Status:** specified, not built — this is a complete normative specification, not a description of running code. No per-domain finality proof, no finality bulletin, no cross-domain duplication guard and no cross-domain move instruction exist in the reference implementation. `apps/uvo-node` is a local wrapper, not a network node, and there is no network and no consensus, and the engine has no instruction that moves value from one domain to another. Every MUST below is a requirement on a future implementation.
- **Build state (2026-12-16, GD-0023):** the first clause is now code that crosses a **real connection**. `crates/uvo-net/src/cross_domain.rs` implements the section-4 proof shape (with the specification's worked example reproduced byte-for-byte), every section-3 refusal row reachable without a network, and a duplication guard keyed by the source object id; `crates/uvo-net/tests/wire_cross_domain.rs` sends the proof **and the source's applied log** over a loopback TCP connection, and the destination **re-executes the log** to rebuild the committed head itself — it never trusts the relayer's state bytes — then imports **once**, refuses the second claim as a **Duplicate** and refuses a log with the consuming transaction stripped. `spec/registry.json` moves UVO-0015 from `not built` to **`partial`** for exactly that reason. What stays absent is what the level-6 column names: a **signature** (this shape carries none, and section 3 forbids accepting a relayer's), verification **without reading the source's committed state** (no inclusion proof against a published head, no light client), a **finality bulletin**, and the **cross-domain move instruction** — so no value moves between domains, and every MUST below remains a requirement on a future implementation.
- **Normative:** yes — normative for any implementation that performs a cross-domain move. None exists today.
- **Scope:** the per-domain finality proof; the cross-domain duplication-prevention rule; the exact refusal when a source domain cannot prove finality.
- **Invariants it must preserve once built:** INV-02 (no double-spend), INV-07 (history integrity), INV-10 (domain separation), INV-12 (no reuse of finalized transactions), INV-20 (cross-domain asset migration consistency).
- **Code that exists (no network path):** `uvo-transaction` (`Transaction::id`), `uvo-state` (`State::commitment`, `State::applied`), `uvo-storage` (`Store::read_log`), `uvo-execution` (the object-domain gate). Nothing cross-domain.
- **Related:** `spec/interoperability/settlement.md` (UVO-0012, the replay binding), `spec/consensus/finality.md` (UVO-0007, finality inside one domain), `spec/consensus/domains.md` (UVO-0010), `docs/invariants-status.md`, `docs/limitations.md`.

---

## 1. Definitions

Every term used normatively below.

- **Economic domain** — a separately-finalised economic space (`DomainId`); value
  and authority do not silently cross between domains (INV-10, INV-20). See
  UVO-0010.
- **Source domain / destination domain** — for a given move, the domain that holds
  the object being proven final (**source**, call it A) and the domain that credits
  a claim on it (**destination**, call it B).
- **Finality (per domain)** — the condition under which a domain considers a
  transition irreversible; defined per profile in UVO-0007 §1. In Genesis there is
  a single writer and finality is trivial.
- **Finality proof** — a machine-checkable value by which a destination domain
  verifies, **without trusting the source operator** and without reading the
  source's whole history, that a named object is final on the source.
- **Finality bulletin** — an optional published set of a domain's finalized
  transitions for another party to read.
- **Cross-domain move** — a move of value from a source domain to a destination
  domain, composed of a **proof of finality** and a **duplication guard**, applied
  as one atomic construction.
- **Reversal** — a destination credits a value whose source-side "finality" was
  not final (a reorg, a withheld validium, a rollback).
- **Duplication** — a destination credits a value whose source-side object was
  never consumed, so it can be spent on the source **and** redeemed on the
  destination (or redeemed twice on two destinations).
- **Duplication guard** — a marker a destination records, keyed by the **source
  object id**, atomically with crediting the claim; the cross-domain analogue of
  the spent tombstone (INV-02).
- **Source object id** — the `ObjectId` whose finalization is proven.
- **Consuming transaction** — the source-domain transaction in which the object
  was consumed; named by its `TxId`.
- **Sequence** — the object's position in the domain's hash-linked history
  (`State.seq`; INV-07).
- **Built / not built** — *built* means the primitive exists and is tested in the
  local engine; *not built* means nothing implements it. Everything cross-domain in
  this document is **not built**.

## 2. Normative rules

The key words **MUST**, **MUST NOT**, **SHOULD** and **MAY** are to be interpreted
as described in RFC 2119. Every rule below is a requirement on a **future
implementation**; none is enforced today, because nothing cross-domain exists.

### 2.1 The per-domain finality proof (not built)

- **XR-1** A domain that is the source of a cross-domain move **MUST** be able to
  emit, for a finalized object, a finality proof that a different party can verify
  **without trusting the domain's operator** and without reading the domain's whole
  history.
- **XR-2** The proof **MUST** commit to all of: the **source domain id**, the
  **source chain id**, the **source object id**, the **consuming transaction id**,
  and the object's **position in the hash-linked history** (INV-07). The domain and
  chain binding **MUST** be the same binding the transaction id already provides.
- **XR-3** The proof **MUST** name the domain's **finality rule** — the machine-
  checkable condition under which the object is final — and the destination **MUST**
  recompute the commitment from that rule and accept only if it verifies. A
  signature by a relayer, a keeper or a message that merely asserts "final" **MUST
  NOT** be accepted as the proof.
- **XR-4** A domain that cannot state a machine-checkable finality rule **MUST NOT**
  be the source of a cross-domain move under this specification.

### 2.2 Cross-domain duplication prevention (not built)

- **XR-5** A destination **MUST** record a **duplication guard keyed by the source
  object id**, atomically with crediting the claim: it credits the claim **and**
  writes the guard in one transition, or it does neither.
- **XR-6** A second claim naming a source object already guarded **MUST** be
  refused — on the same destination, on another destination, or (as a spend) on the
  source domain. The object is consumed **once, globally**, not once per domain.
- **XR-7** The guard **MUST** be keyed by the **source object id**, not by a
  destination-local id, so the key is identical regardless of which destination
  tries to redeem the object.
- **XR-8** Writing the guard without crediting (which would lock value), or
  crediting without the guard (which would open the duplication hole), **MUST NOT**
  occur; neither obligation alone is a settlement (XR-5; UVO-0012 §2.1).

### 2.3 Refusal when a domain cannot prove finality (not built)

- **XR-9** A destination **MUST** refuse a cross-domain claim when the source
  domain presents **no** finality proof, when the proof **does not verify** against
  the source's published rule, or when the source object is **not final**.
- **XR-10** A destination **MUST** refuse a proof minted for one source domain (or
  chain) when it is presented as if for another — the domain and chain are inside
  the committed bytes (INV-10, INV-12).
- **XR-11** A destination **MUST NOT** accept a finality **assertion** (a trusted
  relayer, a keeper, an unsigned message) in place of a verifiable proof, and
  **MUST NOT** degrade to trusting the source operator when a proof is unavailable.

## 3. Refusals

A conforming destination **MUST** refuse each row below and **MUST NOT** credit on
any of them.

| # | Refused | Reason |
|---|---|---|
| R-1 | a cross-domain claim with no finality proof | XR-1, XR-9 |
| R-2 | a proof that does not verify against the source's published finality rule | XR-3, XR-9 |
| R-3 | a proof for a source object that is not final (reorg / rollback) | XR-9, closes reversal (§6) |
| R-4 | a proof for another source domain or chain | the domain/chain are inside the bytes (XR-10) |
| R-5 | a second claim naming an already-guarded source object | XR-6, closes duplication (§6) |
| R-6 | a guard written without crediting, or a credit without the guard | XR-5, XR-8 (must be atomic) |
| R-7 | a claim whose source domain states no machine-checkable finality rule | XR-4 |
| R-8 | a finality *assertion* (relayer/keeper) in place of a proof | XR-3, XR-11 |

## 4. Worked example

**A finality proof and its hash.** The proof is a canonical CBOR value
(`uvo_format::to_canonical`), so its bytes are its wire bytes and its hash is over
those bytes. Design (a five-field map):

```
{ 1: source_domain   (32-byte DomainId)
  2: source_chain    (32-byte ChainId)
  3: source_object   (32-byte ObjectId)
  4: consuming_tx    (32-byte TxId)      ← the tx that consumed the object
  5: seq             (uint, history position) }
```

Concrete instance — source domain `[0x10;32]`, source chain `[0x11;32]`, object
`[0xaa;32]`, consuming tx = the UVO-0008 §4 transaction id
`211e0b6e479a584c280a20eda1dc4b49fdf013cf196874852221e2263e80cbbd`, seq `1000`:

```
a5
  015820 1010…(32×10)                 source domain
  025820 1111…(32×11)                 source chain
  035820 aaaa…(32×aa)                 source object id
  045820 211e0b6e…3e80cbbd            consuming tx id
  051903e8                            seq = 1000
```

Full hex:

```
a5015820101010101010101010101010101010101010101010101010101010101010101002
582011111111111111111111111111111111111111111111111111111111111111110358
20aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa045820211e0b
6e479a584c280a20eda1dc4b49fdf013cf196874852221e2263e80cbbd051903e8
```

SHA-256 (the proof's id, `proof_id`):

```
376e4b2f8e5440344f3d250233216f4fccb050540535475db84fafdfe0c434d9
```

A destination B verifies the proof against A's published finality rule, and only
then (XR-3). Because `4` is the **consuming** transaction id (the object has left
the unspent set on the source), a proof whose consuming tx does not exist or does
not consume the object is falsified.

**The duplication guard.** B derives the guard key from the **source object id**
(field `3` above, `ObjectId([0xaa;32])`) and, in one transition, credits the claim
and inserts `ObjectId([0xaa;32])` into its guard set. A later claim naming the same
object — on B, or on any third domain D — finds the key present and is refused
(XR-6, R-5). The guard is the cross-domain analogue of the spent tombstone
(INV-02), keyed by the source object so the key does not vary by destination
(XR-7).

## 5. Testability

None of this is built, so the falsifier is the **exact assertion a future
interop test MUST make**, using primitives that already exist. The suite is
falsified (fails) if any of these does not hold:

- **Positive move.** A publishes the §4 proof for a consumed object; B verifies it
  against A's finality rule, credits once, and writes the guard. Assert: accepted,
  and `State::commitment` on B changes by exactly the credit.
- **Negative reversal.** A proof for a **non-final** (or reorged) source object is
  refused by B (R-3). Assert: a typed refusal, and B's state is unchanged.
- **Negative duplication.** After a move of object `o` from A to B, a second claim
  naming `o` — on B, or on a third domain D — is refused by the guard keyed by `o`
  (R-5). Assert: refused, no second credit.
- **Negative replay-across-domain.** A proof minted for one source domain is
  refused when presented as if for another (R-4); the domain is inside the
  committed bytes (INV-10, INV-12). Falsifier: recompute the proof id after
  changing field `1` and assert it differs.
- **Proof id vector.** The §4 proof id (`376e4b2f…e0c434d9`) **MUST** be
  reproducible by an implementation that follows `uvo_format::to_canonical`; the
  harness (`node conformance/harness/run.mjs --require-complete`) **MUST** keep the
  two implementations in agreement on canonical encoding.
- **Local primitives.** `Transaction::id` (consuming tx), `State::commitment` (the
  value a proof commits to) and `Store::read_log` (history replay that a verifier
  would use) already exist and are tested; the proof layer **MUST** reuse them
  rather than re-derive them.

None of these tests exists. They are the acceptance condition for moving this
document from **not built** to **specified** (done) and then **implemented**.

---

## 6. The problem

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

## 7. Why bridges die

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

## 8. Design

### 8.1 Foundation already in place (implemented)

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

### 8.2 Each domain publishes its finality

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

### 8.3 A cross-domain move requires a proof AND a duplication guard

A move of value from domain A to domain B is **two coupled obligations**, and
this specification requires both:

1. **Proof of finality (closes reversal).** B accepts a claim on the source
   object only when presented with a finality proof (§8.2) that B verifies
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

### 8.4 Why this differs from Interledger

Interledger (UVO-0012 §9) routes value conditionally across independent ledgers,
but as of v4 its hashlocks are **not enforced by the ledger** and net positions
are settled periodically **off-ledger** between peers who trust each other's
settlement engines. It therefore does **not** provide per-packet finality. UVO's
cross-domain rule replaces "trust the peer's settlement" with "verify the source
domain's finality proof and key a duplication guard to the source object" — a
strictly stronger obligation, and a strictly larger one to implement. On current
evidence, UVO is the one that is not built.

## 9. What is NOT built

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
