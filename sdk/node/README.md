# uvo-sdk-node — Node.js SDK for the UVO protocol

A Node.js/TypeScript client binding for the **UVO (Universal Value Object)**
protocol: the canonical binary codec, the content-derived identifiers, and a
runner for the frozen conformance vectors.

**This SDK is a client/reference binding, not a node.** It builds canonical
payloads, derives the content-addressed identifiers and verifies the conformance
vectors. It runs no network, holds no state and never has economic authority of
its own — a node runs the deterministic engine `F(S, T) = S'`; this package only
produces and parses the bytes that engine operates on.

- **Node built-ins only** — the runtime needs no third-party dependency.
- **`typescript` is the only devDependency** (used by `tsc` to build `dist/`).
- The codec is byte-for-byte compatible with the independent JS implementation
  (`conformance/implementations/independent-js/run.mjs`) and with the Rust
  reference on the frozen vectors.

## Requirements

Node.js **>= 22.6.0** (the version that ships `--experimental-strip-types`, so the
TypeScript sources run directly). A build with `tsc` needs `typescript >= 5.7`
(the versions that support `rewriteRelativeImportExtensions`).

## Build

From this directory (`sdk/node`):

```console
npx tsc
```

This emits `dist/*.js` and `dist/*.d.ts`. The `.ts` import specifiers are
rewritten to `.js` on emit (`rewriteRelativeImportExtensions`), so the runtime
imports and the built output stay consistent.

## Run the conformance vectors

The vectors live in `E:\gh\uvo\conformance\vectors` (`encoding.json`,
`encoding-bodies.json` and `rejections.json`). Run the source directly — no
build required:

```console
node --experimental-strip-types src/index.ts E:\gh\uvo\conformance\vectors
```

or, from this directory with the default directory argument:

```console
npm run vectors -- E:\gh\uvo\conformance\vectors
```

It exits `0` when every encoding case produces the expected canonical bytes (and
round-trips back to the same value) and every rejection case is refused, and
non-zero on any failure. Failures are printed one per line as
`FAIL <case id>: <what went wrong>`, and a success prints one count line:

```console
PASS uvo-sdk-node: 30 encoding cases (21 values + 9 bodies) and 20 rejections in E:\gh\uvo\conformance\vectors
```

`encoding-bodies.json` pins the exact canonical bytes of the nine `TxBody`
instructions added to UVO-0005 — BURN (kind 7), CONSUME (8), REDEEM (9),
EXCHANGE (10), LEASE (11), PLEDGE (12), LEND (13), ATTEST (14) and PROVE (15) —
which is what every implementation must agree on to derive the same transaction
id. It is optional: when the file is absent the runner still passes on the other
two and prints `SKIP uvo-sdk-node: encoding-bodies.json not present in <dir>`.

The same check is available from code:

```ts
import { verifyVectors } from './src/index.ts';

const { passed, failures } = verifyVectors('E:\\gh\\uvo\\conformance\\vectors');
```

## Canonical CBOR (`src/cbor.ts`)

The deterministic CBOR profile of UVO-0002. The encoder can only emit the single
canonical form of a value; the decoder refuses anything that is not already
canonical (shortest-form integers, definite lengths, unique ascending map keys, a
minimal tag-2 bignum only above `u64` max, no floats, no trailing bytes).

```ts
import { encode, decode, toHex } from './src/index.ts';

toHex(encode({ t: 'uint', v: 1000n }));
// '1903e8'
toHex(encode({ t: 'bytes', v: Uint8Array.of(0xde, 0xad, 0xbe, 0xef) }));
// '44deadbeef'
toHex(encode({ t: 'array', v: [{ t: 'uint', v: 1n }, { t: 'uint', v: 2n }] }));
// '820102'

decode(Uint8Array.of(0x83, 0x01, 0x02, 0x03));
// { t: 'array', v: [ { t: 'uint', v: 1n }, { t: 'uint', v: 2n }, { t: 'uint', v: 3n } ] }
```

The value model is a tagged union — integers are `bigint` (never `number`), byte
strings are `Uint8Array`, and a map is an **ordered list of `[key, value]` pairs**
so non-text keys round-trip:

| CBOR | `CborValue` |
|---|---|
| unsigned integer / quantity | `{ t: 'uint', v: bigint }` |
| byte string / `Hash32` | `{ t: 'bytes', v: Uint8Array }` |
| text string | `{ t: 'text', v: string }` |
| array | `{ t: 'array', v: CborValue[] }` |
| map | `{ t: 'map', v: Array<[CborValue, CborValue]> }` |
| `false` / `true` / `null` | `{ t: 'bool', v: boolean }` / `{ t: 'null' }` |

`encode(value) -> Uint8Array` and `decode(data) -> CborValue` are the entry
points. The decoder throws `Malformed` (not well-formed at all) or
`NonCanonical` (well-formed but not canonical); both subclass `CborError`.
`Encoder`, `Decoder`, `sha256`, `toHex`, `fromHex`, `U64_MAX` and `U128_MAX` are
exported as well.

## Content-derived identifiers (`src/ids.ts`)

An identifier is a function of content and is domain-separated by a tag, so an id
for one derivation can never collide with an id for another. The primitive is

```
taggedHash(domain, parts) =
    sha256( u64be(len(domain)) || domain ||
            for each part: u64be(len(part)) || part )
```

`taggedHash` returns the raw 32-byte digest; the id helpers return lowercase hex
strings, matching the spec's model.

```ts
import { taggedHash, objectId, assetClassId } from './src/index.ts';

taggedHash('UVO/1.0 object', [new Uint8Array(32), Uint8Array.of(0)]); // -> Uint8Array(32)

// ObjectId = taggedHash("UVO/1.0 object",
//                        [asset, amount|u128be16, owner, createdBy, index|u32be])
objectId(assetHex, 5n, ownerHex, txHex, 0);

// AssetClassId = taggedHash("UVO/1.0 asset-class",
//                            [symbol|utf8, decimals|u8, issuer|32, domain|32])
assetClassId('EUR', 2, issuerHexOrNull, domainHex); // issuer null -> 32 zero bytes
```

Each id argument accepts raw `bytes` or a hex string (either case). `amount` is a
`bigint` encoded as **16 bytes big-endian** (a full `u128`, never minimal),
`index` as a `u32`, and every length prefix as a `u64`.

## Conformance runner (`src/index.ts`)

`verifyVectors(directory) -> { passed, failures, counts, skipped }` reads
`encoding.json`, `encoding-bodies.json` (when present) and `rejections.json` from
`directory` and checks that every encoding case encodes to its `canonical_hex`
and reads back to the same value, and that every rejection case is refused by the
strict decoder. Both the value-level and the body-level encoding cases are
checked with the same two assertions, so the nine `TxBody` bodies are covered by
this SDK. `counts` is `{ values, bodies, rejections }` and `skipped` names any
vector file that was absent (currently only `encoding-bodies.json` can be). The
module also has a CLI entry that runs it on
`process.argv[2] ?? 'conformance/vectors'`.

## Scope

This package covers the deterministic core a client needs — the codec, the
identifiers and the vector check. It does **not** implement the economic engine,
consensus, networking or key management; those belong to a node, not to a client
binding.
