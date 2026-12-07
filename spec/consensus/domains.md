# UVO-0010 — Economic domains and separation

- **Identifier:** UVO-0010
- **Status:** implemented — domain separation is enforced in code and covered by positive and negative tests.
- **Scope:** what a domain is; the chain inside a domain; the replay binding to `(domain, chain)`; an object's domain and the refusal to consume a foreign object; domain-scoped asset classes; what cross-domain movement still lacks.
- **Invariants:** INV-10 (economic domains are separated), INV-12 (no reuse of finalized transactions), INV-20 (cross-domain asset migration consistency); touching INV-14 (assets of different issuers are distinct).
- **Code:** `uvo-types` (`DomainId`, `ChainId`), `uvo-transaction` (`Transaction`, `Transaction::id`), `uvo-state` (`State.domain`), `uvo-execution` (`apply`, `apply_transfer`), `uvo-value` (`ValueObject.domain`, `AssetClass.domain`), `uvo-authority` (`Mandate.domain`).
- **Related:** UVO-0007 (`finality.md`), UVO-0008 (`network.md`), `docs/00-master-plan.md` §8, `docs/limitations.md`.

---

## 1. Definition

A **domain** is a **separately-finalised economic space**. `uvo_types::DomainId`
is a 32-byte identifier. Finality, authority and asset-class identity are all
*scoped to a domain*: a domain is the unit at which the state is authoritative and
at which "final" is decided (UVO-0007).

A **chain** (`uvo_types::ChainId`, also 32 bytes) is a *ledger instance inside a
domain*. One domain may run several chains; a chain is a further partition inside
the domain's economic space. Domain and chain together name the exact ledger a
transaction targets.

The glossary fixes the term: *"Domain (`DomainId`) — a separately-finalised
economic space. Value and authority do not silently cross between domains
(INV-10, INV-20)."*

## 2. What "separately-finalised" means

Two domains may reach finality by entirely different means: one may be a local
registry writing to a `uvo-storage::Store`, another a federated network running a
BFT protocol. UVO does not require them to share a mechanism; it requires them to
share *the object format and the transition rules*, so that value can be described
identically in both while remaining separate.

The authoritative state of a domain is a `uvo_state::State`, and that structure
carries its domain:

```rust
pub struct State {
    pub domain: DomainId,   // the domain this state belongs to
    // objects, assets, identities, mandates, locks, applied, seq …
}
```

Because `domain` is part of the `State`'s canonical encoding, two states from two
domains have different commitments even if everything else is identical.

## 3. The replay binding (INV-10, INV-12)

A transaction declares its domain and chain, and **both are inside the hashed
body**:

```rust
pub struct Transaction {
    pub domain: DomainId,
    pub chain: ChainId,
    pub timestamp: u64,
    pub nonce: u64,
    pub body: TxBody,
    pub signers: Vec<SignerRef>,
}

impl Transaction {
    pub fn id(&self) -> TxId {
        TxId::from_hash(uvo_crypto::sha256(&uvo_format::to_canonical(self)))
    }
}
```

`to_canonical` uses the deterministic CBOR profile (UVO-0002), so the id is a
SHA-256 over the byte-exact encoding of **domain, chain, timestamp, nonce, body
and signers**. Therefore:

- A signature over the id is a signature over the domain and chain.
- A transaction signed for domain **A** has an id that cannot be reproduced by any
  transaction in domain **B** unless the attacker also changes `domain` — which
  changes the id and therefore invalidates the signature.

This is the exact mechanism the interoperability specification requires: *bind
signatures to `(domain, chain, entrypoint)`*. UVO binds the domain and the chain
directly into the identifier; the `entrypoint` is the instruction variant (the
`TxBody` kind, `TxBody::instruction`), which is likewise inside the hashed body.

**INV-10 — enforcement.** `uvo-execution::apply` refuses a transaction whose
domain differs from the state's, before any other work:

```rust
if tx.domain != state.domain {
    return Err(Rejection::new(
        RejectionCode::DomainMismatch,
        "transaction domain does not match the state domain",
    ));
}
```

Tests: `inv10_domain_positive`, `inv10_domain_negative`
(`crates/uvo-execution/tests/invariants.rs`), status **tested**
(`docs/invariants-status.md`).

**INV-12 — enforcement.** Every applied transaction id is recorded in
`State.applied`; re-applying an id already in the set is refused with
`RejectionCode::Replay`:

```rust
let tx_id = tx.id();
if state.applied.contains(&tx_id) {
    return Err(Rejection::new(RejectionCode::Replay, "transaction already applied"));
}
```

Tests: `inv12_replay_positive`, `inv12_replay_negative`, status **tested**.

## 4. An object belongs to one domain (INV-20)

Every value object carries its domain, and so does the asset class it belongs to:

```rust
pub struct ValueObject {
    pub id: ObjectId,
    pub asset: AssetClassId,
    pub amount: Quantity,
    pub owner: EntityId,
    pub domain: DomainId,   // the domain the object lives in
    // lock, state, created_by, index …
}

pub struct AssetClass {
    pub id: AssetClassId,
    pub symbol: String,
    pub decimals: u8,
    pub issuer: Option<EntityId>,
    pub domain: DomainId,   // the domain the class lives in (INV-10)
}
```

**INV-20 — enforcement.** Inside `uvo-execution::apply_transfer`, each input
object is gated on its domain; a foreign object is refused:

```rust
if object.domain != state.domain {
    return Err(Rejection::new(
        RejectionCode::DomainMismatch,
        format!("object {input} belongs to another domain"),
    ));
}
```

An object therefore **cannot be consumed by another domain**: the only place an
object id enters a transfer is the `inputs` list of a transaction, and that
transaction is applied to exactly one `State`, whose domain must equal both the
transaction's and the object's. Tests: `inv20_cross_domain_positive`,
`inv20_cross_domain_negative`, status **tested**.

Mandates are domain-scoped too. `uvo_authority::Mandate` carries a `domain` field,
and `uvo-authority::evaluate` denies a request whose domain differs
(`DenyReason::DomainMismatch`, INV-10): authority granted for one domain does not
act in another.

## 5. Asset classes are domain-scoped

`AssetClass::derive_id` includes the domain in the tagged hash, so the same
symbol in two domains yields two different ids:

```rust
AssetClassId::from_hash(uvo_crypto::tagged_hash(
    b"UVO/1.0 asset-class",
    &[ symbol.as_bytes(), &decimals_bytes, &issuer_bytes, domain.as_bytes() ],
))
```

Consequences: two "USD" classes issued in two domains are **not** the same class
and are **not** fungible (INV-14 holds across a domain boundary, not just within
one). A party cannot pass off a domain-A asset as a domain-B asset by matching the
symbol.

## 6. Cross-domain movement — what is built, and what is not

**Built.** The replay binding of §3 and the object-domain gate of §4. These stop a
transaction being replayed into a foreign domain and stop a foreign object being
consumed. They are the parts of cross-domain safety that live inside one
transition.

**Not built.** There is no operation that moves an object from one domain's state
to another's, and no **per-domain finality proof**. In the current design a
cross-domain transfer is composed by hand from two independent finalisations:

1. In domain **A**: finalise a lock or a burn of the source object(s).
2. In domain **B**: finalise a matching issue or unlock to the recipient.

The step that a real bridge must add — a **proof that domain A actually finalised
the source side**, consumed by domain B before it releases value — **is not
implemented**. It is specified as a future component (UVO-0015,
`interoperability/cross-domain-finality.md`) and stated as absent in
`docs/limitations.md`:

> *No cross-domain finality proofs. … the replay binding to `(domain, chain,
> entrypoint)` **is** implemented … The finality **proof** between two independent
> domains is **not** implemented.*

This is deliberate to state loudly, because **cross-domain exchange is where every
bridge dies** (`docs/00-master-plan.md` §8): Ronin ≈ $625 M, Poly ≈ $611 M,
BNB Bridge ≈ $586 M, Wormhole ≈ $326 M. UVO's designed mitigation is *per-domain
finality proofs + cross-domain duplication prevention*; of those, the
duplication-prevention half (the replay binding) exists and the proof half does
not.

## 7. Code map

| Concept | Symbol | Where |
|---|---|---|
| Domain / chain identifiers | `DomainId`, `ChainId` | `crates/uvo-types/src/lib.rs` |
| Domain inside the hashed body | `Transaction.domain`, `Transaction.chain`, `Transaction::id` | `crates/uvo-transaction/src/lib.rs` |
| State belongs to a domain | `State.domain` | `crates/uvo-state/src/lib.rs` |
| Transaction-domain gate (INV-10) | `RejectionCode::DomainMismatch` in `apply` | `crates/uvo-execution/src/lib.rs` |
| Replay refusal (INV-12) | `RejectionCode::Replay`, `State.applied` | `crates/uvo-execution/src/lib.rs`, `crates/uvo-state/src/lib.rs` |
| Object belongs to a domain (INV-20) | `ValueObject.domain` gate in `apply_transfer` | `crates/uvo-value/src/lib.rs`, `crates/uvo-execution/src/lib.rs` |
| Domain-scoped asset class | `AssetClass.domain`, `AssetClass::derive_id` | `crates/uvo-value/src/lib.rs` |
| Domain-scoped authority | `Mandate.domain`, `DenyReason::DomainMismatch` | `crates/uvo-authority/src/lib.rs` |

## 8. Decisions the standard must still take

- **The cross-domain finality proof** — the format and verification of a proof that
  a source domain finalised a transition, so a destination domain can safely
  release matching value (UVO-0015). Not designed in detail, not built.
- **Who may stand up a domain** and how its object classes are named, so that
  domain separation is not defeated by colluding issuers choosing identical
  symbols. The hash of §5 makes accidental collisions impossible; it does not make
  *deliberate* impersonation impossible.
