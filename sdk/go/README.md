# uvo-sdk-go

A Go client binding for the **UVO** protocol's deterministic core: canonical CBOR
(RFC 8949 §4.2.1), a strict decoder, and the identifier derivations the
specification fixes.

Standard library only — no third-party modules, no state, no network.

> **This SDK is a client binding.** It encodes, decodes and hashes UVO values so
> an application written in Go can speak the protocol. It is not a node: it holds
> no ledger, applies no economic engine and reaches no network. It produces the
> same bytes as the reference implementation for the same value.

## Module

```
module github.com/uvo-protocol/uvo-sdk-go
go 1.22
```

## Install

```sh
go get github.com/uvo-protocol/uvo-sdk-go/uvo
```

## API

All identifiers are fixed-length byte arrays (`[32]byte`); a helper prints one as
lowercase hex with `hex.EncodeToString(id[:])`.

### Canonical CBOR — `uvo.Encoder`

```go
e := uvo.NewEncoder()
e.Map(2)
e.Uint(1)          // key 1
e.Uint(0)          // value 0
e.Uint(2)          // key 2
e.Bool(true)       // value true
hex := hex.EncodeToString(e.Out()) // a2010002f5
```

| Method | Writes |
| --- | --- |
| `Uint(uint64)` | an unsigned integer (major type 0) |
| `Quantity(*big.Int) error` | an amount: a plain integer when it fits in 64 bits, else a minimal tag-2 bignum |
| `Bytes([]byte)` | a byte string (major type 2) |
| `Text(string)` | a UTF-8 text string (major type 3) |
| `Array(int)` | an array header (major type 4) |
| `Map(int)` | a map header (major type 5) |
| `Bool(bool)` | `false` / `true` |
| `Null()` | `null` |
| `Out() []byte` | the encoded bytes |

### Values — `uvo.Value`

A `Value` is a decoded value of one `ValueType` (`TypeUint`, `TypeBytes`,
`TypeText`, `TypeBool`, `TypeNull`, `TypeArray`, `TypeMap`); only the field
matching its type is meaningful.

```go
raw, err := uvo.EncodeValue(value)   // Value -> canonical CBOR
value, err := uvo.DecodeValue(raw)   // canonical CBOR -> Value (rejects non-canonical input)
```

`DecodeValue` refuses every non-canonical encoding: non-shortest integers,
indefinite lengths, reserved additional information, floats and undefined simple
values, non-ascending or duplicate map keys, a non-minimal bignum, and trailing
bytes.

### Identifiers — `uvo.TaggedHash` and friends

```go
func TaggedHash(domain string, parts ...[]byte) [32]byte
func AssetClassID(symbol string, decimals uint8, issuer [32]byte, domain [32]byte) [32]byte
func ObjectID(asset [32]byte, amount *big.Int, owner [32]byte, createdBy [32]byte, index uint32) [32]byte
func LockID(objects [][32]byte, holder [32]byte, reason string, nonce uint64) [32]byte
```

`TaggedHash` is the primitive every id is built on:

```
sha256( u64be(len(domain)) || domain || for each part: u64be(len(part)) || part )
```

Prefixing every segment with its byte length makes the concatenation
unambiguous.

### Conformance — `uvo.VerifyVectors`

```go
func VerifyVectors(dir string) (bool, []string)
```

Reads `encoding.json`, `encoding-bodies.json` and `rejections.json` from `dir`.
For every encoding case — in both `encoding.json` and `encoding-bodies.json` —
it checks the canonical bytes are produced and decode back to the same value;
for every rejection case it checks the bytes are refused. Returns whether all
passed and one line per case.

`encoding.json` holds value-level cases. `encoding-bodies.json` holds the nine
**TxBody** maps of the transaction instructions added to UVO-0005 (kinds 7..15,
including PLEDGE (12), LEND (13), ATTEST (14) and PROVE (15)). A body is the map
whose hash **is** the transaction id, so these cases pin the exact bytes every
implementation must produce for those instructions — without them the SDK would
agree on values but never check a transaction id.

All three files (`encoding.json`, `encoding-bodies.json` and `rejections.json`)
are **required**: the runner fails loudly if any is missing, so a checkout
without one of them cannot silently pass.

## Running the vectors

From the module root (`sdk/go`):

```sh
go run ./cmd/uvovectors E:\gh\uvo\conformance\vectors
```

The command prints one `ok …` / `FAIL …` line per case, a `PASS …` count line
and a summary, and exits non-zero when any case fails:

```
PASS uvo-sdk-go: 30 encoding cases (21 values + 9 bodies) and 20 rejections in E:\gh\uvo\conformance\vectors
uvovectors: checked encoding.json, encoding-bodies.json and rejections.json in E:\gh\uvo\conformance\vectors
uvovectors: 50 passed, 0 failed
uvovectors: OK
```
