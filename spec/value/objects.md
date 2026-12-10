# UVO-0006 — Value objects: identity, rights, encumbrance, owned vs shared

| | |
|---|---|
| **ID** | UVO-0006 |
| **Title** | Object identity, the owned-vs-shared decision, rights and encumbrance |
| **Status** | implemented |
| **Normative** | yes |
| **Depends on** | UVO-0001 (value model), UVO-0002 (canonical binary), UVO-0003 (identity) |
| **Code** | `crates/uvo-value`, `crates/uvo-ownership`, `crates/uvo-state` |
| **Invariants** | INV-02 (no double-spend), INV-04 (no unauthorized issuance), INV-13 (locks), INV-14 (asset distinctness), INV-20 (cross-domain) |

## 1. Scope

This document defines the **value object** — the unit of ownership in UVO — and
fixes four things that must not be left implicit:

1. how an object's identifier is **derived** (never chosen);
2. the **state** of an object and the double-spend tombstone;
3. the **rights** an owner holds and the **lock/encumbrance** that can suspend
   them;
4. the **owned vs shared** decision: which object classes are owned and which
   transitions therefore require ordering.

The value model `E = (e, v, r, a, t, p, c)` and the value object are introduced
in UVO-0001; this document is the object-level refinement of that model.

## 2. The value object

A `ValueObject` is an amount of exactly one asset class, owned by exactly one
identity, spendable exactly once (`uvo_value::ValueObject`):

| Field | Type | Meaning |
|---|---|---|
| `id` | `ObjectId` | the derived identifier (§4) |
| `asset` | `AssetClassId` | the asset class the amount belongs to (§3) |
| `amount` | `Quantity` | the exact amount (`u128`, never a float) |
| `owner` | `EntityId` | the owning identity — **never a device** (UVO-0003) |
| `domain` | `DomainId` | the domain the object lives in (INV-10, INV-20) |
| `lock` | `Option<LockId>` | an encumbrance, when present (§7, INV-13) |
| `state` | `ObjectState` | `Unspent` or `Spent` (§5) |
| `created_by` | `TxId` | the transaction that created it |
| `index` | `u32` | the output index within that transaction |

The object is canonical CBOR (UVO-0002): a 9-pair map with integer keys
`1..=9`, exactly one encoding per value. `index` is read as an unsigned integer
and refused above `u32::MAX` (`Malformed("object index out of range")`).

The owner is an **identity** (`EntityId`), never a device. That is what makes
recovery work: replacing every device of an identity leaves every object's
owner field untouched, so ownership survives recovery (INV-18). A device acts;
it never owns (UVO-0003, `docs/glossary.md`).

An object is **spendable** exactly when it is unspent **and** unlocked:

```rust
pub fn is_spendable(&self) -> bool {
    self.state == ObjectState::Unspent && self.lock.is_none()
}
```

## 3. The asset class

An `AssetClass` (`uvo_value::AssetClass`) is the namespace that decides which
quantities are comparable. Two objects of different asset classes are **never**
fungible, even when the issuer is the same (INV-14).

| Field | Type | Meaning |
|---|---|---|
| `id` | `AssetClassId` | the derived identifier (§4.2) |
| `symbol` | `String` | a short human symbol (e.g. `TEST`, `EUR`) — **not** the identity |
| `decimals` | `u8` | display precision; the engine never sees it |
| `issuer` | `Option<EntityId>` | the issuing identity, when issued |
| `domain` | `DomainId` | the domain the class lives in (INV-10) |

The class is a 5-pair canonical map (keys `1..=5`). Registration of a class is a
**governance action**, not a transaction (`State::register_asset`). `decimals`
and `symbol` are presentation data; identity is `id` alone.

## 4. Object identity is derived, not chosen

### 4.1 The object id

An `ObjectId` is the domain-separated hash of the output that produces it
(`uvo_value::derive_object_id`):

$$
\text{ObjectId} = \text{tagged\_hash}\big(\texttt{"UVO/1.0 object"},\ [\ \text{asset},\ \text{amount},\ \text{owner},\ \text{created\_by},\ \text{index}\ ]\big)
$$

The hash is `uvo_crypto::tagged_hash`, an unambiguous, domain-separated
SHA-256: it hashes a big-endian `u64` length prefix followed by the domain tag,
then for each part a big-endian `u64` length prefix followed by the part's
bytes. Length-prefixing makes `("ab","c")` and `("a","bc")` hash differently,
and the tag keeps an object id from colliding with any other derivation. The
exact preimage is:

```
SHA-256(
    u64_be(14) ‖ "UVO/1.0 object"
  ‖ u64_be(32) ‖ asset          // AssetClassId bytes
  ‖ u64_be(16) ‖ amount_be      // Quantity as 16-byte big-endian u128
  ‖ u64_be(32) ‖ owner          // EntityId bytes
  ‖ u64_be(32) ‖ created_by     // TxId bytes
  ‖ u64_be(4)  ‖ index_be       // u32 output index, big-endian
)
```

Consequences (this is what INV-04 rests on):

- **Two different outputs cannot collide.** Two outputs identical in
  `(asset, amount, owner, created_by)` are separated by `index`; the test
  `object_ids_are_derived_and_distinct` pins that a different `index` yields a
  different id.
- **No issuer can mint a second object with the same id.** The id is a function
  of the creating transaction and output position, so a "second object with the
  same id" would have to be the same output of the same transaction. Issuance
  is bounded by INV-04 and by the derived-id rule together.
- **The id is not chosen.** No field of any instruction is an object id supplied
  by the caller for a *new* object; the id is recomputed from the output, and a
  mismatch is a rejection.

### 4.2 The asset-class id

`AssetClass::derive_id` fixes the class identity with the tag `"UVO/1.0
asset-class"` over `(symbol, decimals, issuer, domain)`:

```
SHA-256(
    u64_be(19) ‖ "UVO/1.0 asset-class"
  ‖ u64_be(len(symbol)) ‖ symbol
  ‖ u64_be(1)  ‖ decimals            // one byte
  ‖ u64_be(32) ‖ issuer_bytes        // EntityId, or 32 zero bytes when None
  ‖ u64_be(32) ‖ domain              // DomainId bytes
)
```

When `issuer` is `None`, the issuer part is 32 zero bytes; because a real
`EntityId` is a 32-byte value that is never all-zero for a live identity, an
unissued class cannot be confused with one issued by the all-zero identity, and
the length prefix keeps fields from shifting.

### 4.3 The lock id

`Lock::derive_id` fixes the lock identity with the tag `"UVO/1.0 lock"` over the
covered objects, the holder, the reason and a nonce:

```
SHA-256(
    u64_be(12) ‖ "UVO/1.0 lock"
  ‖ u64_be(32) ‖ object_0 ‖ … ‖ u64_be(32) ‖ object_n   // one part per covered object
  ‖ u64_be(32) ‖ holder                                  // EntityId
  ‖ u64_be(len(reason)) ‖ reason
  ‖ u64_be(8)  ‖ nonce_be                                // u64 big-endian
)
```

The `nonce` makes two otherwise identical locks distinct (the test
`lock_ids_are_derived_and_distinct` pins it), and the per-object length prefixes
keep a lock over `[a,b]` from colliding with one over a single object whose
bytes concatenate the two.

## 5. Object state and the double-spend tombstone

Every object is in exactly one of two states (`uvo_value::ObjectState`):

| Variant | Code | Meaning |
|---|---|---|
| `Unspent` | `0` | available to be consumed |
| `Spent` | `1` | already consumed by a finalized transaction |

`ObjectState` encodes as a canonical unsigned integer (`0` / `1`); any other
code is `Malformed("unknown ObjectState")`.

**Spent objects are never removed.** `State.objects` is a `BTreeMap<ObjectId,
ValueObject>` that holds *every* object the domain has ever seen, spent ones
included — the *double-spend tombstone*. When a transfer is applied, each input
object's `state` is set to `Spent` (it stays in the map); a later attempt to
spend it is refused, because the engine requires every input to be `Unspent`:

```
if object.state != ObjectState::Unspent { reject("object {input} is already spent") }
```

This is INV-02, enforced in `uvo_execution::apply_transfer` and tested by
`inv02_double_spend_positive` / `inv02_double_spend_negative`. It has two
properties that removing spent objects would break:

- **A targeted second spend is refused deterministically**, with the object's
  identity still resolvable — the tombstone is the evidence that it was spent.
- **Balances and supply ignore spent objects.** `State::balance_of` and
  `State::total_supply` sum only objects whose `state == Unspent`, so
  conservation (INV-01) and supply accounting (INV-19) are computed on the live
  set, while the tombstone preserves the history.

Atomicity (INV-06) means the marking happens only if the **whole** transaction
validates: on any failure the tentative next state is discarded, so a
still-unspent input of a rejected transaction is not marked (the test at
`crates/uvo-execution/tests/invariants.rs:305` pins exactly this).

## 6. Rights

Ownership confers a set of rights over an object (`uvo_ownership::Right`). The
rights are a canonical enumerated code:

| Right | Code | Meaning |
|---|---|---|
| `Transfer` | `0` | move the object to another owner |
| `Consume` | `1` | consume (burn) the object |
| `Encumber` | `2` | place a lock on the object |
| `Redeem` | `3` | redeem a claim the object represents |
| `Issue` | `4` | issue more of the asset class |

Any other code is `Malformed("unknown Right")`.

A right is held by an **identity** (the object's `owner`) or exercised by a
**delegate** acting under a signed `Mandate` (UVO-0009); it is never implicit
and never granted to a model. In the Genesis phase the engine enforces the
rights it implements — `Transfer` and `Encumber` over an owned object, `Consume`
(the `CONSUME` instruction, authorised by the owner, GD-0004), and `Issue` gated
on the asset-class issuer (INV-04). `Redeem` is implemented by the `REDEEM`
instruction (GD-0005): it is authorised **jointly** by the object's common owner
(the `Redeem` right) and the asset-class issuer (who honours the claim), and the
class MUST declare an issuer.

## 7. Lock and encumbrance model

A `Lock` (`uvo_ownership::Lock`) is an encumbrance that **suspends the transfer
right** over a set of objects (INV-13):

| Field | Type | Meaning |
|---|---|---|
| `id` | `LockId` | the derived identifier (§4.3) |
| `objects` | `Vec<ObjectId>` | the objects the lock covers |
| `holder` | `EntityId` | who placed the lock (an identity) |
| `reason` | `String` | free text, **never interpreted by the engine** |
| `expires_at` | `Option<u64>` | optional logical expiry; `None` = until explicitly unlocked |

The lock is a 5-pair canonical map (keys `1..=5`). Only its **existence** and
its activity window matter to the engine; `reason` is opaque. A lock is active
while `now < expires_at`, or indefinitely when `expires_at` is `None`:

```rust
pub fn is_active(&self, now: u64) -> bool {
    match self.expires_at {
        Some(expiry) => now < expiry,
        None => true,
    }
}
```

`now` is the transaction's logical `timestamp` field — the engine has no clock
(UVO-0005b); a `Lock` placed with an expiry does not itself read time.

The lock is the mechanism behind `Lock` / `Unlock` instructions. `apply_transfer`
refuses to use a locked object as an input, and `apply_lock` / the unlock path
maintain `State.locks`. Because `is_spendable` requires `lock.is_none()`, an
encumbered object cannot take part in a transfer even if it is unspent. This is
INV-13, tested by `inv13_locks_positive` / `inv13_locks_negative`.

## 8. The owned-vs-shared decision

This is the single choice that sets the performance and threat profile of a
UVO deployment, and it must be stated per object class rather than implied (see
`docs/00-master-plan.md`, §"Owned vs shared objects").

The distinction is Sui's. Sui separates **owned** objects — objects only their
owner may use, whose transactions need **no global consensus** and execute in
parallel — from **shared** objects — objects anyone may access, whose
transactions **do** require consensus ordering. UVO adopts the same
distinction and applies it to its object classes:

| Object class | Owned / Shared | Why |
|---|---|---|
| `ValueObject` | **Owned** | a value object has exactly one owner; only that owner's — or a mandate's — authority can move it. Contention on the single object is resolved by the owner rule plus the spent/lock tombstone, not by a global order. |
| `Lock` | **Owned** | placed by a single holder over objects it already controls; no third party can change it. |
| `Mandate` | **Owned** | created by its principal; only the principal (grant/revoke) and the named delegate (act within scope) affect it. |
| Asset-class registry / domain governance | **Shared** | any number of participants register asset classes and change parameters into one registry that everyone reads; the outcome depends on who wrote first, so it needs one canonical order. |
| Cross-domain transfer boundary | **Shared** | a transition that moves value between two separately-finalised domains depends on **both** domains' histories; it needs an agreed order at the boundary. |

### 8.1 Which transitions require ordering, and why

A transition requires ordering when its **validity depends on state that another
participant can change concurrently**, and the outcome differs by the order in
which the two are applied. Under that test:

**Requires ordering (shared):**

- **Appending to the domain's serial history.** `State.applied` (the set of
  applied transaction ids, INV-12), `State.seq` (a monotone counter) and
  `State::commitment` (the SHA-256 of the canonical state) describe **one**
  history per domain. Fixing that single history is exactly what a total order
  provides; two nodes must agree on which transaction is `seq = n`.
- **Registry and governance mutation.** `register_asset` and any change to the
  asset-class registry or domain parameters are shared writes into state every
  participant reads, so they must be serialized.
- **Cross-domain transfer (INV-20).** Moving an object out of one domain and
  into another is a transition whose input is the finality state of the source
  domain and whose output affects the destination; both are shared, so the
  boundary needs an order both domains respect.

**Does not require global ordering (owned):**

- `Transfer`, `Lock`, `Unlock`, `Consume`, `Redeem` **of a value object**. Each
  touches an object with a single owner; validity depends only on that object
  (owner + `state` + `lock`) and the owner's authority — plus, for `Redeem`, the
  issuer's signature, which is still object-local and needs no total order. The only "ordering" that
  matters is **per-object conflict resolution**: if two transactions try to
  spend the same object, exactly one is valid against the object's current
  version and the other is refused because the tombstone now reads `Spent`. That
  is a local, object-scoped decision — the reason Sui runs owned-object
  transactions in parallel without consensus.
- A `Mandate` grant or revocation. It affects the mandate and its principal and
  delegate, not an object shared across unrelated participants.

In short: the owned set gets **conflict resolution on a single object**; the
shared set gets **a total order**. Only the shared transitions, together with
the single per-domain history, need consensus when a networked profile is added.

### 8.2 The Genesis implementation

The reference engine is a single-writer local engine (`docs/limitations.md`:
*no consensus*, *no network*), so ordering is currently implicit — there is one
writer, and `State::commitment` evolves deterministically under `apply`. The
owned/shared decision above fixes what a **future** multi-writer profile must do:
order only the shared transitions, and let owned-object transitions be validated
and executed in parallel, with a shared object or a contended owned object
resolved through the order. Nothing in the object format changes between
profiles — same objects, different guarantees (`docs/00-master-plan.md`).

## 9. References

- UVO-0001 — the value model and the value object.
- UVO-0002 — canonical binary (the encoding of every structure here).
- UVO-0003 — identity and ownership: identity, not device, owns value.
- UVO-0009 — mandates: the scoped authority exercised over owned objects.
- UVO-0010 — economic domains and their separation.
- `docs/glossary.md` — *Asset class*, *Object*, *Owned vs shared*, *Lock*,
  *Mandate*, *Quantity*.
- `docs/invariants-status.md` — INV-02, INV-04, INV-13, INV-14, INV-20.
- Sui — the owned-vs-shared object model (owned objects need no global
  consensus; shared objects do).
- `crates/uvo-value/src/lib.rs`, `crates/uvo-ownership/src/lib.rs`,
  `crates/uvo-state/src/lib.rs` — the normative implementation.
