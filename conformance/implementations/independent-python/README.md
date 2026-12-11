# independent-python — a third independent UVO implementation

A single-file, engine-complete implementation of the UVO deterministic core, in
Python 3.12+ using **only the standard library**. It is the third *independent*
implementation (after `independent-js` and `independent-go`) that the
differential harness runs against the frozen vectors.

## Independence

`run.py` imports **no `uvo-*` crate** and, equally, **no SDK** — it does not
import the published Python binding `codwen_uvo`. It was written fresh from
`conformance/README.md`, the `UVO-0005` bodies note and `docs/limitations.md`,
in a fourth language (the others are Rust, JavaScript and Go). Signature
validity is **modelled**, exactly as the other implementations model it: a
declared signer is treated as verified unless its device name appears in the
operation's `signature_invalid` list, so no HIDE / ML-DSA-65 primitive is
re-implemented (`docs/limitations.md`).

It reproduces:

- the canonical CBOR codec (RFC 8949 §4.2.1) — encoder and strict decoder,
- the transaction identifier and every id derivation the spec fixes,
- the economic engine `F(S, T) = S'` with the same rejection codes.

## Run it

The harness invokes it once per vector file, with the vector path as the last
argument (cwd = repository root):

```powershell
python conformance/implementations/independent-python/run.py conformance/vectors/encoding.json
python conformance/implementations/independent-python/run.py conformance/scenarios/genesis.json
```

The last line of stdout is exactly one JSON object, the frozen verdict contract:

```json
{"impl":"independent-python","file":"…","kind":"encoding","passed":true,
 "results":[{"id":"uint-0","ok":true,"detail":null}]}
```

Exit code `0` when every case passes, `1` on any failure, `2` on bad usage.
Human-readable progress (if any) goes to stderr.

## Covered vectors

| file | kind |
|---|---|
| `conformance/vectors/encoding.json` | `encoding` |
| `conformance/vectors/encoding-bodies.json` | `encoding` |
| `conformance/vectors/rejections.json` | `rejections` |
| `conformance/scenarios/*.json` (10) | `scenario` |

All 13 frozen vector files pass.
