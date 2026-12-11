# Glossary

Defined once, used everywhere. Where a term has a precise meaning in the code,
the crate and symbol are named.

**Adoption** — an ecosystem that *implements* UVO (e.g. Codwen). An adopter never
owns the standard.

**Asset class** (`uvo-value::AssetClass`) — the namespace that decides which
quantities are comparable. Two objects of different asset classes are never
fungible (INV-14).

**Authority** — the right to make a state transition. Held by an *identity*, or
delegated by a signed *mandate*. Never implicit, never granted to a model.

**Canonical encoding** (`uvo-format`) — the one byte string a value maps to under
UVO's deterministic CBOR profile: the core requirements of RFC 8949 §4.2.1
**plus** UVO's own explicit answer to every RFC 8949 §4.2.2 choice (UVO-0002
§4.7). RFC 8949 §4.2.1 alone does **not** yield one byte string — §4.1 leaves the
enforcement to the protocol and UVO adds it — so a decoder refuses anything that
is not already canonical. This "one byte string" holds **only inside UVO's CBOR**;
a UVO surface expressed through the W3C VC/JSON-LD path canonicalises with
**RDFC-1.0** (`https://www.w3.org/TR/rdf-canon/`) instead.

**Commitment** (`uvo-state::State::commitment`) — the SHA-256 of the canonical
state encoding; two nodes that agree on the state agree on one 32-byte value.

**Decision** — a governance record of a normative change, with alternatives and
compatibility impact. Required for a change to an encoding, id or invariant.

**Delegate** — the holder of an authority given by a *mandate*.

**Deterministic** — same inputs, same output, on every machine: `F(S,T)=S'` reads
no clock, no network and no environment.

**Device** (`uvo-hide::Device`) — one key pair of an identity, named by the hash
of its verifying key. A device acts; it never owns.

**Domain** (`DomainId`) — a separately-finalised economic space. Value and
authority do not silently cross between domains (INV-10, INV-20).

**Entity** (`EntityId`) — an identity's 32-byte name, equal to a HIDE log root.
Stable across recovery (INV-18).

**Genesis** — the local, deterministic economic experiment. It launches no
token, no network and no custody.

**HIDE** — the identity and cryptography layer UVO consumes
(`github.com/hide-protocol/hide`, pinned `0.10.0`). UVO adds no primitive.

**Identity** (`uvo-hide::Identity`) — a hash-linked log of signed device events,
not a key. What owns value.

**Invariant** — a property that must always hold (INV-01 … INV-20). The real
specification.

**Issue** — create value of an asset class; only the issuer may (INV-04).

**Lead / main agent** — in this repository's build process, the single agent that
owns shared files and integration; subagents own disjoint files.

**Lock** (`uvo-ownership::Lock`) — an encumbrance that suspends transfer rights
over objects (INV-13).

**Mandate** (`uvo-authority::Mandate`) — a signed, scoped, bounded, revocable
authority from a principal to a delegate. The mechanism that gives AI no implicit
authority.

**Object** (`uvo-value::ValueObject`) — the unit of ownership: an amount of an
asset class, owned by an identity, spendable once.

**Owned vs shared** — an object is *owned* when only its owner's authority can
move it (no ordering needed); *shared* when a transition depends on other
participants (ordering needed). Object classes must state which they are.

**Principal** — the identity granting a *mandate*.

**Profile** — a deployment configuration with its own guarantees and trust
assumptions (local registry, bank, federated, public).

**Quantity** (`uvo-types::Quantity`) — an exact `u128`. Never a float.

**Rejection** (`uvo-execution::Rejection`) — a typed refusal with a
machine-readable code, one per invariant it enforces.

**Revocation** — removing a device from an identity's trusted set. Not
retroactive: entries signed before removal stay valid.

**Signature suite** — a numbered algorithm set (suite 1 = hybrid Ed25519 +
ML-DSA-65). A new scheme is a *new* id; suite 1 is never mutated.

**Standard** — the union of the specifications plus the invariant status plus the
conformance vectors. Implementations define it; authors do not.

**State** (`uvo-state::State`) — the authoritative set of objects, identities,
mandates, locks and applied transactions for one domain.

**Transition** — an authorized change `T : S → S'`, accepted only when
`Valid(S,T)` holds.

**Vector** (`conformance/`) — a frozen input with an expected outcome. Acceptance
vectors must be accepted; rejection vectors must be refused. Two implementations
must agree on all of them.

**Witness** — a third party that cosigns a transparency checkpoint. No witness
network is operated (see `docs/limitations.md`).
