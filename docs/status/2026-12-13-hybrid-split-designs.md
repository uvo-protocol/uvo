# The three ways to split a hybrid signature — what each holds, and what it leaves open

- **Prepared:** 2026-12-13.
- **Feeds:** `governance/DECISIONS.md` **OWN-5 (a)** — the platform choice in
  `docs/status/2026-12-13-own-5-and-own-6-decision-input.md`, whose last table
  names these three designs in five lines each.
- **Closes:** nothing. This is engineering analysis of the shapes the answer can
  take. It endorses no vendor and no product, it commissions nothing, and it does
  not satisfy any acceptance criterion in `docs/audit-scope.md` § *Condition (2)*.
- **Standing:** `governance/LEVELS.md` §7 (Security Ready) is **Not met**; the
  authority on what is asserted but not demonstrated is `docs/limitations.md`
  (*Cryptography*, bullet *No hardware key protection*).

## 1. The invariant that shapes every split

A UVO signature is **one blob** that carries **two halves**, and verification
requires both (`crates/uvo-hide/src/lib.rs`, `HybridVerifier`; the negative test
that pins it is `crates/uvo-hide/tests/signer_abstraction.rs`,
`the_hybrid_blob_carries_both_halves`). Measured against the pinned crate
(`hide-sign 0.10.0`, the version this repository compiles against):

- **Both halves come from one 32-byte seed.** `SigningIdentity` derives the
  Ed25519 key and the ML-DSA-65 key from the same seed by HKDF under two different
  info strings (`hide-sign 0.10.0`, `src/lib.rs:140-141`). There is no "classical
  secret" and "post-quantum secret" that could live in two places: at HIDE's level
  there is one seed, and the halves are two views of it.
- **One call signs both halves.** `SigningIdentity::sign(context, message)`
  builds the payload, signs it with each half and concatenates the two encodings
  into the return value (`sign`, `src/lib.rs:167-176`).
- **The payload is HIDE's, and it is not public.** The half-signatures are over
  `bind(context, message)` — a **private** function (`fn bind`,
  `src/lib.rs:300`), not an exported one. The individual half lengths are private
  too (`ED25519_SIGNATURE_LEN = 64`, `ML_DSA_SIGNATURE_LEN = 3309`, both
  `const`, `src/lib.rs:36-38`); only their sum is public (`SIGNATURE_LENGTH`,
  `src/lib.rs:43`).
- **The split, if one is wanted, is HIDE's to make.** HIDE offers no public API
  that takes an already-produced half and returns a hybrid blob, and none that
  takes two key holders. Its own two exceptions are narrow and deliberate: the
  Ed25519 half alone for the SSH agent (`ed25519_seed()`,
  `src/lib.rs:195-197`), and `sign_application` (`src/lib.rs:181-194`).

**The consequence, stated once and carried through the three designs below:**
because both halves sign a payload produced by a private `bind`, assembling a
hybrid signature in UVO from two separately-held keys would mean reimplementing
part of HIDE's construction inside UVO. The standing rule forbids exactly that —
HIDE is pinned at `=0.10.0` precisely so that UVO adds no primitive and no
construction of its own (`AGENTS.md`, *Never invent crypto*; `crates/uvo-hide`,
"never reimplements"). A split that HIDE cannot express is therefore not a
platform decision; it is a HIDE version decision.

## 2. What the seam already makes possible

Independent of the design chosen, the substitution point exists and is measured
(`crates/uvo-hide/src/lib.rs`, `pub trait DeviceSigner`): the public half, a
signing operation and a device id, taken by `sign_tx`, `sign_mandate` and
`crates/uvo-net`'s `Envelope::sign` in place of a concrete `Device`. The trait
carries **no key-material accessor**, deliberately — `Device::seed` is not part of
it — so a device-backed implementor *can* be non-exportable while today's
software `Device` stays exportable. Introducing the seam satisfied no criterion;
it is the socket the chosen platform plugs into.

## 3. Design 1 — both halves in one device

**The shape.** One key object in one secure element; the device produces the
whole hybrid blob. The host passes `(context, message)` in and receives
`SIGNATURE_LENGTH` bytes out.

**What it holds.** The seed — the one seed that is both halves — never enters
process memory, so the criterion's *"the private key is never extractable from
that device through the interface UVO uses"* becomes a property a platform can be
tested for rather than a hope. It is the only one of the three designs that holds
the property for the whole signature, because it is the only one where one
custodian owns both halves.

**What it leaves open.**

- **Availability, not design.** It requires an element that produces **both**
  Ed25519 and ML-DSA-65 under one context. Which platforms can is an open
  question in `docs/status/2026-12-13-own-5-and-own-6-decision-input.md`, whose
  table states one cited capability and marks every other row as unverified.
- **Presentation, if the element signs digests only.** Some key stores take a
  digest and not an arbitrary message. The device must then be given what HIDE
  would have bound; that is a HIDE-side question, and it is the first thing to
  settle with whichever platform answers the availability question.
- **The oracle problem.** A device that will sign *any* `(context, message)` pair
  it is handed is a signing oracle (§6). Non-extractability and non-usability are
  different properties, and the criterion names only the first.

**What the test the criterion names must assert.** That the signature in the tree
came from the device-backed implementation, not from a software seed — and, for
this design only, that the same implementation produced **both** halves, so a
later edit cannot quietly route one half back to software.

## 4. Design 2 — the classical half in the device, the post-quantum half in software

**The shape.** An element holds only a classical key (the half a TPM or a
classical keystore can hold today); the ML-DSA-65 half stays in software; the two
are combined into one UVO signature.

**What it would hold.** The classical half would be non-exportable.

**What it leaves open — precisely, because this is the design most likely to be
described wrongly.** A disclosure of **one half is not a forgery**: verification
requires both, so an attacker holding only the ML-DSA secret still cannot produce
a signature that verifies (`the_hybrid_blob_carries_both_halves`). What breaks is
not the signature's soundness but the **key-custody claim**: the seed from which
both halves derive is exactly the object `Device::seed` exports today, so the
property "the private key is never extractable" would hold for one half and not
for the other, and the record would have to say *that* rather than that the hybrid
is hardware-backed. A criterion stated for "the private key" is not met by a
mechanism that protects one of the two secrets the signature is built from.

**Reachability, measured today: blocked through the pinned interface.** This is
the finding of this document. The halves are not separable through
`hide-sign 0.10.0`: the payload is built by a **private** `bind(context, message)`
(`src/lib.rs:300`), the half lengths are private consts (`src/lib.rs:36-38`), and
no public entry point assembles a blob from supplied halves (`src/lib.rs:167-176`
is the only producer). Combining a device-held classical half with a
software-held post-quantum half inside UVO would therefore require UVO to
reproduce HIDE's payload binding and the blob layout — a construction of our own,
which the invariants forbid. The design becomes reachable in exactly two ways,
and both are outside this repository's authority today:

1. **HIDE exposes a split/assembly API** (for example, a hybrid combiner that
   accepts two half-signatures plus the context/message, or an identity that
   wraps an externally-held half). That is a change to `hide-sign`, whose version
   is pinned at `=0.10.0` and whose internals this repository does not modify.
2. **UVO reimplements `bind` and the layout.** Out of bounds: it adds a
   construction UVO does not own, it duplicates a surface HIDE is the authority
   for, and it would have to be re-audited against HIDE's own bytes.

There is a third path that is *not* a split and should not be mistaken for one: an
element that holds the **HIDE seed** and refuses to export it, producing either
the whole blob itself or the two half-signatures through HIDE's own code running
in a trusted execution environment. That is Design 1 with the seed as the unit of
protection, and it is reachable the moment such an element exists.

**What the test the criterion names must assert.** Which half is device-held. A
test that only asks "was the signer not a software seed holder?" would pass while
half the criterion was unmet, which is the failure mode this design invites.

## 5. Design 3 — both halves non-exportable in software, enforced by the platform

**The shape.** No element holds a distinct key; instead the platform's own store
holds the seed and refuses to return it, and the production signer type exposes no
way to read it out.

**What it holds.** Nothing more than the platform guarantees. The honest content
of this design is the **absence of an export path in the code that runs**: today
`Device::seed` returns the raw 32 bytes and `Device::from_seed` rebuilds the
device from them (`crates/uvo-hide/src/lib.rs`), and the CLI uses that path
(`apps/uvo-cli/src/genesis.rs`). This design counts only if the production path
uses a signer whose trait has no accessor — which `DeviceSigner` already is — and
if the platform behind it genuinely refuses export.

**What it leaves open.**

- **It is a platform claim, not a code claim.** Nothing this repository can test
  proves that an operating-system store refuses to hand the seed back; that is
  the platform's assertion, and it belongs in the audit scope as an assumption.
- **The counterexample remains in the tree.** Keeping `Device::seed` is
  legitimate — it is how a founder device is backed up and restored — but a
  deployment that uses it has no non-exportable key, however restrictive the
  platform is. The distinction must live in the record, not in an implication.

**What the test the criterion names must assert.** That the signer in use exposes
no key material, and that the software-seed path is not reachable from the
production entry points. The second half is what makes this design falsifiable
rather than declarative.

## 6. The question all three share: a signer is an oracle

A device that signs any `(context, message)` pair it is asked to sign can be made
to sign *anything*, and a stolen device then spends until a revocation lands
(`docs/threat-model.md`, *Key theft*). HIDE documents the doctrine that follows —
an application-facing signing entry point must refuse the reserved `HIDE/`
contexts precisely so that a key holder cannot be turned into a source of
identity-log entries or container signatures (`sign_application`, `hide-sign
0.10.0`, `src/lib.rs:181-194`; `RESERVED_CONTEXT_PREFIX`, `src/lib.rs:54-58`).

For every design above this means the platform question has **two** parts, and the
second is not about key storage: *will the element sign only what UVO asks it to,
under the context UVO intends?* UVO's own contexts do not collide with HIDE's
reserved prefix (`TX_CONTEXT` and `MANDATE_CONTEXT`,
`crates/uvo-hide/src/lib.rs`), so the answer is a property of what the platform
exposes to its caller, not of the bytes UVO signs.

## 7. What the three designs have in common, and what none of them does

**In the tree already, and unchanged by the choice:**

- the seam (`DeviceSigner`) and the three call sites that take it;
- a negative test that pins the hybrid requirement and the substitution point
  (`crates/uvo-hide/tests/signer_abstraction.rs`, `crates/uvo-net/tests/signer_seam.rs`);
- a guard that fails when a new place starts materialising key material without an
  explicit reason (`scripts/check-key-material-sites.mjs`, markers
  `key-material-ok:`), so a fourth design cannot appear silently;
- the same verification path and the same frozen vectors, because none of the
  designs changes a wire format, a context string or a suite id.

**None of the three:**

- exists. There is no device-backed signer in this tree, so no criterion in
  `docs/audit-scope.md` § *Condition (2)* is met by any of them.
- adds cryptography. HIDE stays pinned at `=0.10.0`; whichever design is chosen,
  what changes is **where a signer is plugged in**, and nothing about the
  signature scheme.
- names a vendor. The platform questions in
  `docs/status/2026-12-13-own-5-and-own-6-decision-input.md` are open, and the
  one cited capability is that document's source, not a recommendation here.

**What the record must carry when the choice is made:** which design, which
platform, which half (or halves) the device holds, whether the element signs
digests or messages, what the platform asserts about export, and which of the
criterion's five clauses the evidence actually closes.

## 8. Which clause of Condition (2) each design closes

The criterion has five clauses (`docs/audit-scope.md` § *Condition (2)*), and it
counts as met only when **all** of them hold. Read this table as
"what the design would close **if the platform it needs existed and asserted what
it must**", not as a status: nothing exists yet, so the honest current value of
every cell is *not closed*. The cells that say **needs the mechanism** are the
ones the platform choice and its implementation would settle; the cells that say
**cannot** are structural, and no platform can rescue them.

| Clause | 1. Both halves in one device | 2. Classical in device, ML-DSA in software | 3. Both halves non-exportable, platform-enforced |
|---|---|---|---|
| (i) A signing key is held by a **device** rather than a software seed read into memory | Closed for the whole signature — the one seed that is both halves stays in the element | **Half only, and structurally so**: the ML-DSA half stays a software seed, so the clause is false as written ("a signing key" for this scheme is the seed both halves derive from) | Closed — the criterion's own parenthetical counts a platform keystore as a device — provided the production signer exposes no accessor (`DeviceSigner` is already free of one) |
| (ii) A **named mechanism** for at least one platform, precisely enough to build against | Needs the mechanism: the named element must produce **both** halves under one context | Needs two mechanisms and an assembly step HIDE does not offer (§4) | Needs the mechanism: the platform store must hold the seed and refuse to return it |
| (iii) The private key is **never extractable** through the interface UVO uses | Needs the platform's export refusal; this repository cannot test someone else's store | **Cannot**: one of the two secrets is a software seed, which is exactly the object `Device::seed` exports | Needs the platform's export refusal, and the production path must not call `Device::seed` |
| (iv) A **documented signing path** | Closed once (ii) holds: the seam is the path, and the element's own documentation describes how it signs | **Cannot** while (ii) is unreachable through the pinned interface | Closed once (ii) holds |
| (v) A **test that fails** when the software-seed path is used | Needs the mechanism — there is nothing to prefer yet | Needs the mechanism, and it would have to assert **which half** is device-held, or it would pass while (iii) was false | Needs the mechanism; this is the design whose test is cheapest to write, because the assertion is "the production signer exposes no key material", which `DeviceSigner` already makes checkable |

Two consequences worth stating plainly, because they decide how the platform
question is asked:

- **Design 2 cannot be repaired by choosing a better device.** Its failure is in
  clause (iii): one of the two secrets is a software seed by construction, and the
  hybrid is only as protected as its weaker half. It is reachable at all only if
  HIDE exposes an assembly interface (§4).
- **Designs 1 and 3 differ only in who holds the seed**, not in what UVO does: in
  both, the production signer is a `DeviceSigner` with no accessor, and the
  difference — an element that produces signatures versus a store that holds a
  seed it will not return — is a platform property that the audit scope will have
  to take as an assumption or test on the platform.
