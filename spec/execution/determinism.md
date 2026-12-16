# UVO-0005b — Determinism

**Status:** implemented (`crates/uvo-execution::apply`, `crates/uvo-transaction`,
`crates/uvo-format`).
**Depends on:** UVO-0001b (state and invariants), UVO-0002 (`value/binary.md`,
canonical CBOR), UVO-0005 (`execution/instructions.md`).
**Normative references:** `docs/invariants-status.md` (`INV-05`, `INV-07`,
`INV-12`).
**Implementation of record:** `crates/uvo-execution/src/lib.rs`
(`fn apply`, `enum RejectionCode`, `enum Decision`), `crates/uvo-transaction/src/lib.rs`
(`Transaction::id`), `crates/uvo-authority/src/lib.rs` (`fn evaluate`).

The key words **MUST**, **MUST NOT** and **SHOULD** are to be interpreted as
described in RFC 2119.

---

## 1. The transition function `F(S, T) = S'`

UVO is a state machine. A **state** `S` is the authoritative record of an
economic domain; a **transaction** `T` is the unit of change; the function

```text
F(S, T) = S'      (accept)   or   F(S, T) = ⊥      (reject with a Rejection)
```

is the whole semantics. `S'` is the state after `T`; `⊥` is a typed rejection
(§6). There is no third outcome and no side channel.

```rust
pub fn apply(state: &State, tx: &Transaction, auth: &AuthReport) -> Result<State, Rejection>
```

### 1.1 The transition is a pure function

`apply` MUST depend on **nothing but its arguments**. For identical
`(state, tx, auth)` it MUST return an identical result, on any machine, in any
process, at any wall-clock time. Concretely, `apply` MUST NOT:

- read a **clock** or any source of wall time (no `SystemTime::now`,
  `Instant`, `chrono::Utc::now`);
- perform **I/O** — no filesystem, no network, no environment variables, no
  random number generation, no FFI;
- consult any **global** or thread-local mutable state, or any cache whose
  contents depend on the process history.

`INV-05` states this as a property, and its negative test holds the inputs fixed
while changing the process environment to prove the output does not move.

### 1.2 The transition is atomic

`apply` clones the input state, builds the candidate `S'` from the clone, and
returns **only** a fully-valid `S'`. If any instruction-specific applier returns a
`Rejection`, the input `state` is left byte-for-byte unchanged (`INV-06`). On
success, exactly two bookkeeping fields advance:

- `next.applied.insert(tx.id())` — records the transaction as finalised
  (`INV-12`);
- `next.seq += 1` — the monotonic sequence number.

Nothing else is mutated outside the chosen applier.

### 1.3 The authority split is part of determinism

Signature **validity** is not decided here. The caller verifies every declared
signer's hybrid signature (Ed25519 + ML-DSA-65, via HIDE; UVO-0004) and records
the verdict in an `AuthReport` (`mark_verified(identity, device)`). `apply`
consumes that report and decides only the **economic** question — is this signer
*allowed* to do this, here, for this amount.

This split is what makes the transition reproducible without re-implementing
post-quantum cryptography: an independent implementation reproduces every
acceptance and rejection vector by supplying the same `AuthReport`, so
`AuthReport` is **part of the input** to `F`. Changing the report changes the
result; that is deliberate, and it is the only place a cryptographic fact enters
the economic function.

---

## 2. No floating point in any economic field

Every economic quantity is an **unsigned 128-bit integer** (`Quantity`, wrapping
`u128`). There MUST be no `f32`, `f64`, decimal floating point, or any
fixed-point encoding whose arithmetic can round, anywhere in `S`, `T`, or the
rejection decision. The reasons are normative, not stylistic:

- IEEE-754 arithmetic is not associative and not portable bit-for-bit across
  platforms for the same source expression; two independent implementations
  would disagree on some inputs, breaking `INV-05` and the launch gate.
- Rounding would silently violate conservation (`INV-01`): the law is
  `sum(inputs) == sum(outputs)` over integers, exact.
- Money must be exact. `1.0 / 3.0` has no economic meaning here.

Verified consequences of the integer rule:

- **Conservation is checked with `checked_add`** on `Quantity`; overflow is a
  `ConservationViolation`, never a wrap-around (`apply_transfer`).
- **Balances are unsigned.** A debit that would go negative cannot be
  represented; the transition is refused structurally rather than by a sign test
  (`INV-11`).
- **Spending limits** are compared as integers: `spent_so_far + amount <= limit`
  with `checked_add`, `LimitExceeded` on overflow (`uvo-authority::evaluate`).
- **Deltas for accounting** are computed as `i128` differences of `u128` values
  (`uvo-execution::delta`) and summed, so `Σ deltas = 0` per conserved asset
  (`INV-19`) without ever leaving integer arithmetic.

Any proportion, rate, or ratio that a future instruction needs MUST be expressed
as an integer numerator/denominator pair with an explicit rounding rule stated in
its own specification. A specification that introduces a float economic field
contradicts this document and is invalid.

---

## 3. No external reads: time is a field, not a clock

A transition MUST NOT read the wall clock, the network, the environment, or any
other out-of-band input. Instead:

> **A "time" is a field of the transaction.** The transaction carries
> `timestamp: u64` — a *logical* time chosen and signed by the submitter.

That value is:

- **part of the hashed body** (§4), so it cannot be changed without changing the
  transaction id and invalidating the signatures;
- **the only "now" the engine sees.** Every time comparison uses `tx.timestamp`
  as `now`:
  - a **lock** is active unless it has an `expires_at <= tx.timestamp`
    (`Lock::is_active`; `INV-16`);
  - a **mandate** is evaluated with `now = tx.timestamp`, so `valid_from` /
    `expires_at` are decided deterministically (`uvo-authority::evaluate`;
    `INV-16`).

Why this matters — the same transaction replayed at a different wall-clock time
MUST produce the same verdict. `timestamp` being a signed input field is what
makes that true: the second evaluation sees the *same* "now" as the first. This
is the mechanism by which the protocol, not the environment, decides when a
mandate or a lock is in force.

The **nonce** (`nonce: u64`) is likewise a field: it is the submitter's
uniqueness authority, used (among other things) to make two otherwise identical
lock ids distinct (`Lock::derive_id(objects, holder, reason, tx.nonce)`).

### 3.1 Who supplies the stamp: the `TimeSource` seam

The stamp is **supplied by an adapter through a named seam** — never read by the
engine. `crates/uvo-transaction` defines:

- `trait TimeSource { fn now(&self) -> u64; }` — the supply interface,
  implemented by **adapters**: a CLI, a node, a test harness, the operator of a
  deployment;
- `FixedClock` — a deterministic clock frozen at one instant, for tests and
  scenarios;
- `SystemClock` — the machine's wall clock (UNIX seconds), for an adapter that
  trusts the host;
- `Transaction::stamped_with(source, domain, chain, nonce, body, signers)` —
  the constructor that takes the stamp from a `TimeSource`. It decides nothing
  but the stamp: its result MUST equal a direct construction with
  `timestamp = source.now()`.

Normative rules:

1. `apply` (and `validate`) MUST NOT call `TimeSource::now` or read any clock:
   the only "now" in `F(S,T)` is `tx.timestamp` (§1.1). The trait exists so
   that the supply decision is explicit, testable and per-profile
   (`docs/trust-model.md`, "Who supplies time, per profile") — not so that the
   engine may consult it.
2. A transaction MUST be fully stamped — timestamp included — before it is
   hashed or signed: `timestamp` is part of the identifier (§4.1), so a stamp
   applied after signing is invalid by construction.
3. Which clock an adapter trusts is a deployment decision, not a protocol rule.
   The protocol fixes no epoch: whatever the source reports is compared as-is
   against `valid_from`, `expires_at` and `due`. A deployment MUST be internally
   consistent about its epoch and unit across every adapter that stamps for the
   same domain; `SystemClock` reports UNIX seconds.

---

## 4. Transaction identity and the replay binding

### 4.1 The identifier

The transaction identifier is the **SHA-256 of the canonical body**:

```rust
pub fn id(&self) -> TxId {
    TxId::from_hash(uvo_crypto::sha256(&uvo_format::to_canonical(self)))
}
```

`to_canonical` produces the deterministic-CBOR encoding (RFC 8949 §4.2 profile,
UVO-0002) of the `Transaction` map (§5.8 of UVO-0005). The 6-entry map is, in
ascending key order:

| Key | Field | In the hash? |
|---|---|---|
| 1 | `domain` | **yes** |
| 2 | `chain` | **yes** |
| 3 | `timestamp` | **yes** |
| 4 | `nonce` | **yes** |
| 5 | `body` | **yes** |
| 6 | `signers` | **yes** |

Therefore the id **covers** the economic domain, the chain (ledger instance), the
logical time, the nonce, the whole body and the full declared signer set. Two
transactions that differ in **any** of these — by one byte — have different ids.

### 4.2 What is excluded, deliberately

The **signatures are excluded** from the hashed bytes. `SignedTransaction`
carries `tx` (the hashed body) and `signatures` (a vector of `TxSignature`)
separately. The identifier therefore never depends on the crypto layer, and a
signature is made **over the identifier**, not over a message that embeds the
signature. This is what lets the id be computed before signing and recomputed
after.

### 4.3 The replay binding

The identifier is the replay binding. Because `domain`, `chain`, `timestamp` and
`nonce` are all inside the hash, a signature over the id is a signature over all
of them:

- A transaction signed for domain `D` **cannot be replayed** in domain `D'`: the
  domain bytes differ, so the id differs, so the signature does not verify
  (`INV-10`). This is the interoperability requirement to bind signatures to
  `(domain, chain, entrypoint)`, realised by putting the domain inside the hash.
- A transaction signed once **cannot be applied twice**: on the first successful
  application the id is added to `state.applied`; a second `apply` of the same
  id returns `Rejection { code: Replay }` before the body is examined
  (`INV-12`).
- A transaction **cannot be re-timed**: changing `timestamp` changes the id and
  invalidates the signature, so an attacker cannot re-submit a mandate payment at
  a time when its `valid_from`/`expires_at` window favours them.

`chain` inside the hash separates ledger instances **within** one domain; `nonce`
lets a submitter make distinct transactions that are otherwise identical (for
example, two identical lock requests) without id collision.

---

## 5. Determinism guarantees (normative summary)

An implementation conforms to UVO-0005b if and only if all of the following
hold, and are testable:

1. `F` is pure: identical `(S, T, auth)` ⇒ identical result, independent of
   clock, I/O, environment, and process history.
2. `F` is total on the accept/reject domain: it returns either `S'` or a typed
   `Rejection`, never panics on well-formed input, never partial state.
3. `F` is atomic: on rejection, `S` is unchanged.
4. No economic field uses floating point; conservation and limits are exact
   integer arithmetic with overflow refused.
5. All time decisions use `tx.timestamp`; no clock is read.
6. `tx.id() = SHA-256(canonical(domain, chain, timestamp, nonce, body,
   signers))`; signatures are outside the hash and bind the id.
7. The set of rejection codes is closed and each maps to an invariant (§6).

Tests that a conforming implementation MUST provide: a determinism test
(property `INV-05`), a mutation test proving that a single-byte change to the
canonical encoding changes the id (`INV-07`), and the rejection tests enumerated
in §6 (`INV-12` among them).

---

## 6. Rejection-code table

`RejectionCode` (`crates/uvo-execution/src/lib.rs`) is the closed set of
machine-readable refusals. Each maps to exactly one invariant and a precise
condition. An implementation MUST use these codes and MUST NOT invent others
without extending the spec.

| `RejectionCode` | Invariant | Condition that raises it |
|---|---|---|
| `DomainMismatch` | INV-10 | `tx.domain != state.domain`; also an input object whose `domain != state.domain`. |
| `NoSigner` | INV-03 | `tx.signers` is empty. |
| `SignatureMissing` | INV-03 | a declared signer has no verified signature in the `AuthReport`. |
| `UntrustedDevice` | INV-08 | a signer whose identity is known is not trusted for its device; or, on the mandate path, the delegate's device is not trusted. |
| `UnknownIdentity` | INV-03 | an identity the transaction refers to (e.g. an output recipient or an issue recipient) is not registered in the state. |
| `Replay` | INV-12 | `tx.id()` is already present in `state.applied`. |
| `ObjectNotFound` | INV-02 | a referenced object does not exist (`apply_transfer` input; `apply_lock` object, including the empty-`objects` case). |
| `DoubleSpend` | INV-02 | an input object is already `Spent`. |
| `ObjectLocked` | INV-13 | an input object carries an **active** lock at `tx.timestamp`. |
| `AssetClassMismatch` | INV-14 | the inputs of a transfer span more than one asset class. |
| `ConservationViolation` | INV-01 | `sum(inputs) != sum(outputs)`; or integer overflow while summing inputs or outputs. |
| `UnauthorizedIssuance` | INV-04 | the asset class declares no issuer, or no signer is the issuer. |
| `UnknownAsset` | INV-04 | the asset class is not known in this domain (issuance cannot proceed). |
| `NoAuthority` | INV-03 | no signer holds the authority the operation needs (not the principal/owner/delegate; a lock over objects with more than one owner; a sub-mandate whose principal is not the parent's delegate; a non-delegatable parent). |
| `MandateMissing` | INV-09 | a referenced mandate (including a sub-mandate's `parent`) does not exist. |
| `MandateRevoked` | INV-09 | the referenced mandate, or its parent, was revoked. |
| `MandateDenied` | INV-09 | `uvo-authority::evaluate` denied the request: permission not granted, asset not allowed, recipient not allowed, before `valid_from`, at/after `expires_at`, or the spending limit would be exceeded (including limit overflow). |
| `SubMandateAmplification` | INV-17 | a sub-mandate grants a permission, limit or expiry its parent does not grant (`check_no_amplification`). |
| `InvalidIdentityUpdate` | INV-18 | the proposed device-set update is unauthorised; `devices` is empty; `root` would change; or a founding bind is not self-authored by one of its own devices. |
| `EmptyTransfer` | INV-01 / INV-03 | a `Transfer` declares no inputs. |
| `LockNotFound` | INV-13 | the `Unlock` names a lock that does not exist. |
| `NotLockOwner` | INV-13 | the signer of an `Unlock` is not the lock's `holder`. |
| `UnauthorizedRedemption` | INV-04 | a `Redeem` is not authorised: the class declares no issuer, no signer is the common owner of the covered objects, no signer is the class's issuer, or the objects have more than one owner. |
| `LeaseExpired` | INV-13 | a `Lease`'s term is not strictly in the future at `tx.timestamp` (a lease is time-bounded). |
| `LeaseToOwner` | INV-13 | a `Lease` names the object's own owner as the lessee (a lease must name a counterparty). |
| `PledgeToOwner` | INV-13 | a `Pledge` names the object's own owner as the pledgee (a pledge must name a counterparty). |
| `ObjectOnLoan` | INV-13 | a `Lend` names an object that is already the subject of an outstanding loan (one loan per object at a time). |
| `LendToOwner` | INV-13 | a `Lend` names the object's own owner as the borrower (a loan must name a counterparty). |
| `LoanDue` | INV-13 | a `Lend`'s due date is not strictly in the future at `tx.timestamp` (a loan is time-bounded). |
| `BorrowerInDefault` | INV-13 | the borrower of a `Lend` already holds an outstanding loan whose due date has arrived (`due <= tx.timestamp`). |
| `AttestationExists` | INV-03 | an `Attest` records a triple `(attester, subject, digest)` that is already in the attestations registry: the registry is a set of statements, not a log. |
| `AttestationNotFound` | INV-03 | a `Prove` presents an attestation the state does not hold (the presentation proves nothing). |
| `ZeroAmount` | INV-01 / INV-04 | a quantity is zero where a positive amount is required (an issue amount, or a transfer output amount). |

Notes on the mapping:

- A code MAY be raised from more than one site; the invariant column names the
  law it protects, and the condition column names the concrete trigger. Where a
  code protects two laws (e.g. `EmptyTransfer`, `ZeroAmount`) both are listed.
- `ConservationViolation` is also the fallback for an unexpected `uvo_format`
  decode error on the transfer path (`impl From<UvoError>`); a conforming
  implementation SHOULD surface the underlying error in `Rejection.detail`.
- The number of codes and their meaning are part of the wire/behaviour contract:
  a rejection conformance vector names the code, so renaming or merging two codes
  is a **breaking** change to the vector set.
