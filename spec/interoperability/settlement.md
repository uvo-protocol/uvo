# UVO-0012 — Settlement and atomic exchange

**Status: partial.** The replay binding to `(domain, chain, entrypoint)` is
implemented and covered by a test. Real **cross-party settlement is not
implemented**: there is no escrow, no conditional transfer between independent
parties, no atomic swap and no settlement into external rails. This document
specifies what exists, profiles the closest transport prior art, and states
plainly what is missing.

Related: `spec/consensus/domains.md` (UVO-0010, the domain boundary),
`spec/interoperability/cross-domain-finality.md` (UVO-0015, the finality proof a
settlement would need), `docs/invariants-status.md` (INV-06, INV-07, INV-10,
INV-12), `docs/limitations.md`.

---

## 1. What "settlement" means here

In UVO an **economic domain** is a separately-finalised economic space
(`docs/glossary.md`: *Domain* — value and authority do not silently cross between
domains, INV-10, INV-20). A **chain** is the ledger instance *inside* a domain.

**Settlement**, in the strict sense UVO aims for, is the point at which a value
object has *moved irrevocably* from one party to another and both parties agree
the move happened. Two properties matter, and they are different:

- **Atomicity** — a transfer either happens entirely or not at all; no partial
  state is observable.
- **Finality** — the move cannot be reversed or duplicated afterwards.

In the Genesis phase UVO demonstrates **atomicity inside one domain** and
**replay protection**, and it does **not** demonstrate cross-party settlement or
cross-domain finality.

## 2. What is implemented: atomic local settlement

- **Atomicity of a local transaction** is INV-06: `apply` builds `S'` completely
  before committing it to `S`, so an accepted transaction is all-or-nothing and a
  rejected one leaves `S` untouched. Enforced in `uvo-execution::apply`
  (`crates/uvo-execution/tests/invariants.rs`, `inv06_atomicity_positive` /
  `inv06_atomicity_negative`).
- **Single-spend per object** is INV-02: a finalized object leaves a spent
  tombstone, so the same object cannot be spent twice inside a domain
  (`inv02_double_spend_positive` / `inv02_double_spend_negative`).
- **No reuse of a finalized transaction** is INV-12: the engine keeps an
  `applied` set of transaction ids and refuses a transaction already applied
  (`inv12_replay_positive` / `inv12_replay_negative`).

This is *local* settlement: one writer, one domain, deterministic. It is the
foundation a cross-domain settlement would be built on, not the settlement
itself.

## 3. The replay binding to `(domain, chain, entrypoint)`

The threat is **replay across domains**: a transaction correctly signed for one
domain being replayed in another, or re-invoked under a different instruction.
UVO neutralises it structurally rather than with an extra check, by putting the
discriminating values *inside the bytes that are hashed and signed*.

**The mechanism.** A transaction identifier is the SHA-256 of the canonical
encoding of the whole `Transaction` body
(`crates/uvo-transaction/src/lib.rs`, `Transaction::id`):

```rust
/// The transaction identifier: SHA-256 over the canonical body.
pub fn id(&self) -> TxId {
    TxId::from_hash(uvo_crypto::sha256(&uvo_format::to_canonical(self)))
}
```

The canonical body is a six-field map (`Transaction`'s `Encode` impl), and the
fields are:

| Field | Value |
|---|---|
| 1 | `domain: DomainId` |
| 2 | `chain: ChainId` |
| 3 | `timestamp: u64` |
| 4 | `nonce: u64` |
| 5 | `body: TxBody` — the instruction and its arguments |
| 6 | `signers: Vec<SignerRef>` |

So:

- **`domain` and `chain` are inside the transaction id.** They are fields 1 and
  2 of the hashed map. A transaction signed for domain A produces a different
  id — and therefore a different signed pre-image — than the same transaction
  addressed to domain B. A signature over the id of the domain-A transaction
  does not verify against the domain-B id.
- **The `entrypoint` is the body.** The instruction to be executed is the
  `TxBody` variant (field 5) and is recovered by `TxBody::instruction()`
  (`Issue`, `Transfer`, `Delegate`, `RevokeMandate`, `BindIdentity`, `Lock`,
  `Unlock` — `crates/uvo-transaction/src/lib.rs`). Because the body is hashed,
  a transaction cannot be re-pointed at a different entrypoint: changing the
  instruction changes the id and breaks the signature.
- **The signature is outside the body.** Signatures are carried in
  `SignedTransaction` (`crates/uvo-transaction/src/lib.rs`), *outside* the hashed
  bytes, so the identifier never depends on the crypto layer — but the signature
  is taken *over* the identifier, so it transitively covers domain, chain, body
  and the whole economic content.

This binding is what the crate-level doc comment states:

> The identifier binds **everything** that matters — the domain, the chain, the
> logical time, the nonce and the body — so a signature over the identifier is a
> signature over all of it. That is the mechanism behind the replay binding to
> `(domain, chain, entrypoint)`… a transaction signed for one domain cannot be
> replayed in another, because the domain is inside the hashed bytes (INV-10,
> INV-12).

**Tested.** `different_domains_change_the_id`
(`crates/uvo-transaction/src/lib.rs`) builds two otherwise identical transactions
that differ only in `domain` and asserts `id_a != a.id()` with the message *"the
domain is inside the hashed bytes (replay binding)"*. Domain separation at the
engine level is INV-10 (`apply` domain gate); non-reuse of finalized transactions
is INV-12 (`State::applied`).

**What the binding does NOT do.** It prevents *replay of the same signed bytes
in a different domain or entrypoint*. It does **not** by itself tell a domain
that value on another domain is gone — that is the cross-domain duplication
problem (UVO-0015), and it is not solved by the binding alone.

## 4. Prior art: Interledger / ILPv4

**Interledger is the closest existing prior art for "economic domains connected
by an interoperability protocol".** UVO profiles it as the *transport* it would
interoperate with, and must state precisely where it stops.

*Architecture (VERIFIED from Interledger's own docs; see
`research/web-research.md` §5).* Layered like the internet:

```
Application (Open Payments, SPSP)
  → Transport (STREAM)
    → Interledger Protocol (ILP)
      → Link (e.g. ILP-over-HTTP)
        → Ledgers / payment systems   ← settlement happens OUTSIDE Interledger
```

Reference implementation: **Rafiki**.

*ILPv4.* A request/response protocol with three packet types — **Prepare**,
**Fulfill**, **Reject** (RFC-0027 in the Interledger RFC series). One aggregate
payment is split into many ILP packets; **connectors** (≡ routers) forward
packets and apply currency exchange. Multi-hop atomicity uses **Hashed-Timelock
Agreements (HTLA)**.

*What Interledger guarantees.* Routing of value across independent ledgers and
networks **without a single payment network**, with HTLA giving multi-hop
atomicity across the path of a single payment.

*What Interledger does NOT guarantee — the gap UVO must close.* **ILPv4 does not
enforce per-packet finality.** As of v4 the hashlocks are **not enforced by the
ledger**: participants use hashlocks to do *accounting with their peers*, and
that accounting ("in-flight balances") is **settled periodically, off-ledger**,
via on-ledger transfers or channel claims. In the words of the Interledger
documentation (VERIFIED, `research/web-research.md` §5), Interledger *"does not
provide final settlement per packet — it provides conditional forwarding with
optimistic accounting between peers who trust each other's settlement
engines."*

That is the precise boundary. Interledger moves value conditionally and settles
*net* positions between trusting peers; it does not, per transfer, prove that a
given value object is final on the source ledger and cannot be duplicated on the
destination. UVO's differentiation is exactly that guarantee, and it is specified
in UVO-0015 and **not built** (see below).

## 5. What is NOT implemented

Stated plainly, so no reader assumes more than the code provides:

- **No cross-party settlement.** There is no escrow, no conditional transfer, no
  atomic swap between two independent principals, and no dispute flow. The engine
  moves value under authority inside one domain; it does not broker an exchange
  between strangers.
- **No settlement into external rails.** There is no bridge to a banking rail or
  another chain and no ISO 20022 mapping in code. ISO 20022 is noted in the
  research as the *settlement-domain vocabulary* a future profile could map to
  (`research/web-research.md` §5); nothing is implemented.
- **No cross-domain move.** A transfer is gated to the object's own domain
  (INV-20, `apply_transfer` object-domain gate); the engine has no instruction
  that moves an object's value from one domain to another, and so no settlement
  between domains.
- **No finality proof between domains.** The binding in §3 is local and
  structural. The *proof of finality* that a cross-domain settlement would
  require is specified in UVO-0015 and not implemented.
- **No time source.** A trustworthy settlement timestamp is the caller's problem;
  `timestamp` is a transaction field and the engine reads no clock
  (`docs/limitations.md`).

The replay binding is the one part of this specification that is real today; keep
the two apart when reading the status line.

## 6. Conformance

The id derivation (SHA-256 over the canonical six-field transaction map) and the
replay-binding behaviour are frozen as vectors under `conformance/` and
reproduced by the independent implementation
(`node conformance/harness/run.mjs --require-complete`). A settlement layer built
on top must consume the same `TxId` derivation, not redefine it.
