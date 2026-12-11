# UVO-0002 — Canonical binary encoding

| | |
|---|---|
| **ID** | UVO-0002 |
| **Title** | Canonical binary: deterministic CBOR profile, forbidden encodings, sizes |
| **Status** | implemented |
| **Normative** | yes |
| **Depends on** | RFC 8949 §3.1, §3.4.3, §4.1, §4.2.1, §4.2.2, §4.2.3, §5.4, §5.6.1, §10 |
| **Code** | `crates/uvo-format` (`Encoder`, `Decoder`, `MapReader`, `CborValue`) |
| **Vectors** | `conformance/vectors/encoding.json`, `conformance/vectors/rejections.json` |
| **Invariants** | INV-15 (binary representation compatibility) |

## 1. Scope and conformance language

This document defines the **one** byte string that every UVO value maps to. It
is the encoding a signature is made over, the encoding a state commitment is
taken over, and the encoding two independent implementations must reproduce
byte-for-byte.

The profile is **deterministic CBOR**: the **core deterministic encoding
requirements** of RFC 8949 §4.2.1 ("Core Deterministic Encoding Requirements"),
which UVO adopts in full, **plus** UVO's own explicit answer to every choice that
RFC 8949 §4.2.2 ("Additional Deterministic Encoding Considerations") leaves to the
application (§4.7), **plus** the size limits in §8. The key words **MUST**,
**MUST NOT**, **SHOULD** and **MAY** are to be interpreted as described in RFC
2119.

RFC 8949 §4.2.1 states *requirements a protocol may adopt*; it does **not** by
itself yield one byte string. RFC 8949 §4.1 ("Preferred Serialization") says
*"the present specification does not put the burden of enforcing this preference
on either the encoder or decoder."* **UVO adds that enforcement as its own
normative obligation** (§4.7, §6): a UVO encoder emits only the preferred form and
a UVO decoder **MUST** refuse anything that is not already canonical. The single
canonical byte string is therefore the joint result of §4.2.1 **and** the UVO
decisions in §4.7–§4.9 below — not of §4.2.1 alone.

A producer **MUST** emit only the canonical form. A consumer **MUST** refuse any
input that is not already canonical. "Round-trip" therefore means:
`from_canonical(to_canonical(v)) == v` **and** `to_canonical(from_canonical(b)) == b`
for every canonical byte string `b`. The codec is strict on **both** ends by
construction: it only ever *writes* the single canonical form, and it *refuses
to read* anything that is not already in that exact form.

## 2. Why determinism is a correctness property, not a style choice

A UVO signature is computed over bytes. If two encoders could produce two
different byte strings for the same logical value, an attacker could take a
valid signature over one encoding and present it with the other — a
**signature-malleability** attack (RFC 8949 §10). The same argument applies to
the state commitment: two nodes that "agree" on a state but encode it
differently would compute two different 32-byte commitments and appear to
disagree.

UVO removes the ambiguity structurally rather than by convention:

- there is exactly one header form per integer/length (shortest form, §4);
- lengths are always definite (§5);
- map keys are always sorted by their encoded bytes (§6);
- exactly one representation exists for large integers (§4.5);
- no floats, no extra tags, and no bytes after the top-level value (§4, §7).

Because a consumer refuses every non-canonical form, "the value" and "the bytes"
are in bijection. That bijection is what makes a signature over bytes meaningful
and what the mutation property test checks (see §11).

## 3. The CBOR data model as UVO uses it

UVO restricts the CBOR data model to what the economic payload needs. CBOR's
initial byte splits into a **major type** (three high bits) and **additional
information** (five low bits):

| Major | CBOR meaning | UVO use |
|---|---|---|
| 0 | unsigned integer | amounts, indices, enum codes, counters, map keys |
| 1 | negative integer | **forbidden** — UVO has no signed quantity |
| 2 | byte string | `Hash32`, id newtypes, `Signature.bytes`, tag-2 payload |
| 3 | text string | `AssetClass.symbol`, `Lock.reason` |
| 4 | array | `Vec<T>`, `BTreeSet<T>` |
| 5 | map | struct encodings, `BTreeMap<K,V>` |
| 6 | tag | **only tag 2** (positive bignum), see §4.5 |
| 7 | simple / float | **only** `false`, `true`, `null` |

The Rust type ↔ encoding mapping is fixed:

| Rust type | CBOR |
|---|---|
| `u64`, enum discriminants (`ObjectState`, `Right`, `Instruction`, …) | major 0 (unsigned integer) |
| `Quantity` (`u128`) | major 0, or **tag 2** when the value exceeds `u64::MAX` |
| `Hash32` and every 32-byte id newtype (`ObjectId`, `TxId`, `EntityId`, `AssetClassId`, `MandateId`, `LockId`, `DomainId`, `ChainId`, `DeviceId`) | major 2, a **32-byte** byte string |
| `String` | major 3 |
| `bool` | major 7, `0xf4` (false) / `0xf5` (true) |
| `Option<T>` | `T` when `Some`, `null` (`0xf6`) when `None` |
| `Vec<T>`, `[T]`, `BTreeSet<T>` | major 4 |
| structs, `BTreeMap<K,V>` | major 5 |

The dispatch on decode is by the initial major type; a value whose major type
does not match the decoder the caller asked for is a `Malformed` error (e.g.
asking for a `uint` and receiving a text string).

## 4. Canonical encoding rules

The following rules are normative. Each is enforced by the encoder (it only
produces conforming bytes) and by the decoder (it refuses non-conforming bytes).

### 4.1 Integers use the shortest header (C-1)

An unsigned integer **MUST** use the smallest of the five header forms that can
represent it. The additional-information value selects the argument width:

| Value range | Additional info | Total header size | Layout |
|---|---|---|---|
| `0 ..= 23` | `0 ..= 23` (the value itself) | 1 byte | `major<<5 \| value` |
| `24 ..= 255` | `24` | 2 bytes | `major<<5 \| 24`, then 1 arg byte |
| `256 ..= 65535` | `25` | 3 bytes | `major<<5 \| 25`, then 2 arg bytes (big-endian) |
| `65536 ..= 4294967295` | `26` | 5 bytes | `major<<5 \| 26`, then 4 arg bytes (big-endian) |
| `4294967296 ..= 2^64-1` | `27` | 9 bytes | `major<<5 \| 27`, then 8 arg bytes (big-endian) |

The argument bytes are always **big-endian**. The encoder's `write_head`
implements exactly this table; the decoder's `read_head` rejects a form that is
longer than necessary:

- additional info `24`: the one-byte argument **MUST** be `>= 24`;
- additional info `25`: the two-byte argument **MUST** be `> 0xff`;
- additional info `26`: the four-byte argument **MUST** be `> 0xffff`;
- additional info `27`: the eight-byte argument **MUST** be `> 0xffffffff`.

A wider-than-necessary form is refused as `NonCanonical("non-shortest integer
encoding")`. This is the single most common malleability vector and the one the
`non-shortest-*` rejection vectors pin (§9).

### 4.2 Lengths are definite (C-2)

Arrays, maps, byte strings and text strings **MUST** carry a definite length in
their header. Indefinite-length items (additional information `31`: `0x9f`
array, `0x5f` byte string, `0x7f` text string, `0xbf` map, and the `0xff`
break) are **forbidden**. The decoder refuses them as
`NonCanonical("indefinite-length item")`.

Additional-information values `28`, `29` and `30` are reserved by RFC 8949 and
**MUST** be refused as `Malformed("reserved additional information")`.

A byte string / text string whose declared length exceeds `MAX_BYTES`, or an
array / map whose declared length exceeds `MAX_ITEMS`, is refused as
`Malformed` (§8). A declared length that runs past the end of the input is
`Malformed("unexpected end of input")`.

### 4.3 Map keys are sorted by their encoded bytes (C-3)

The pairs of every map **MUST** be sorted in the bytewise lexicographic order of
the **encoded** key, and no key **MAY** repeat (RFC 8949 §4.2.1). Sorting is
over the encoded form, not over a decoded value.

For UVO's small integer keys — the field numbers of every struct map (1, 2, 3,
…) — the bytewise order of the encoded form **coincides with ascending numeric
order**: for the canonical integer header (§4.1), a smaller integer always
encodes to a lexicographically smaller byte string. The struct map reader
(`MapReader`) therefore enforces the requirement in the cheapest possible way:
it reads each key as a `uint` and requires it to be **strictly greater** than
the previous one.

- `key <= last` (equal or smaller) is refused as
  `NonCanonical("map keys are not strictly ascending")`.

`BTreeMap<K,V>` (used for `State.objects`, `State.assets`, …) is keyed by fixed
32-byte ids. Their Rust `Ord` order (bytewise over the 32 bytes) is the same as
their encoded byte-string order, so the `BTreeMap` decoder compares the raw
encoded key bytes directly and refuses a key that is `<=` its predecessor. Both
readers implement the same rule; only the comparison granularity differs.

### 4.4 Forbidden item types (C-4 … C-8)

- **No floats (C-5).** All three float forms — `0xf9` (half), `0xfa` (single),
  `0xfb` (double) — are refused. The economic payload has no floating-point
  quantity (see `execution/determinism.md`); `Quantity` is an exact `u128`.
- **Simple values are limited (C-8).** Only `0xf4` (false), `0xf5` (true) and
  `0xf6` (null) are permitted. `0xf7` (`undefined`) and every other simple value
  are refused.
- **Only tag 2 (C-6).** Every other tag (major 6 with a tag number other than
  2) is refused as `Malformed("only tag 2 (positive bignum) is allowed")`.

### 4.5 Tag 2 bignum is minimal and only for values above `u64` (C-4)

UVO amounts are exact 128-bit integers. The encoder writes a value `<= u64::MAX`
as a plain unsigned integer (§4.1) and a value `> u64::MAX` as **tag 2**
(`0xc2`, "positive bignum") followed by a byte string holding the value in
big-endian order with **no leading zero byte**. The decoder requires all of:

1. the tag number is exactly `2`;
2. the payload byte string is **not empty** — a zero bignum is refused as
   `NonCanonical("zero bignum must be a plain integer")`;
3. the first payload byte is **not** `0x00` — a leading zero is refused as
   `NonCanonical("bignum with a leading zero byte")`;
4. the payload is at most 16 bytes — a longer one is refused as
   `Malformed("quantity exceeds 128 bits")`;
5. the encoded value is strictly greater than `u64::MAX` — a tag-2 bignum for a
   value that fits in a plain unsigned integer is refused as
   `NonCanonical("bignum used for a value that fits in u64")`.

Rules 2, 3 and 5 together make the bignum representation the **unique** minimal
encoding of a value above `u64::MAX`. There is no second way to write such a
value, so no malleability.

### 4.6 Exactly one top-level value (C-9)

A decoded byte string **MUST** contain exactly one CBOR value and nothing after
it. The decoder tracks its offset and, on completion, requires
`position == input.len()`. Any trailing byte is refused as
`NonCanonical("trailing bytes after the top-level value")`.

### 4.7 The RFC 8949 §4.2.2 choices UVO makes explicit (C-10)

RFC 8949 §4.2.2 ("Additional Deterministic Encoding Considerations") states that
several decisions are left to the application to make explicit — §4.2.1 alone
does not settle them, so a protocol that adopted only §4.2.1 could produce more
than one byte string for the same value. UVO fixes **every** one of them:

| RFC 8949 §4.2.2 choice | UVO's decision | Enforced |
|---|---|---|
| Integral-vs-float | **Integers only; no float exists** (`0x01` is the only encoding of one). All three float forms (`0xf9`/`0xfa`/`0xfb`) are refused. | §4.4 |
| Tags present vs absent | **Only tag 2 is permitted**, and only for a value `> u64::MAX` (§4.5); every other tag is refused. | §4.4, §4.5 |
| Negative zero (`−0.0`) | **Cannot arise** — UVO has no float and no signed quantity (major type 1 is forbidden, §3). | §3, §4.4 |
| NaN | **Cannot arise** — no float is permitted; RFC 8949's suggested single NaN (`0xf97e00`) is not relevant. | §4.4 |
| Subnormal numbers | **Cannot arise** — no float is permitted. | §4.4 |
| Bignum-vs-integer | **Forced, one form per value**: `≤ u64::MAX` is a plain unsigned integer; `> u64::MAX` is tag-2 bignum with a minimal big-endian payload and no leading zero. | §4.5 |
| Decimal fractions / bigfloats | **Forbidden** — no float, no tag 4 (decimal fraction), no tag 5 (bigfloat); tags are limited to 2. | §4.4 |

Because every §4.2.2 choice is fixed, the same logical value has **exactly one**
canonical encoding, and a decoder that refuses the non-canonical alternatives is
the only conforming decoder.

### 4.8 Map-key order is bytewise (§4.2.1), not length-first (§4.2.3) (C-3)

RFC 8949 keeps two map-key orders: the **core** requirement of **§4.2.1** (keys
sorted in the bytewise lexicographic order of their deterministic encodings) and
the legacy RFC 7049 order — retained for compatibility as **§4.2.3 "Length-First
Map Key Ordering"** — in which a shorter key precedes a longer one regardless of
content. RFC 8949 *"avoids this term ['Canonical']"* precisely because the two
orders differ.

UVO uses the **§4.2.1 bytewise order only**; the length-first (§4.2.3) order is
**forbidden**. Stated so no two implementers can choose different orders and
produce two byte strings for one map: a map sorted length-first is refused exactly
as any other out-of-order map is (§4.3, C-3).

### 4.9 Security framing (RFC 8949 §10, §5.4, §5.6.1)

The rules above are not cosmetic; each closes a stated security consideration.

- **Malleability.** RFC 8949 §10 notes *"the numeric value … 'one' might be
  expressed as an integer or a bignum … acceptance or rejection can have security
  implications."* UVO's forced bignum-vs-integer choice (§4.5) and shortest-header
  rule (§4.1) remove every such second form, so no integer is malleable. Refusing
  non-canonical input is exactly what makes a signature over bytes meaningful (§2).
- **Duplicate map keys.** RFC 8949 §5.6.1 ("Equivalence of Keys") requires that
  *"A CBOR-based protocol MUST define what to do when a receiving application sees
  multiple identical keys."* UVO's answer is to **refuse** a map whose keys are not
  strictly ascending (§4.3, C-3); a duplicate key is never silently last-wins.
- **Resource limits.** RFC 8949 §10 names decoders a hostile-input surface
  (resource exhaustion from declared-but-absent lengths). UVO bounds reader work
  with `MAX_BYTES`/`MAX_ITEMS` (§8) and refuses a length that runs past the input.
- **Ossification trade-off (deliberate).** RFC 8949 §5.4 warns that treating an
  unrecognised-but-well-formed item as an error *"can cause ossification and is
  thus not encouraged."* UVO **takes that trade knowingly**: a canonical decoder
  refuses every item outside this profile (§4.4) — including future tags and simple
  values — because a signature format must not silently grow extra encodings.
  Extending the format is a **versioned** change (§8), never a lenient decode.

### 4.10 Schema description (optional)

UVO's canonical byte format is fully specified by this document; a machine-readable
*schema* is neither required nor normative. Where a consumer wants one, **CDDL
(RFC 8610)** — the Concise Data Definition Language — is the appropriate notation
to describe a CBOR structure. CDDL describes **shape** and carries no determinism
guarantee of its own, so it never replaces the rules here.

### 4.11 Relationship to the CDE draft (work in progress, not a standard)

The IETF *CBOR Common Deterministic Encoding (CDE)* draft (`draft-ietf-cbor-cde`)
aims at a single cross-application deterministic profile (a BCP), built on §4.2's
"core requirements" plus a definite-length-only constraint. It is **not an RFC**:
at the time of writing it is an **expired, archived (parked) Working-Group draft,
not a published Best Current Practice**. UVO therefore **does not depend on it** and
does not present it as a standard; it is named only as the direction the ecosystem
may take. UVO's profile is self-contained and needs no CDE.

## 5. Encoding algorithm

`to_canonical<T: Encode>(value: &T) -> Vec<u8>` runs the type's `encode` method
into an `Encoder`, which is a growable buffer with exactly these writers:

- `uint(u64)` / `u128(u128)` — §4.1 and §4.5;
- `bytes(&[u8])` — major 2 with a definite length;
- `text(&str)` — major 3 with a definite length (UTF-8 bytes, length in bytes);
- `array(len)` / `map(len)` — major 4 / major 5 headers, written before their
  items; the caller writes exactly `len` items (for a map, in ascending key
  order);
- `bool(bool)` — `0xf4` / `0xf5`;
- `null()` — `0xf6`.

`u128` writes a plain `uint` when `value <= u64::MAX`, otherwise `write_head(6, 2)`
followed by `bytes` of the value's big-endian form with leading zero bytes
stripped (the minimal payload of §4.5). There is no method for a float, an
indefinite length, a negative integer, or any tag other than 2 — the encoder
**cannot** produce a non-canonical byte string.

The encoder is total and deterministic: it reads no clock, no random source and
no environment, so the same value always yields the same bytes.

## 6. Decoding algorithm (strict)

`from_canonical<T: Decode>(bytes: &[u8]) -> Result<T, UvoError>` wraps the input
in a `Decoder`, calls `<T as Decode>::decode`, then calls `finish()`. `Decoder`
holds the input slice and a position; it never copies and never normalises. Its
primitives enforce the rules:

- `read_head` — reads the initial byte, splits major/additional, reads the
  argument, and enforces the shortest form of §4.1 (refusing non-shortest and
  reserved/indefinite additional information);
- `uint` — requires major 0;
- `u128` — peeks the major type: major 6 goes through the tag-2 rules of §4.5,
  anything else is a plain `uint`;
- `bytes` / `text` — require major 2 / 3, enforce `MAX_BYTES`, and `text`
  additionally requires valid UTF-8 (`Malformed("text is not valid UTF-8")`);
- `array` / `map` — require major 4 / 5 and enforce `MAX_ITEMS`;
- `bool` / `null` — accept only `0xf4`/`0xf5` and `0xf6`;
- `finish` — requires the position to equal the input length (§4.6).

A slice whose length does not fit the requested fixed-size type is refused with
`InvalidLength` — e.g. `Hash32` and every id newtype decode a byte string and
require it to be exactly `HASH_LEN` (32) bytes.

## 7. `CborValue` and the two decoders that must agree

UVO has a schema-free value type, `CborValue`, so code (and the conformance
harness) can inspect an encoding without knowing its schema:

```rust
pub enum CborValue {
    Uint(u128),                       // plain unsigned integer or tag-2 bignum
    Bytes(Vec<u8>),
    Text(String),
    Bool(bool),
    Null,
    Array(Vec<CborValue>),
    Map(Vec<(CborValue, CborValue)>), // pairs in canonical (ascending) key order
}
```

There are **two** decoders, and they must agree on every byte string:

| Decoder | Entry point | Enforces | Used by |
|---|---|---|---|
| Typed (schema-aware) | `<T as Decode>::decode` via `from_canonical::<T>` | every rule in §4, **plus** the target type's shape (field set, key ordering, fixed id lengths) | the engine, state, records |
| Schema-free | `decode_value(&[u8]) -> Result<CborValue,_>` (and `impl Decode for CborValue`) | every rule in §4, with no schema | conformance vectors, tooling, audit |

Both call the same primitives, so they refuse the **same** non-canonical inputs.
For a canonical byte string `b`:

```
from_canonical::<CborValue>(b)  ==  decode_value(b)
```

hold as equal `CborValue`s. This is pinned by the property test
`value_decoder_agrees_with_typed_decoder` in `crates/uvo-format/tests/properties.rs`.

Note that `CborValue::Uint` is the single variant for both a plain integer and a
tag-2 bignum; `decode_value` normalises a tag-2 bignum into `Uint`, and
`CborValue`'s own `Encode` re-emits it through `u128` (plain `uint` or tag 2,
whichever §4.5 requires), so the schema-free round trip is byte-exact.

## 8. Size limits

Two compile-time constants bound reader work. They are DoS guards, checked while
reading, and a value above either is refused rather than allocated.

```rust
pub const MAX_BYTES: u64 = 1 << 20;   // 1_048_576  (1 MiB)
pub const MAX_ITEMS: u64 = 1 << 16;   // 65_536
```

- `MAX_BYTES` bounds a single **byte string** or **text string** length. A longer
  one is `Malformed("byte string exceeds the size limit")` /
  `Malformed("text string exceeds the size limit")`.
- `MAX_ITEMS` bounds the **item count** of a single **array** or the **pair
  count** of a single **map**. A larger one is
  `Malformed("array exceeds the item limit")` /
  `Malformed("map exceeds the pair limit")`.

The limits are per string and per collection header; they are not a total
message size. A profile that needs a different bound changes these constants and
issues a new encoding version — the values are part of the format.

## 9. Rejection vectors

Each row is a byte string a canonical decoder **MUST** refuse. These are the
frozen vectors in `conformance/vectors/rejections.json`; an implementation
passes only if it refuses every one.

| id | bytes (hex) | reason |
|---|---|---|
| `non-shortest-uint-24` | `1800` | `24` written with a one-byte argument instead of the single byte `0x18` (§4.1) |
| `non-shortest-uint-255` | `1900ff` | `255` written with a two-byte argument (§4.1) |
| `indefinite-array` | `9fff` | indefinite-length arrays are forbidden (§4.2) |
| `indefinite-bytes` | `5f40ff` | indefinite-length byte strings are forbidden (§4.2) |
| `indefinite-map` | `bf` | indefinite-length maps are forbidden (§4.2) |
| `trailing-byte` | `0000` | a byte after the top-level value is not allowed (§4.6) |
| `bignum-for-small` | `c24101` | a tag-2 bignum must not encode a value that fits in an unsigned integer (§4.5) |
| `bignum-leading-zero` | `c24900ffffffffffffffff` | a bignum must use the minimal number of bytes (§4.5) |
| `duplicate-map-key` | `a201000100` | map keys must be strictly ascending and unique (§4.3) |
| `descending-map-keys` | `a202000100` | map keys must be ascending (§4.3) |
| `undefined-simple` | `f7` | only false, true and null are supported simple values (§4.4) |
| `float16` | `f93c00` | floats are not allowed in an economic payload (§4.4) |
| `reserved-additional-info` | `9c` | additional information 28 is reserved (§4.2) |

## 10. Acceptance vectors

Each row is a typed value and the exact canonical bytes it **MUST** produce
(and read back to the same value). These are the frozen vectors in
`conformance/vectors/encoding.json`.

| id | value | canonical hex |
|---|---|---|
| `uint-0` | uint 0 | `00` |
| `uint-23` | uint 23 | `17` |
| `uint-24` | uint 24 | `1818` |
| `uint-255` | uint 255 | `18ff` |
| `uint-256` | uint 256 | `190100` |
| `uint-65535` | uint 65535 | `19ffff` |
| `uint-65536` | uint 65536 | `1a00010000` |
| `uint-4294967295` | uint 4294967295 | `1affffffff` |
| `uint-4294967296` | uint 4294967296 | `1b0000000100000000` |
| `quantity-u64-max` | quantity 18446744073709551615 | `1bffffffffffffffff` |
| `quantity-1000` | quantity 1000 | `1903e8` |
| `quantity-2pow64` | quantity 18446744073709551616 | `c249010000000000000000` |
| `quantity-max` | quantity 340282366920938463463374607431768211455 | `c250ffffffffffffffffffffffffffffffff` |
| `bool-true` | true | `f5` |
| `bool-false` | false | `f4` |
| `null` | null | `f6` |
| `text-abc` | text "abc" | `63616263` |
| `bytes-deadbeef` | bytes `deadbeef` | `44deadbeef` |
| `hash32-zeros` | 32 zero bytes | `5820` + 64×`00` |
| `array-1-2-3` | `[1, 2, 3]` | `83010203` |
| `map-ascending` | `{1: 0, 2: true}` | `a2010002f5` |

The two bignum rows show the boundary: `quantity-u64-max` is a plain 9-byte
`uint`, while `quantity-2pow64` (one above `u64::MAX`) switches to tag 2 with a
9-byte payload. `quantity-max` uses `0xc250…` — tag 2 with a 16-byte payload.

## 11. Verification

The properties that make the profile checkable are pinned by tests in
`crates/uvo-format/tests/properties.rs`:

- `roundtrip_is_exact` — `from_canonical(to_canonical(v)) == v` and re-encoding
  reproduces the identical bytes;
- `single_byte_mutation_is_never_the_same_value` — flipping any one byte of a
  canonical encoding either makes the decoder refuse it or makes it decode to a
  **different** value; a decoder that normalised input would fail this;
- `value_decoder_agrees_with_typed_decoder` — the schema-free and typed decoders
  agree (§7);
- `non_canonical_integers_are_refused`, `a_bignum_for_a_small_value_is_refused`,
  `trailing_bytes_are_refused` — the classic malleability vectors.

A change to any rule in this document, to `MAX_BYTES`/`MAX_ITEMS`, or to either
decoder **requires** updating the vectors in `conformance/vectors/` and the
`INV-15` row in `docs/invariants-status.md` in the same change.

## 12. References

- RFC 8949, *Concise Binary Object Representation (CBOR)* (STD 94) —
  §3.1 (major types), §3.4.3 (tag 2, positive bignum), §4.1 (preferred
  serialization — *not* enforced by the RFC), §4.2.1 (core deterministic
  encoding), §4.2.2 (additional deterministic encoding considerations — the
  choices UVO fixes in §4.7), §4.2.3 (length-first map key ordering — the
  alternative UVO forbids in §4.8), §5.4 (validity and evolution), §5.6.1
  (equivalence of keys), §10 (security considerations).
- RFC 8610 — *Concise Data Definition Language (CDDL)* — the optional schema
  notation named in §4.10.
- `draft-ietf-cbor-cde` — *CBOR Common Deterministic Encoding (CDE)* — an
  **expired** IETF draft, cited in §4.11 as work in progress, **not** a standard.
- RFC 2119 — requirement keywords.
- `docs/glossary.md` — *Canonical encoding*, *Quantity*, *Commitment*.
- `spec/value/objects.md` (UVO-0006) — the value object encoded with this
  profile.
- `spec/execution/determinism.md` (UVO-0005b) — why there is no float and no
  external read.
- `crates/uvo-format/src/lib.rs` — the normative implementation.
