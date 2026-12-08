# UVO-0001 — The Value Model

- **ID:** UVO-0001
- **Status:** specified
- **Crate(s):** `uvo-types` (identifiers, quantities), `uvo-value`
  (`AssetClass`, `ValueObject`, `ObjectState`, `derive_object_id`)
- **Depends on:** UVO-0000
- **Invariants:** INV-01, INV-04, INV-07, INV-14, INV-15

The key words **MUST**, **MUST NOT**, **SHOULD** and **MAY** in this document are
to be interpreted as described in RFC 2119. This document fixes the vocabulary and
the type model of value; the encoding of these types is UVO-0002, the state that
holds them is UVO-0001b.

## 1. Definitions

### 1.1 The tuple `E = (e, v, r, a, t, p, c)`

The tuple is a **mnemonic for the instruction model**, not a formal definition. It
names the seven things a UVO instruction must be able to talk about; each maps
onto a concrete construct with a type. "Nothing in the tuple is a float, a
wall-clock, a pointer or a key" is the property that makes the transition
deterministic (INV-05) and is restated normatively in §2.

| Term | Name | Type in the reference | Means |
|---|---|---|---|
| $e$ | event | `uvo_transaction::TxBody` | the transition requested (one variant per `Instruction`: Issue, Transfer, Delegate, RevokeMandate, BindIdentity, Lock, Unlock) |
| $v$ | value | `(uvo_types::AssetClassId, uvo_types::Quantity)` | how much, of what |
| $r$ | rights | `ValueObject.owner : EntityId`, `ValueObject.lock : Option<LockId>` | what the value object permits — the right to spend, and any active encumbrance |
| $a$ | authority | `EntityId`, optionally through a `uvo_authority::Mandate` | who may perform $e$ |
| $t$ | time | `u64` (a **field**) | the logical instant $e$ is valid at — never a clock read |
| $p$ | policy | the INV-01 … INV-20 set and a mandate's `permissions` / `limit` / `recipients` | the rules that must hold for $e$ to pass |
| $c$ | context | `(uvo_types::DomainId, uvo_types::ChainId)` | the space $e$ happens in |

### 1.2 The value object

The unit of ownership is the **value object**, `uvo_value::ValueObject`, with
these fields and types:

| Field | Type | Meaning |
|---|---|---|
| `id` | `uvo_types::ObjectId` | the object's identity (derived, §1.5) |
| `asset` | `uvo_types::AssetClassId` | the asset class it belongs to |
| `amount` | `uvo_types::Quantity` | the exact amount |
| `owner` | `uvo_types::EntityId` | the owning **identity** (never a device) |
| `domain` | `uvo_types::DomainId` | the domain it lives in (fixed at creation) |
| `lock` | `Option<uvo_types::LockId>` | an active encumbrance, if any (INV-13) |
| `state` | `uvo_value::ObjectState` | `Unspent` or `Spent` (the double-spend tombstone) |
| `created_by` | `uvo_types::TxId` | the transaction that created it |
| `index` | `u32` | this object's output index within `created_by` |

`ValueObject::is_spendable()` is true iff `state == Unspent && lock.is_none()`; a
spendable object is the only shape an input may have.

### 1.3 The asset class

An **asset class** `uvo_value::AssetClass` is the namespace that decides which
quantities are comparable:

| Field | Type | Meaning |
|---|---|---|
| `id` | `uvo_types::AssetClassId` | the derived identifier (§1.5) |
| `symbol` | `String` | a short human symbol (e.g. `TEST`, `EUR`); not the identity |
| `decimals` | `u8` | the display scale; **the engine never uses it** |
| `issuer` | `Option<EntityId>` | the issuing identity, or `None` |
| `domain` | `uvo_types::DomainId` | the domain the class lives in (INV-10) |

### 1.4 Quantity

`uvo_types::Quantity` is a newtype over `u128` — an exact, non-negative integer.
`Quantity::checked_add` / `checked_sub` return `Err(UvoError::QuantityOverflow)` /
`Err(UvoError::QuantityUnderflow)`; they never wrap and never go negative.

### 1.5 Identifiers are derived, not chosen

No identifier in UVO is an opaque label an issuer may pick freely. Every id is the
**domain-separated hash** of the content it names, computed by
`tagged_hash(domain, parts) = SHA-256( u64_be(len(domain)) ‖ domain ‖
for each part: u64_be(len(part)) ‖ part )` (`conformance/README.md`):

- **Object id** — `derive_object_id(asset, amount, owner, created_by, index)` =
  `tagged_hash("UVO/1.0 object", asset ‖ amount_as_16_be ‖ owner ‖ created_by ‖
  index_as_4_be)`.
- **Asset-class id** — `AssetClass::derive_id(symbol, decimals, issuer, domain)` =
  `tagged_hash("UVO/1.0 asset-class", symbol_utf8 ‖ [decimals] ‖ issuer_or_32_zero ‖
  domain)`.
- **Lock id** — `Lock::derive_id(objects, holder, reason, nonce)` =
  `tagged_hash("UVO/1.0 lock", *objects ‖ holder ‖ reason_utf8 ‖ u64_be(nonce))`.
- **Mandate id** — `Mandate::derive_id(body)` = `SHA-256(canonical(body))`; the id
  is the hash of every field *except* `id` itself (UVO-0009 §3).
- **Transaction id** — `Transaction::id()` = `SHA-256(canonical(transaction))`,
  which covers `domain` and `chain` (INV-07).

Consequence: an id is a **function of content**, so "which object is this" is
answerable from the object alone, and a name cannot be claimed by fiat.

## 2. Normative rules

- Every economic quantity **MUST** be a `Quantity` (an exact `u128`). A field of
  the tuple §1.1, the value object §1.2, an asset class §1.3, or any receipt
  **MUST NOT** be a float.
- There **MUST NOT** be any `f32`, `f64`, decimal floating point, or fixed-point
  encoding whose arithmetic can round, anywhere in the value model. A
  specification that introduces a float economic field is invalid.
- Quantity arithmetic **MUST** be checked: overflow **MUST** be refused, never
  wrapped, and a subtraction below zero **MUST** be refused, never negative
  (INV-01, INV-11, INV-15).
- Every identifier **MUST** be derived by §1.5 and **MUST NOT** be chosen,
  supplied, or overridden by an issuer. `decimals` is a display hint only: the
  engine **MUST** compare and sum only `Quantity` and **MUST NOT** let `decimals`
  affect any decision.
- An asset class **MUST** be identified by `(symbol, decimals, issuer, domain)`
  through the derivation; two classes with different issuers or domains are
  **distinct ids** even with the same symbol (INV-14).
- An object's `domain` **MUST** be fixed at creation. A transfer **MUST** consume
  only objects whose `domain` equals the state's (INV-10, INV-20).
- A transfer **MUST** conserve quantity per asset class: the outputs **MUST**
  reconstruct the inputs exactly (§4; INV-01).
- A spendable input object **MUST** be `Unspent` and unlocked; a spent or locked
  object **MUST NOT** be an input (INV-02, INV-13).

## 3. Refusals

A conforming implementation **MUST** refuse each of the following.

| Condition | Refused as |
|---|---|
| A float in the economic payload (CBOR `0xf9` half, `0xfa` single, `0xfb` double) | `NonCanonical` / `Malformed` (UVO-0002; vector `float16`) |
| A zero amount where a positive amount is required | `RejectionCode::ZeroAmount` |
| A quantity that exceeds `u128::MAX` (a bignum payload longer than 16 bytes) | `Malformed("quantity exceeds 128 bits")` |
| A tag-2 bignum used for a value that fits in an unsigned integer | `NonCanonical("bignum used for a value that fits in u64")` |
| `checked_add` that would overflow | `UvoError::QuantityOverflow` (an `Issue`/`Transfer` surfaces `ConservationViolation`) |
| `checked_sub` below zero | `UvoError::QuantityUnderflow` |
| Inputs whose `asset` fields differ | `RejectionCode::AssetClassMismatch` (INV-14) |
| An input object with `domain != state.domain` | `RejectionCode::DomainMismatch` (INV-20) |
| A spent object used as an input | `RejectionCode::DoubleSpend` (INV-02) |
| A locked object used as an input (lock active at `tx.timestamp`) | `RejectionCode::ObjectLocked` (INV-13) |
| A wire `object.id` / `asset.id` that is not `derive_object_id` / `derive_id` of its content | Non-conforming producer. The decoder carries the id without re-deriving it, so this is a **producer** rule pinned by the frozen vectors; a mandate id, by contrast, **is** recomputed on decode (UVO-0009 §3). |

The complete rejection-code enumeration is UVO-0001b §3.

## 4. Worked example

Concrete values from the frozen Genesis scenario (`conformance/scenarios/genesis.json`).
The scenario domain is `domain("genesis") = SHA-256("UVO/scenario/domain/genesis")`.

**Asset class.** `TEST`, `decimals = 0`, `issuer = entity_of("emitter")`:

| Quantity | Value |
|---|---|
| `entity_of("emitter")` | `760bbd510ef620c45bf7e8256fcc74056e115367193dfa6c6adfcd3c7c1b6219` |
| `domain("genesis")` | `bcdfc3079f93605a09d67a7ce4395dafe1a73b409ea9808e9b15d31172615e3c` |
| derived asset-class id | `63b2df0e90c848323056453c6e407544e854511f40aa2507148abdf7073c953b` |

The id is the output of
`tagged_hash("UVO/1.0 asset-class", [ utf8("TEST"), [0x00], issuer32, domain32 ])`,
exactly as `conformance/README.md` fixes it — so a second implementation reproduces
the same 32 bytes without seeing this document.

**Quantities.**

- Alice is issued 1000 TEST: `Quantity(1000)` encodes canonically as `1903e8`
  (frozen vector `quantity-1000`, `conformance/vectors/encoding.json`).
- A value above `u64::MAX` uses tag 2: `Quantity(2^64)` = `18446744073709551616`
  encodes as `c249010000000000000000` (vector `quantity-2pow64`).

**Conservation.** Transaction `transfer1` consumes the single object `(TEST,
1000, alice)` and produces outputs `[{to: bob, amount: 300}, {to: alice, amount:
700}]`. Outputs sum `300 + 700 = 1000` = input, so the transition is accepted
(INV-01). A transfer with outputs summing to `1001` would be refused
`ConservationViolation` (frozen scenario `invariants.json`, op `bad_conservation`).

## 5. Testability

The document is falsified by the frozen vectors and the quantity unit tests. The
exact commands / assertions:

1. `node conformance/harness/run.mjs --require-complete` — every `quantity-*`
   case in `conformance/vectors/encoding.json` **MUST** produce its
   `canonical_hex` (e.g. `quantity-1000` → `1903e8`), and the `float16` case in
   `.../rejections.json` **MUST** be refused. If any implementation differs, this
   section is false.
2. `crates/uvo-types/src/lib.rs` tests `quantity_overflow_is_an_error_not_a_wrap`
   and `quantity_never_goes_negative` **MUST** pass; if either quantity could
   wrap or go negative, this document is false.
3. A future test **MUST** assert the derivation is content-bound: an
   `AssetClass` built with a different `issuer` (or `domain`) yields a different
   id than the `TEST`-above id. This pins INV-14.
4. A future test **MUST** assert no float type appears in the economic crates:
   `rg -n "\bf32\b|\bf64\b" crates/uvo-types crates/uvo-value crates/uvo-execution`
   returns nothing. A match is a violation of §2.

## 6. What the value model does not say

- It does not name a currency: an asset class is a namespace, not a promise of
  monetary value (UVO-0000 §2.3, UVO-0011).
- It does not decide fungibility across domains: an object's `domain` is fixed at
  creation and cross-domain migration needs a specified proof (INV-20, UVO-0015).
- It does not carry rights beyond ownership and encumbrance; richer rights (lease,
  pledge, lend) are instructions in the registry (UVO-0005), several of which are
  **specified, not built** (`docs/limitations.md`).

## References

- Object and asset-class types: `crates/uvo-value/src/lib.rs`
  (`ValueObject`, `AssetClass`, `ObjectState`, `derive_object_id`).
- Identifiers and quantities: `crates/uvo-types/src/lib.rs`
  (`EntityId`, `ObjectId`, `AssetClassId`, `DomainId`, `ChainId`, `MandateId`,
  `TxId`, `LockId`, `Quantity`).
- Mandate identity: `crates/uvo-authority/src/lib.rs` (`Mandate::derive_id`).
- State application of these ids: `crates/uvo-execution/src/lib.rs`
  (`apply_transfer`, `apply_issue`).
- Derivations a second implementation must reproduce: `conformance/README.md`.
- Invariants: INV-01, INV-04, INV-07, INV-14, INV-15 in `docs/invariants-status.md`.
- Canonical bytes of every id: `spec/value/binary.md` (UVO-0002).
