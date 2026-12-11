# UVO-0012 — Settlement and atomic exchange

- **Identifier:** UVO-0012
- **Status:** specified, partial — the replay binding to `(domain, chain, entrypoint)` is implemented and covered by a test; the **atomic local exchange** between independent principals is an engine instruction (`EXCHANGE`/`SWAP`, kind 10, GD-0006); and **escrow with a conditional release** is implemented as a **protocol layer over the instruction set** (`uvo-escrow`, §2.4) — no new instruction, no new wire discriminant and no new state field. Real **cross-party settlement into external rails, and escrow across domains, are not implemented**: each still needs a per-domain finality proof the counterparty can verify (SR-11). The normative text below is complete; the build column stays honest where the proof layer is not built.
- **Normative:** yes — normative for the parts marked *built*; the parts marked *not built* are requirements on a future settlement layer, not descriptions of code.
- **Scope:** what "settlement" means; atomic local settlement (all-or-nothing); the replay binding to `(domain, chain, entrypoint)`; the settlement finality predicate; what cross-party and cross-domain settlement still lack.
- **Invariants:** INV-06 (atomicity), INV-07 (history integrity), INV-10 (domain separation), INV-12 (no reuse of finalized transactions); touching INV-01, INV-02, INV-20.
- **Code:** `uvo-execution` (`apply`, `apply_transfer`, `RejectionCode`), `uvo-transaction` (`Transaction`, `Transaction::id`, `TxBody::instruction`), `uvo-state` (`State::applied`, `State::commitment`), `uvo-storage` (`Store::save_state`, `Store::load_commitment`), `uvo-escrow` (`Escrow`, `Plan`, `EscrowError`).
- **Related:** `spec/consensus/domains.md` (UVO-0010, the domain boundary), `spec/consensus/finality.md` (UVO-0007), `spec/interoperability/cross-domain-finality.md` (UVO-0015, the finality proof a settlement would need), `docs/invariants-status.md`, `docs/limitations.md`.

---

## 1. Definitions

Every term used normatively below.

- **Economic domain** — a separately-finalised economic space (`uvo_types::DomainId`); value and authority do not silently cross between domains (INV-10, INV-20). See UVO-0010.
- **Chain** — a ledger instance *inside* a domain (`uvo_types::ChainId`).
- **Settlement** — the point at which a value object has *moved irrevocably*
  from one party to another and both parties agree the move happened.
- **Atomicity** — a transfer either happens entirely or not at all; no partial
  state is observable.
- **Atomic exchange** — two or more coupled transfers that all commit or all
  fail; there is no intermediate state in which only one side has moved.
- **Finality (of a settlement)** — the move cannot be reversed or duplicated
  afterwards. *Final* is defined per profile in UVO-0007 §1; the local profile's
  rule is §2.3 below.
- **Replay binding** — the property that a transaction signed for one
  `(domain, chain, entrypoint)` cannot be replayed successfully in another,
  because all three are inside the bytes that are hashed and signed.
- **Entrypoint** — the instruction variant of a transaction: `TxBody::instruction()`
  ∈ {`Issue`, `Transfer`, `Delegate`, `RevokeMandate`, `BindIdentity`, `Lock`,
  `Unlock`, `Burn`, `Consume`, `Redeem`, `Exchange`}
  (`crates/uvo-transaction/src/lib.rs`).
- **TxId** — `Transaction::id`: the SHA-256 over the canonical body.
- **Transaction log** — the append-only record of transactions
  (`transactions.log`, `uvo_storage::Store::read_log`).
- **External rail** — a payment or settlement system outside UVO. ISO 20022 is
  the settlement-domain vocabulary such a profile would map to (§11) — a message
  scheme to express *into*, not a state model or a finality mechanism.
- **Escrow** — a hold of one value object for a payer until a condition
  resolves, released to a payee or returned to the payer (§2.4).
- **Escrow identity** — the single identity, derived deterministically from the
  escrow's parameters, that the engine authorises as the holder of the escrow's
  encumbrance and the delegate of the payer's release mandate (§2.4). The engine
  cannot see an *arbiter* or a *payee*; it sees only this identity.
- **Escrow deadline** — a caller-supplied logical tick after which only the payee
  may claim a still-open escrow; it is carried as a transaction `timestamp`, never
  read from a clock (§2.4, SR-13, SR-19).
- **Built / partial / not built** — status vocabulary used on every rule in §2.

## 2. Normative rules

The key words **MUST**, **MUST NOT**, **SHOULD** and **MAY** are to be interpreted
as described in RFC 2119. Each rule names its **build status**.

### 2.1 Atomic exchange: all-or-nothing (built, one domain)

- **SR-1** A transaction **MUST** apply as one transition: `apply` **MUST** build
  the whole successor state `S'` before committing it, and a rejected transaction
  **MUST** leave `S` unchanged (INV-06). **Built.**
- **SR-2** A transfer that would change the total of any asset class **MUST** be
  refused; conservation holds per asset class (INV-01). **Built.**
- **SR-3** A finalized object **MUST** be consumed at most once; a second spend of
  the same object **MUST** be refused (INV-02, spent tombstone). **Built.**
- **SR-4** A multi-input / multi-output transfer **MUST** be all-or-nothing across
  every input and output; no partially-applied transfer **MAY** be observable
  (INV-06 — the inputs and outputs are one `apply`). **Built.**
- **SR-5** An atomic exchange between two *independent principals* (escrow, an
  atomic swap, a conditional transfer) **MUST** be expressible as transitions that
  either all commit or none commit, and **MUST** carry the replay binding of §2.2.
  **Built** — the atomic *local* exchange is the `EXCHANGE` instruction (GD-0006):
  two legs commit together or the whole transition is refused; and escrow with a
  *conditional* release is the protocol layer of §2.4 (`uvo-escrow`). An exchange
  against an external rail is still not built.

### 2.2 The replay binding to `(domain, chain, entrypoint)` (built)

- **SR-6** A transaction **MUST** declare `domain` and `chain`, and both **MUST**
  be inside the hashed body; the `entrypoint` **MUST** likewise be inside the
  hashed body. **Built** — fields 1, 2 and 5 of the six-field map hashed by
  `Transaction::id` (`crates/uvo-transaction/src/lib.rs`).
- **SR-7** A signature **MUST** be taken over `Transaction::id`; a signature over
  the id of a transaction for one domain **MUST NOT** verify against the id of the
  same transaction addressed to another domain (or carrying another body).
  **Built.**
- **SR-8** A consumer **MUST** refuse a transaction whose `domain` differs from the
  target state's domain (INV-10, `RejectionCode::DomainMismatch`) and a transaction
  whose `TxId` is already in `State::applied` (INV-12, `RejectionCode::Replay`).
  **Built.**
- **SR-9** The id derivation **MUST** be SHA-256 over the canonical encoding of the
  whole body; a settlement layer **MUST** consume this `TxId` and **MUST NOT**
  redefine it. **Built** (frozen vector, §5).

### 2.3 The settlement finality predicate (built locally; not built cross-party)

- **SR-10** A move is *settled* for a party only when it is **final** under the
  party's profile rule (UVO-0007 §1) **and** the party holds evidence the move
  cannot be duplicated. **Built** for the local profile only (one durable write;
  `State::applied`; INV-12).
- **SR-11** A cross-party settlement **MUST** be finalised under a rule the
  *counterparty* can verify, not one the operator merely asserts. **Not built** —
  no such rule, proof or verifier exists.
- **SR-12** A settlement into an external rail **MUST** name its mapping (e.g. the
  ISO 20022 vocabulary) and **MUST** be a separate profile; the Genesis engine
  **MUST NOT** be assumed to reach any rail. **Not built.**
- **SR-13** Time **MUST** be the transaction's `timestamp` field — a value carried
  in the transaction — never a clock read; the engine has no clock and **MUST NOT**
  acquire one (INV-05).

### 2.4 Escrow and the conditional release (built, one domain)

An **escrow** holds one value object for a payer until a condition resolves. It
is a **protocol layer over the instruction set**: it adds no `TxBody` variant, no
wire discriminant and no state field, and every transaction it produces verifies
under `apply` unchanged.

- **SR-14** An escrow **MUST** be expressible using only the existing instruction
  set; a settlement layer **MUST NOT** require a new `TxBody` variant, a new wire
  discriminant or a new state field to offer one. **Built** — `uvo-escrow`
  composes `BindIdentity`, `Delegate`, `Pledge`, `Unlock` and `Transfer`.
- **SR-15** While an escrow is open its object **MUST** be unspendable by **both**
  the payer and the payee. The layer **MUST** enforce this by reading the object's
  **encumbrance**, never by trusting the caller; a submitted spend **MUST** be
  refused by the engine (`ObjectLocked`, INV-13). **Built** — the hold is a `Lock`
  whose holder is the escrow identity (`Pledge`), so `apply` refuses any transfer
  of the object. Because `TxBody::Lock` always records the object's **owner** as
  the holder, the holding primitive **MUST** be the encumbrance whose holder is a
  named counterparty with **no term** — `Pledge`.
- **SR-16** The actor the engine authorises **MUST** be a single identity derived
  deterministically from the escrow's parameters — the **escrow identity**. The
  protocol **MUST NOT** ask the engine to distinguish the *arbiter* from the
  *payee*: the engine enforces only that the escrow identity (the lock holder and
  the mandate delegate) signed. **Built**.
- **SR-17** Before the deadline an open escrow **MUST** be releasable to the payee
  or refundable to the payer only by the **arbiter**; at or after the deadline
  only the **payee** **MAY** claim it. The layer **MUST** refuse to produce a
  release, refund or claim that violates this rule, and **MUST** re-verify every
  leg through `apply` before returning it (INV-06): a plan one of whose legs would
  be refused **MUST NOT** be produced. **Built**.
- **SR-18** A closed escrow **MUST NOT** reopen. Once released, refunded or
  expired, no transition **MAY** be produced for it, and its escrow identity
  **MUST** be creatable at most once. **Built**.
- **SR-19** The deadline **MUST** be a caller-supplied logical tick carried as the
  `timestamp` of the transactions the plan emits; the layer **MUST NOT** read a
  clock and **MUST NOT** use randomness (INV-05, SR-9, SR-13). **Built**.
- **SR-20** Cross-domain escrow, and escrow against an external rail, **MUST**
  still present a per-domain finality proof the counterparty can verify
  (SR-10..SR-12). The escrow layer **MUST NOT** claim such a proof, and custody of
  the escrow identity's key **MUST** be named as a **trust assumption** of the
  profile — the engine enforces that the escrow identity signed, never who may
  wield it. **Not built** — this is the same proof layer SR-11 leaves open, so
  escrow across domains is **out of scope**.

The mechanism, in order: (1) bind the escrow identity; (2) the payer grants it a
`Transfer` mandate bounded to the object's asset, amount and the payee; (3) the
payer `Pledge`s the object to the escrow identity — the hold; (4) a release or
claim `Unlock`s the object and `Transfer`s it to the payee through the mandate;
(5) a refund or expiry `Unlock`s the object back to the payer.

## 3. Refusals

A conforming engine **MUST** refuse each row below with a typed rejection, and
**MUST NOT** partially apply it.

| # | Refused | Reason |
|---|---|---|
| R-1 | a transaction whose `domain` differs from the state domain | INV-10 (SR-8) |
| R-2 | a transaction whose `TxId` is already in `State::applied` | INV-12 (SR-8) |
| R-3 | a transaction that changes an asset class's total | INV-01 (SR-2) |
| R-4 | a second spend of a finalized object | INV-02 (SR-3) |
| R-5 | a transfer that cannot apply in full | INV-06 (SR-1, SR-4) |
| R-6 | a "settlement" asserted final on the operator's word alone | not a proof (SR-11) |
| R-7 | a settlement claiming an external rail without a named mapping | SR-12 |
| R-8 | a spend of an object held by an open escrow | INV-13 (SR-15) — `ObjectLocked` |
| R-9 | a release or refund by anyone other than the arbiter before the deadline, by the arbiter at or after it, or a claim before the deadline | SR-17 |
| R-10 | any transition on a closed escrow, or a second escrow reusing a bound escrow identity | SR-18 |

## 4. Worked example

**A replay-bound transaction id over `(domain, chain, entrypoint)`.** The base
transaction is the UVO-0008 §4 fixture: `domain = [0x01;32]`, `chain = [0x01;32]`,
`timestamp = 0`, `nonce = 0`, `body = Unlock { lock = [0x01;32] }`, `signers = []`.
Its 116-byte canonical body and full hex are in UVO-0008 §4.

| transaction | change vs base | `Transaction::id` |
|---|---|---|
| base | — | `211e0b6e479a584c280a20eda1dc4b49fdf013cf196874852221e2263e80cbbd` |
| domain variant | `domain = [0x02;32]` only | `2206e6ece6e61631b40e8262db455e2c0985ae5087c8f459f9f618372041b8fc` |
| entrypoint variant | body = `Lock { objects = [ObjectId([0x05;32])], reason = "hold", expires_at = None }` only | `54feef9ed0d56edd7c8582d392caeb162b82f915763cbc6549fb13fd18b84ade` |

Both variants produce a **different** id: the domain (field 1) and the entrypoint
(the body, field 5) are inside the hashed bytes, so a signature over the base id
does not verify against either variant (SR-6, SR-7). This is the replay binding in
one table.

**The settlement finality predicate (local profile).** After `Store::save_state`
returns `Ok`, the state's commitment is the predicate value: a party that holds a
commitment `H` from `Store::load_commitment` treats a move as settled **iff**
`state.commitment() == H` (and, in Genesis, exactly one writer exists). This is the
only predicate that holds today; the cross-party predicate of SR-11 is not built.

**An escrow and its release, in five transactions (§2.4).** Payer `P` escrows one
object `O` (1000) for payee `Y` with arbiter `A`, over escrow id `E_id`; the
derived escrow identity is `X`. The opening `Plan` is applied first, the release
`Plan` second.

| # | instruction | signers | effect |
|---|---|---|---|
| 1 | `BindIdentity { identity: X, … }` | `X` | `X` is registered (once) |
| 2 | `Delegate { mandate: P→X, Transfer, asset, limit 1000, recipient Y }` | `P` | `X` may pay `Y` this asset, at most 1000 |
| 3 | `Pledge { object: O, pledgee: X }` | `P` | `O` is held; holder `X`, no term |
| 4 | `Unlock { lock }` | `X`, `A` | the hold is removed |
| 5 | `Transfer { inputs: [O], outputs: [{ to: Y, amount: 1000 }] }` | `X`, `A` | `O` moves to `Y` through the mandate |

`apply` accepts all five. Transactions 4 and 5 act through the mandate of
transaction 2, so revoking that mandate makes a release plan **refuse to be
produced** rather than emit a leg the engine would reject (SR-17, INV-06).

## 5. Testability

- **Replay binding, runnable today.** `crates/uvo-transaction/src/lib.rs`
  (`different_domains_change_the_id`) mutates `domain` and asserts `id_a != a.id()`.
  A settlement test **MUST** extend this to the entrypoint: build two transactions
  that differ only in `TxBody` and assert their `id`s differ.
- **Id vectors.** The three ids in §4 **MUST** be reproducible by any implementation
  that follows `Transaction::id`; the conformance harness
  (`node conformance/harness/run.mjs --require-complete`) **MUST** keep the
  independent implementation in agreement. A settlement layer **MUST** consume this
  `TxId` derivation, not redefine it.
- **Atomicity.** `inv06_atomicity_positive` / `inv06_atomicity_negative`
  (`crates/uvo-execution/tests/invariants.rs`) **MUST** fail if `apply` mutates `S`
  before validating; any exchange committer **MUST** reuse that all-or-nothing
  property (SR-1, SR-4).
- **No-reuse.** `inv12_replay_positive` / `inv12_replay_negative` pin SR-8.
- **Replay across domains (future).** A test **MUST** present a transaction signed
  for domain A to a state in domain B and assert `RejectionCode::DomainMismatch`.
- **Escrow, runnable today.** `cargo test -p uvo-escrow` — every plan is applied
  through `uvo_execution::apply` and **MUST** be accepted. The seven behaviour
  tests (`crates/uvo-escrow/tests/escrow.rs`) each **MUST** fail if the rule they
  name breaks: release before the deadline, refund before the deadline, payee-only
  claim at the deadline, no reopen, the held object unspendable by either party, no
  plan whose leg would be refused, and determinism (same inputs → the same ids).
- **The hold is the engine's.** The refusal of a spend of a held object **MUST** be
  the engine's `ObjectLocked`, not a check the layer could forget (SR-15).

---

## 6. What "settlement" means here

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

## 7. What is implemented: atomic local settlement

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

## 8. The replay binding to `(domain, chain, entrypoint)`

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

## 9. Prior art: Interledger / ILPv4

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

## 10. What is NOT implemented

Stated plainly, so no reader assumes more than the code provides:

- **Escrow and the conditional release are built; cross-domain settlement is not.**
  An *atomic local exchange* between two independent principals is built
  (`EXCHANGE`, GD-0006), and escrow with a conditional release is built as a
  protocol layer over the instruction set (`uvo-escrow`, §2.4): the payer's object
  is held by a `Pledge` whose holder is a derived escrow identity, the arbiter
  releases or refunds before the caller-supplied deadline, and at or after it only
  the payee may claim. There is still no dispute flow, and the engine does not
  broker an escrow or an exchange **across domains or between strangers** — that
  still needs the per-domain finality proof of SR-11.
- **No settlement into external rails.** There is no bridge to a banking rail or
  another chain and no ISO 20022 mapping in code. ISO 20022 is noted in the
  research as the *settlement-domain vocabulary* a future profile could map to
  (`research/web-research.md` §5); nothing is implemented.
- **No cross-domain move.** A transfer is gated to the object's own domain
  (INV-20, `apply_transfer` object-domain gate); the engine has no instruction
  that moves an object's value from one domain to another, and so no settlement
  between domains.
- **No finality proof between domains.** The binding in §8 is local and
  structural. The *proof of finality* that a cross-domain settlement would
  require is specified in UVO-0015 and not implemented.
- **No time source.** A trustworthy settlement timestamp is the caller's problem;
  `timestamp` is a transaction field and the engine reads no clock
  (`docs/limitations.md`).

The replay binding is the one part of this specification that is real today; keep
the two apart when reading the status line.

---

## 11. ISO 20022 as a settlement vocabulary (not a state model)

Where a UVO settlement profile touches **real banking rails**, its transfer
semantics should map to **ISO 20022** — the ISO/TC 68 financial-messaging scheme,
*"a common platform for the development of messages"* for payments, securities and
cards, and the vocabulary cross-border and high-value payments are converging on
(for example `pacs.008`, the customer credit transfer).

**What ISO 20022 is, precisely.** It is a **message-semantics and syntax**
standard. It is **not** a state-transition model, and it provides **no finality
mechanism**: a well-formed `pacs.008` message says nothing about whether the value
it describes is final or duplicated. UVO therefore treats ISO 20022 as a
**settlement-domain vocabulary it can express *into*** — one target profile — and
never as UVO's core or as a source of its finality predicate (§2.3). ISO 20022's
applicability to **non-fiat / native** value is not standardised; UVO treats it as
one profile among others, and a settlement that claims an ISO 20022 mapping
**MUST** name that mapping explicitly (SR-12).

ISO 20022 is cited here as the settlement vocabulary. **No ISO 20022 mapping is
implemented** (see §10).
