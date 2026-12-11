# codwen-uvo — Python SDK for the UVO protocol

A Python client binding for the **UVO (Universal Value Object)** protocol: the
canonical binary codec, the content-derived identifiers, and a runner for the
frozen conformance vectors.

**This SDK is a client binding, not a node.** It builds canonical payloads,
derives the content-addressed identifiers and verifies the conformance vectors.
It runs no network, holds no state, and never has economic authority of its own —
a node runs the deterministic engine `F(S, T) = S'`; this package only produces
and parses the bytes that engine operates on.

- **Standard library only** — no third-party dependencies.
- **Requires Python 3.10+** (arbitrary-precision `int` is used for `u128`
  quantities, so there is no overflow path).
- The codec is byte-for-byte compatible with the independent JS implementation
  (`conformance/implementations/independent-js/run.mjs`) and with the Rust
  reference on the frozen vectors.

## Install

From this directory (`sdk/python`):

```console
python -m pip install -e .
```

Or run it straight from the source tree without installing anything:

```powershell
$env:PYTHONPATH = "E:\gh\uvo\sdk\python\src"
```

## Run the conformance vectors

The vectors live in `E:\gh\uvo\conformance\vectors` (`encoding.json`,
`encoding-bodies.json` and `rejections.json`). The exact command is:

```console
python -m codwen_uvo.vectors E:\gh\uvo\conformance\vectors
```

It exits `0` when every encoding case produces the expected canonical bytes (and
round-trips back to the same value) and every rejection case is refused, `1` on
any failure, and `2` on bad usage. Failures are printed one per line as
`FAIL <case id>: <what went wrong>`, and a success prints one count line:

```console
PASS codwen-uvo vectors: 30 encoding cases (21 values + 9 bodies) and 20 rejections in E:\gh\uvo\conformance\vectors
```

`encoding-bodies.json` pins the exact canonical bytes of the nine `TxBody`
instructions added to UVO-0005 — BURN (kind 7), CONSUME (8), REDEEM (9),
EXCHANGE (10), LEASE (11), PLEDGE (12), LEND (13), ATTEST (14) and PROVE (15) —
which is what every implementation must agree on to derive the same transaction
id. All three vector files (`encoding.json`, `encoding-bodies.json` and
`rejections.json`) are **required**: the runner fails loudly if any is missing,
so a checkout without one of them cannot silently pass.

The same check is available from Python and from the installed console script:

```python
from codwen_uvo import verify_vectors

ok, failures = verify_vectors(r"E:\gh\uvo\conformance\vectors")
```

```console
codwen-uvo-vectors E:\gh\uvo\conformance\vectors
```

## Canonical CBOR (`codwen_uvo.cbor`)

The deterministic CBOR profile of UVO-0002. The encoder can only emit the single
canonical form of a value; the decoder refuses anything that is not already
canonical (shortest-form integers, definite lengths, unique ascending map keys,
a minimal tag-2 bignum only above `u64` max, no floats, no trailing bytes).

```python
from codwen_uvo import encode, decode, Map

encode(1000)                       # b'\x19\x03\xe8'
encode(1 << 64)                    # b'\xc2\x49\x01\x00...00'  (tag-2 bignum)
encode("abc")                      # b'cabc'
encode(b"\xde\xad\xbe\xef")        # b'D\xde\xad\xbe\xef'
encode([1, 2, 3])                  # b'\x83\x01\x02\x03'
encode(Map([(1, 0), (2, True)]))   # b'\xa2\x01\x00\x02\xf5'

decode(b'\x83\x01\x02\x03')        # [1, 2, 3]
decode(b'\xa2\x01\x00\x02\xf5')    # Map([(1, 0), (2, True)])
```

Python values map to CBOR as follows:

| CBOR | Python |
|---|---|
| unsigned integer / quantity | `int` (non-negative; quantity up to `u128`) |
| byte string / `Hash32` | `bytes` |
| text string | `str` |
| array | `list` |
| map | `Map` (ordered list of `(key, value)` pairs) |
| `false` / `true` / `null` | `False` / `True` / `None` |

`encode(value) -> bytes` and `decode(data) -> value` are the entry points. The
decoder raises `Malformed` (not well-formed at all) or `NonCanonical`
(well-formed but not canonical); both subclass `CborError`, which subclasses
`ValueError`. `Map`, `Encoder`, `Decoder` and `sha256` are exported too.

## Content-derived identifiers (`codwen_uvo.ids`)

An identifier is a function of content and is domain-separated by a tag, so an
id for one derivation can never collide with an id for another. The primitive is

```
tagged_hash(domain, parts) =
    sha256( u64_be(len(domain)) || domain ||
            for each part: u64_be(len(part)) || part )
```

`tagged_hash` returns the raw 32-byte digest; the id helpers return lowercase
hex strings, matching the spec's model.

```python
from codwen_uvo import tagged_hash, object_id, asset_class_id, lock_id

# sha256 ... -> bytes
tagged_hash("UVO/1.0 object", [b"\x00" * 32, (5).to_bytes(16, "big")])

# ObjectId = tagged_hash("UVO/1.0 object",
#                        [asset, amount|u128be16, owner, created_by, index|u32be])
object_id(asset_hex, amount, owner_hex, tx_hex, index)

# AssetClassId = tagged_hash("UVO/1.0 asset-class",
#                            [symbol|utf8, decimals|u8, issuer|32, domain|32])
asset_class_id("EUR", 2, issuer_hex_or_None, domain_hex)   # issuer None -> 32 zero bytes

# LockId = tagged_hash("UVO/1.0 lock",
#                      [*object_ids, holder, reason|utf8, nonce|u64])
lock_id([obj_a_hex, obj_b_hex], holder_hex, "hold", nonce)
```

Each id argument accepts raw `bytes` or a hex string (either case). `amount` is
encoded as **16 bytes big-endian** (a full `u128`, never minimal), `index` as a
`u32`, and `nonce` as a `u64`.

## Conformance runner (`codwen_uvo.vectors`)

`verify_vectors(directory) -> (ok: bool, failures: list[str])` reads
`encoding.json`, `encoding-bodies.json` and `rejections.json` — all required —
from `directory` and checks:

- every encoding case encodes to its `canonical_hex` and reads back to the same
  value — for both the value-level cases in `encoding.json` and the body-level
  cases in `encoding-bodies.json`, so the nine `TxBody` bodies are covered;
- every rejection case is refused by the strict decoder.

`main(argv=None) -> int` is the CLI behind `python -m codwen_uvo.vectors`.

## Scope

This package covers the deterministic core a client needs — the codec, the
identifiers and the vector check. It does **not** implement the economic engine,
consensus, networking or key management; those belong to a node, not to a client
binding.
