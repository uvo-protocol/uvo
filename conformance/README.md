# Conformance

The frozen vectors, the differential harness, and the independent
implementations. This directory is what makes UVO a *standard* rather than one
program: every implementation listed in
`harness/implementations.json` must pass every vector, and the launch gate is
that at least **two independent** implementations agree.

## Run it

```powershell
node conformance/harness/run.mjs --require-complete
```

`--require-complete` fails if fewer than two implementations are registered or if
a vector kind is missing. Set `UVO_CLI_BIN` to a prebuilt `uvo` binary to skip
`cargo run` for the Rust reference.

## Registered implementations

`harness/implementations.json` lists the implementations the harness drives. An
entry may declare a `kinds` array (default `["*"]`); the harness then only feeds
it vectors of those kinds. Three kinds of entry are registered:

- **Full independent implementations**
  (`kinds: ["encoding", "rejections", "scenario"]`, run every standard vector):
  `rust-reference` (the reference), `independent-js`, `independent-go` and
  `independent-python` — four implementations in four languages, none sharing a
  lineage with another, agreeing on the frozen vectors.
- **The SDK bindings** (`kinds: ["encoding", "rejections"]`): `sdk-node`,
  `sdk-python` and `sdk-go`. Each is a *codec* binding, not an engine, so it is
  fed only the encoding and rejection vectors, re-checking the canonical codec
  through the published binding (`sdk/*/harness*`).
- **The transport refusal runner** (`kinds: ["net-refusals"]`): `uvo-transport`,
  which runs `cargo run -p uvo-transport --bin net-refusals` against its OWN
  vectors (`"vectors": ["crates/uvo-transport/vectors/net-refusals.json"]`, see
  *net-refusals* under *Vector kinds*). The transport refusal vectors live with
  the transport implementation, **not** in the shared `conformance/` corpus, so
  the reference engine's "every vector file" walk over `conformance/` does not
  meet a kind it does not implement; the core implementations also declare the
  three standard kinds explicitly rather than `["*"]`.

`--require-complete` counts registered implementations and the vector *kinds
present among the vectors*; it does not require every implementation to cover
every kind, so a codec binding registered for a subset does not affect it.

## Layout

```
vectors/encoding.json        acceptance: a typed value -> its canonical bytes
vectors/encoding-bodies.json acceptance: the BURN/CONSUME TxBody maps (UVO-0005)
vectors/rejections.json      rejection: bytes a canonical decoder MUST refuse
scenarios/*.json             declarative economic runs with expected outcomes
harness/run.mjs              the differential harness
harness/implementations.json the implementations it drives (with `kinds`)
implementations/independent-js/  an independent implementation (no uvo-* crate)
implementations/independent-go/  an independent implementation (no uvo-* crate)
implementations/independent-python/  an independent implementation in Python
../crates/uvo-transport/vectors/net-refusals.json  the transport refusals (that implementation's own vectors)
```

## Vector kinds

- **encoding** — each case is `{id, value, canonical_hex}`. The implementation
  must produce exactly `canonical_hex` from `value` and read it back to the same
  value.
- **rejections** — each case is `{id, canonical_hex, reason}`. The decoder must
  refuse the bytes.
- **scenario** — a list of operations over symbolic identities, each with an
  expected `{ok}` or `{ok:false, code}`, plus optional final-balance assertions.

### net-refusals

A network-layer kind, run only by `uvo-transport` (the crate `crates/uvo-transport`
implements the conforming-peer foundation of UVO-0008). Each case is
`{id, row, trigger}`, where `row` names a row of the UVO-0008 §3 refusal table
(`R-1`..`R-11`) and `trigger` is either:

- `{kind: "frame-hex", value: "<hex>"}` — a raw frame the runner decodes as a
  transaction frame, expecting a framing refusal (`R-4`..`R-7`); or
- `{kind: "scenario", value: "<name>"}` — a named scenario the runner
  reconstructs with the crate's public API (authentication, replay, snapshot).

The runner prints one JSON line (`{"ok":…,"passed":…,"checks":N,"results":[…],
"failures":[…]}`) and fails on an empty case list. The vector file is
`crates/uvo-transport/vectors/net-refusals.json` (this implementation's own
vectors, declared in `harness/implementations.json`).

## Scenarios

Scenario files drive a shared op vocabulary: symbolic identities (`identity`,
`identity_update`), value movement (`issue`, `transfer`,
`burn`/`consume`/`redeem`, `exchange`), encumbrance (`lock`, `lease`, `pledge`,
`lend`, `unlock`), authority (`delegate`, `revoke_mandate`) and attestations
(`attest`, `prove`). A `lock`, `lease` or `pledge` op records the lock it
places, so a later `unlock` names it by the op that placed it (or embeds its id
as hex); a `delegate` op records the mandate it grants, so a later
`revoke_mandate` does the same. Together the scenarios reach every one of the
sixteen instructions.

| Scenario | What it covers |
|---|---|
| `genesis.json` | the Genesis run: issue, transfer, identity update, delegation, double-spend refusal, recovery, bad signature |
| `invariants.json` | rejection-focused: authorisation, conservation, mandate limits and a locked object, each refused |
| `burn-consume.json` | BURN and CONSUME: issuer vs owner authority, spent and locked refusals, the supply fall |
| `redeem.json` | REDEEM: the two-sided holder-and-issuer rule, and its refusals |
| `exchange.json` | EXCHANGE: two atomic legs, every input of both legs authorised, joint failure |
| `lease.json` | LEASE: placement rules, and the gates a leased object is refused at |
| `pledge.json` | PLEDGE: placement rules, and the gates a pledged object is refused at |
| `lend.json` | LEND: possession transfer, the recorded obligation, repayment, borrower default |
| `attest.json` | ATTEST: one recording per triple, attester and subject rules, refusals |
| `prove.json` | PROVE: presentation by the attester, repeatable, changes nothing |
| `unlock.json` | UNLOCK against all three lock producers: the owner opens its own lock; a lease is released by the lessee and a pledge by the pledgee, never by the owner (INV-13); an unknown or already-removed lock is LockNotFound |
| `revoke_mandate.json` | REVOKE MANDATE: principal-only, MandateMissing, the delegated spend refused after revocation while the owner's own signature still lands, revoke again |

## The derivations an implementation must reproduce

These are fixed by the specification, so a second implementation can be written
from this section alone.

```
entity_of(name) = sha256(utf8("UVO/scenario/entity/" + name))
device_of(name) = sha256(utf8("UVO/scenario/device/" + name))
root_of(name)   = sha256(utf8("UVO/scenario/root/" + name))
domain(id)      = sha256(utf8("UVO/scenario/domain/" + id))
chain(id)       = sha256(utf8("UVO/scenario/chain/" + id))

tagged_hash(domain, parts) =
    sha256( u64_be(len(domain)) || domain
            || for each part: u64_be(len(part)) || part )

asset_class_id(symbol, decimals, issuer|null, domain) =
    tagged_hash("UVO/1.0 asset-class",
                [ utf8(symbol), [decimals], issuer || 32 zero bytes, domain ])

object_id(asset, amount, owner, created_by_tx, output_index) =
    tagged_hash("UVO/1.0 object",
                [ asset, amount_as_16_byte_be, owner, created_by_tx,
                  output_index_as_4_byte_be ])

lock_id(objects, holder, reason, nonce) =
    tagged_hash("UVO/1.0 lock",
                [ *objects, holder, utf8(reason), u64_be(nonce) ])

tx_id(transaction) = sha256(canonical(transaction))
mandate_id(mandate) = sha256(canonical(mandate_body))
```

In a scenario, every declared signer is treated as cryptographically verified
unless its device name appears in that operation's `signature_invalid` list. This
is deliberate: the conformance surface is the **deterministic core** (encoding
and economic rules), which an independent implementation can reproduce exactly,
while signature validity is HIDE's job and needs no re-implementation.

## Adding a vector

A vector change is a specification change. Add the case, make **both**
implementations pass it (fix the implementation, not the vector, unless the vector
was wrong), and note it in the changelog. A vector that only one implementation
can pass is a defect, not a conformance rule.

## What the vectors do NOT cover

Cryptography (HIDE), network behaviour, consensus, and cross-domain finality.
Also the escrow protocol: `crates/uvo-escrow` composes engine instructions into
an escrow with a conditional release (UVO-0012) but adds no instruction of
its own, and no scenario in this corpus drives the crate's plan. The CLI can
now drive the escrow protocol end to end (`uvo escrow`), with a deterministic
digest frozen byte-exact by a test in `apps/uvo-cli/src/escrow.rs`, but that is
a CLI-level demonstration, not corpus coverage.
See `docs/limitations.md`.
