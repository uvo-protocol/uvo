# UVO-0001 — The Value Model

- **ID:** UVO-0001
- **Status:** draft
- **Crate(s):** `uvo-types` (identifiers, quantities), `uvo-value`
  (`AssetClass`, `ValueObject`, `ObjectState`, `derive_object_id`)
- **Depends on:** UVO-0000
- **Invariants:** INV-01, INV-04, INV-07, INV-14, INV-15

## 1. The slogan equation

The concept expresses one act of value as the tuple

$$
E = (e,\ v,\ r,\ a,\ t,\ p,\ c)
$$

It is a **mnemonic for the instruction model**, not a formal definition. It names
the seven things a UVO instruction must be able to talk about; each maps onto a
concrete construct in the reference implementation. Read term by term:

| Term | Name | Means | In this protocol |
|---|---|---|---|
| $e$ | event | the transition being requested | a `uvo_transaction::Transaction` with a `TxBody` (Issue, Transfer, Delegate, RevokeMandate, BindIdentity, Lock, Unlock) |
| $v$ | value | how much, of what | a `uvo_types::Quantity` (exact `u128`) of a `uvo_value::AssetClass` |
| $r$ | rights | what the value object permits | ownership (`ValueObject.owner`) plus encumbrance (`ValueObject.lock`); the right to spend |
| $a$ | authority | who may perform $e$ | an `EntityId` that is the object's owner, the asset's issuer, or a delegate holding a `uvo_authority::Mandate` |
| $t$ | time | the logical instant $e$ is valid at | `Transaction.timestamp` and a mandate's `valid_from` / `expires_at` — a *field*, never a clock read |
| $p$ | policy | the rules that must hold for $e$ to pass | the invariants INV-01 … INV-20 and the mandate's `permissions` / `limit` / `recipients` |
| $c$ | context | the space $e$ happens in | a `DomainId` (a separately-finalised economic space, INV-10) and a `ChainId` (a ledger instance inside it) |

Nothing in the tuple is a float, a wall-clock, a pointer or a key. That absence
is deliberate and is what makes the transition deterministic (INV-05).

## 2. The value object

The unit of ownership is the **value object**. Its precise shape is
`uvo_value::ValueObject`:

| Field | Type | Meaning |
|---|---|---|
| `id` | `uvo_types::ObjectId` | the object's identity (derived, §3) |
| `asset` | `uvo_types::AssetClassId` | the asset class it belongs to |
| `amount` | `uvo_types::Quantity` | exact amount |
| `owner` | `uvo_types::EntityId` | the owning **identity** (never a device) |
| `domain` | `uvo_types::DomainId` | the domain it lives in (fixed at creation) |
| `lock` | `Option<uvo_types::LockId>` | an active encumbrance, if any (INV-13) |
| `state` | `uvo_value::ObjectState` | `Unspent` or `Spent` (the double-spend tombstone) |
| `created_by` | `uvo_types::TxId` | the transaction that created it |
| `index` | `u32` | this object's output index within `created_by` |

The asset class is `uvo_value::AssetClass { id, symbol, decimals, issuer,
domain }`. The **engine never sees `decimals`**: it is a display hint. The engine
compares and sums only `Quantity`.

## 3. Identifiers are derived, not chosen

No identifier in UVO is an opaque label an issuer may pick freely. Every id is
the **domain-separated hash** of the content it names, so two things collide only
if their content collides:

- **Object id** — `uvo_value::derive_object_id(asset, amount, owner, created_by,
  index)` = `tagged_hash("UVO/1.0 object", asset ‖ amount ‖ owner ‖ created_by ‖
  index)`. Because `index` is part of the preimage, two otherwise-equal outputs
  of one transaction never collide; because `created_by` is part of it, no issuer
  can mint a second object with the same id (INV-04). The output index is the
  disambiguator.
- **Asset-class id** — `uvo_value::AssetClass::derive_id(symbol, decimals,
  issuer, domain)` = `tagged_hash("UVO/1.0 asset-class", symbol ‖ decimals ‖
  issuer ‖ domain)`. Two classes with different issuers (or domains) are distinct
  ids, even with the same symbol (INV-14).
- **Mandate id** — `uvo_authority::Mandate::derive_id(body)` = `sha256(canonical
  MandateBody)`, i.e. the id is the hash of every field *except* `id` itself
  (the signature is not part of the id).
- **Transaction id** — `Transaction::id()` = the hash of the canonical body,
  which covers `domain` and `chain` (INV-07).

Consequence: an id is a **function of content**, so "which object is this" is
answerable from the object alone, and a name cannot be claimed by fiat.

## 4. Quantities are exact integers

`uvo_types::Quantity` is a newtype over `u128`. There is **no floating point**
anywhere in the type path, on purpose: a value protocol that cannot reproduce the
same number on two machines is not deterministic (INV-05) and not
binary-compatible (INV-15). Arithmetic is **checked, never wrapping**:

- `Quantity::checked_add` returns `Err(UvoError::QuantityOverflow)`, never a wrap.
- `Quantity::checked_sub` returns `Err(UvoError::QuantityUnderflow)`, never a
  negative — a quantity has no sign (INV-11).

Fractions are not representable; they are expressed by choosing a `decimals`
display scale or a finer asset class. A balance is a checked sum of a set of
objects (§ UVO-0001b, `State::balance_of`), so an "infinite" or "negative"
balance is not a state the type system can express.

## 5. What the value model does not say

- It does not name a currency: an asset class is a namespace, not a promise of
  monetary value (UVO-0000 §3, UVO-0011).
- It does not decide fungibility across domains: an object's `domain` is fixed at
  creation and cross-domain migration needs a specified proof (INV-20, UVO-0015).
- It does not carry rights beyond ownership and encumbrance; richer rights
  (lease, pledge, lend) are instructions in the registry (UVO-0005), expressed
  over the same object, several of which are **specified, not built**.

## References

- Object and asset-class types: `crates/uvo-value/src/lib.rs`
  (`ValueObject`, `AssetClass`, `ObjectState`, `derive_object_id`).
- Identifiers and quantities: `crates/uvo-types/src/lib.rs`
  (`EntityId`, `ObjectId`, `AssetClassId`, `DomainId`, `ChainId`, `MandateId`,
  `TxId`, `LockId`, `Quantity`).
- Mandate identity: `crates/uvo-authority/src/lib.rs` (`Mandate::derive_id`).
- State application of these ids: `crates/uvo-execution/src/lib.rs`
  (`apply_transfer`, `apply_issue`).
- Invariants: INV-01, INV-04, INV-07, INV-14, INV-15 in `docs/invariants-status.md`.
- Canonical bytes of every id: `spec/value/binary.md` (UVO-0002).
