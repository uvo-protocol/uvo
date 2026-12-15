# UVO-0005 — The Economic Instruction Set (one registry)

**Status:** implemented (the sixteen instructions marked *implemented* below exist in
`crates/uvo-transaction` and are enforced by `crates/uvo-execution`).
**Depends on:** UVO-0001b (state and invariants), UVO-0002 (`value/binary.md`,
the canonical encoding), UVO-0006 (objects and encumbrance), UVO-0009 (mandates),
UVO-0005b (`execution/determinism.md`).
**Normative references:** `docs/00-master-plan.md` §6 (the two seed lists),
`docs/invariants-status.md` (INV-01…INV-20).
**Implementation of record:** `crates/uvo-transaction/src/lib.rs`
(`enum Instruction`, `enum TxBody`, `struct Output`, `struct Transaction`) and
`crates/uvo-execution/src/lib.rs` (`fn apply` and the per-instruction appliers).

The key words **MUST**, **MUST NOT**, **SHOULD** and **MAY** are to be
interpreted as described in RFC 2119.

---

## 1. Purpose and reconciliation

The concept carries **two** partial lists of operation names. This document
reconciles them into **one registry** — the single normative set of economic
instructions — before any code depends on a name.

| Seed list | Source | Names |
|---|---|---|
| **A — declarative economic instruction set** | `docs/00-master-plan.md` §6 | `CREATE, ISSUE, MOVE, SPLIT, MERGE, SWAP, RESERVE, LEASE, LEND, PLEDGE, DELEGATE, REVOKE, PROVE, CONSUME, SETTLE, BURN` |
| **B — non-normative op names from the concept** | `docs/00-master-plan.md` §6 | `ISSUE, TRANSFER, SPLIT, MERGE, LOCK, UNLOCK, EXCHANGE, DELEGATE, REVOKE, CONSUME, REDEEM, BURN, ATTEST, ENCUMBER, SETTLE` |

The two lists overlap (`ISSUE`, `SPLIT`, `MERGE`, `DELEGATE`, `REVOKE`,
`CONSUME`, `SETTLE`, `BURN`) and otherwise differ in vocabulary: list A says
`MOVE`, list B says `TRANSFER`; list A says `SWAP`, list B says `EXCHANGE`; list
A says `RESERVE`/`PLEDGE`, list B says `LOCK`/`ENCUMBER`. They are the same
protocol described twice, not two protocols.

**Rule of reconciliation.** A registry entry is one *distinct economic
transition with its own authorization rule and its own body shape*. Names that
describe the **same** transition are aliases, not new entries; names that describe
a **pattern** of a general instruction are that instruction, not new entries.
Applying this rule to the union of A and B yields **sixteen** instructions, of
which **sixteen** are implemented (see §4). Nine of them — `BURN`, `CONSUME`,
`REDEEM`, `EXCHANGE`, `LEASE`, `PLEDGE`, `LEND`, `ATTEST` and `PROVE` — were
reserved by the first version of this registry and are now built (§4.6, §4.7,
§4.8, §4.9, §4.10, §4.11, §4.12, §4.13).

### 1.1 How the seed names collapse

- **Aliases of the same transition.** `MOVE` = `TRANSFER`. `SWAP` = `EXCHANGE`
  (both denote an atomic exchange; now built — §4.8). `RESERVE` and `ENCUMBER`
  map onto **`LOCK`**: a reserved or encumbered object is an object whose `lock`
  field is set (`UVO-0006`).
- **Patterns of a general instruction.** `SPLIT` and `MERGE` are **not**
  separate instructions: they are multi-input / multi-output **`TRANSFER`**
  (§3). `CREATE` is **not** a value transition: identity creation is
  **`BIND_IDENTITY`**; asset-class definition is a domain-registry act
  (§3.2), not a transaction instruction.
- **`LEASE` is its own transition, not a lock.** A lease is time-bounded **and**
  names a counterparty: `LOCK` is the owner encumbering its own object with an
  optional term, whereas `LEASE` grants a *lessee* a right of use for a
  **mandatory** term, and the lessee -- not the owner -- is the one who may end
  it early. The engine records a lease as a lock whose holder is the lessee, so
  the two share the encumbrance machinery without sharing a name (now built --
  §4.9).
- **`PLEDGE` is its own transition, not a lease.** Both encumber an object in
  favour of a counterparty, but they differ in **lifetime**: a lease has a
  **mandatory term** and lapses when it passes, whereas a pledge has **no term
  at all** and is discharged only by the pledgee's release. One is a right of
  use for a period; the other is collateral held until a debt is settled (now
  built -- §4.10).
- **The encumbrance family, stated once.** The engine records all three as a
  lock over the object, and they differ exactly by *(who holds it, whether it
  lapses)*: `LOCK` -- the owner, optional term; `PLEDGE` -- a counterparty, no
  term; `LEASE` -- a counterparty, mandatory term. Because
  `apply_unlock` authorises only the holder, that pair of facts also decides
  **who may release it**.
- **`LEND` is neither a lease nor a pledge: possession moves.** What those two
  share is that the object **stays with its owner** and is suspended by a lock,
  so the counterparty gains a right over the object but can never spend it. A
  loan hands the object over: the borrower becomes its owner for the term and
  **may spend it**. What the engine keeps instead is the **obligation** (lender,
  borrower and term end), keyed by the object lent, and it is discharged when
  that object comes home to its lender (now built -- §4.11).
- **`ATTEST` is the only instruction whose subject is an identity.** Every other
  transition names value objects; an attestation names a **subject identity** and
  carries an opaque `digest`. It is also the only one that changes no value and
  no registry except its own: it records a **statement** in an attestations map,
  keyed by a hash of the triple, and refuses to record the same triple twice. The
  engine never interprets the digest, which is what lets one instruction serve a
  document hash, a HIDE transparency record or an application payload (now built
  -- §4.12).
- **`PROVE` is the only instruction with no effect at all.** ATTEST records a
  statement; PROVE *shows* one that is already recorded. It writes nothing,
  moves nothing and returns no next state -- what it produces is the signed
  presentation itself, which is why it may be repeated as often as its attester
  likes while ATTEST refuses the same triple twice. Its two gates read only: the
  attestation MUST be recorded, and the presenter MUST be the attester **named
  by the record** (now built -- §4.13).
- **One name remains reserved.** `SETTLE`
  is a recognised name reserved for later
  specification (`UVO-0012` settlement). It is
  **specified-not-built**: no `TxBody` variant and no applier exists for it,
  and a registry entry here is a reservation, not a capability. `BURN` and
  `CONSUME` were reserved here too and are now built (§4.6); `REDEEM` was
  reserved and is now built (§4.7); `EXCHANGE` (= `SWAP`) was reserved and is now
  built (§4.8); `LEASE` was reserved and is now built (§4.9); `PLEDGE` was
  reserved and is now built (§4.10); `LEND` was reserved and is now built
  (§4.11); `ATTEST` was reserved and is now built (§4.12); `PROVE` was reserved
  and is now built (§4.13). Each has a body variant, an applier and frozen
  vectors.
- **One instruction is new (in neither seed list).** `BIND_IDENTITY` — the
  operational form of identity continuity (`INV-18`). `HIDE` fixes identity; UVO
  records *which device set of an identity is trusted now*. `CREATE`, read as
  "create an identity", is exactly `BIND_IDENTITY` on an unknown identity.

---

## 2. The registry

The registry has exactly sixteen entries. Each is a distinct transition with a
distinct authorization rule.

| # | Instruction | Meaning | Implemented | Authorization required |
|---|-------------|---------|-------------|------------------------|
| 0 | **ISSUE** | Create new value of an existing asset class and deliver it to an owner. Increases total supply (`Q_out = Q_in + I`). | **yes** | A signer that is (or holds a mandate from) the **issuer** of the asset class; the recipient must be a known identity; amount `> 0`. |
| 1 | **TRANSFER** | Consume existing value objects and create new ones whose amounts sum to the inputs (single-input single-output = a move; many-input = merge; many-output = split). | **yes** | For **every** input: the owner is a signer with a trusted device, *or* a non-revoked delegate holding a `Transfer` mandate from the owner whose device is trusted. |
| 2 | **DELEGATE** | Grant a scoped authority (a `Mandate`) to a delegate, optionally derived from a parent mandate. | **yes** | A signer that **is the mandate's `principal`** (owner of the authority). A sub-mandate additionally needs a live, `delegatable` parent whose delegate is the child's principal, and must not amplify (§4.3). |
| 3 | **REVOKE_MANDATE** | Withdraw a previously granted mandate. | **yes** | A signer that **is the mandate's `principal`**. |
| 4 | **BIND_IDENTITY** | Register a new identity's device set, or replace/update an existing identity's trusted device set (ordinary update or recovery). | **yes** | A founding bind (unknown identity) MUST declare a device that both appears in `devices` and signed. An update MUST be signed by a currently-trusted device, **or**, on the recovery path (`via_recovery = true`), by a device in the new `devices` set; `root` MUST NOT change; `devices` MUST be non-empty. Exempt from the untrusted-device gate (§4.1). |
| 5 | **LOCK** | Suspend the transfer right over one or more objects owned by a single holder (encumbrance). | **yes** | A signer that **is the common owner** of the covered objects; every object MUST exist and share one owner. |
| 6 | **UNLOCK** | Remove a lock, restoring the transfer right. | **yes** | A signer that **is the lock's `holder`**. |
| 7 | **BURN** | Destroy value objects, reducing the total supply of their asset class (`Q_out = Q_in − B`). | **yes** | A signer that **is the asset-class issuer** (the mirror of ISSUE, and the debit side of accounting rule R5); every covered object MUST be unspent, unlocked and of one asset class. |
| 8 | **CONSUME** | Extinguish owned value objects, exercising the `Consume` right over each. | **yes** | A signer that **is the common owner** of the covered objects (UVO-0006 §6); every covered object MUST be unspent and unlocked. |
| 9 | **REDEEM** | Return a claim to its issuer: the covered objects are spent and the class's supply falls (`Q_out = Q_in − B`). | **yes** | A signer that **is the common owner** of the covered objects (the `Redeem` right, UVO-0006 §6) **and** a signer that **is the asset-class issuer** (who honours the claim); every covered object MUST be unspent, unlocked and of one asset class. |
| 10 | **EXCHANGE** | Atomically swap value between two parties: each leg conserves per asset class, both legs commit or fail together. Supply is unchanged (`Q_out = Q_in`). | **yes** | For **every** input of **both** legs: the owner is a signer with a trusted device, *or* a non-revoked `Transfer` mandate from the owner; each leg MUST have one asset class (INV-14) and both legs MUST be non-empty. |
| 11 | **LEASE** | Grant a time-bounded right of use over **one** object to a lessee: the object is encumbered for the term, the lessee (not the owner) may release it, and the term MUST be in the future. Supply is unchanged (`Q_out = Q_in`). | **yes** | A signer that **is the object's owner** (the lessor); the lessee MUST be a known identity other than the owner; the object MUST exist, be unspent and carry no active encumbrance; the term MUST be strictly in the future. |
| 12 | **PLEDGE** | Encumber **one** object as collateral in favour of a pledgee. The pledge has **no term** -- it does not lapse with time -- and the pledgee alone releases it. Ownership and supply are unchanged (`Q_out = Q_in`). | **yes** | A signer that **is the object's owner** (the pledgor); the pledgee MUST be a known identity other than the owner; the object MUST exist, be unspent and carry no active encumbrance. |
| 13 | **LEND** | Hand **one** object to a borrower for a term: possession moves, so the borrower may spend it, and the engine records the debt (lender, borrower, due) keyed by the object lent. Returning the object to its lender discharges it. An object under an outstanding loan cannot be lent again, and a borrower past a due date cannot borrow again. Supply is unchanged (`Q_out = Q_in`). | **yes** | A signer that **is the object's owner** (the lender); the borrower MUST be a known identity other than the owner; the object MUST exist, be unspent, carry no active encumbrance and be under no outstanding loan; the due date MUST be strictly in the future; the borrower MUST NOT have a loan past its due date. |
| 14 | **ATTEST** | Record a signed statement an **attester** publishes about a **subject**: the pair of identities plus an opaque 32-byte `digest`, kept in a registry keyed by a hash of the triple. Nothing is created, spent, moved or encumbered; the same triple is recorded once (`Q_out = Q_in`). | **yes** | A signer that **is the `attester`**; both the attester and the subject MUST be known identities; the triple MUST NOT already be recorded. |
| 15 | **PROVE** | Present a recorded attestation: the transaction **is** the proof. No registry, balance, supply or object changes (`Q_out = Q_in`), and the same attestation may be presented repeatedly. | **yes** | The named attestation MUST be recorded; a signer MUST be **the attester named by that record** (read from the registry, never from the body). |
| — | `SPLIT` | *(alias — not an instruction)*: a `TRANSFER` with ≥ 1 input and ≥ 2 outputs. | via TRANSFER | as TRANSFER |
| — | `MERGE` | *(alias — not an instruction)*: a `TRANSFER` with ≥ 2 inputs and ≥ 1 output. | via TRANSFER | as TRANSFER |
| — | `CREATE` | *(reclassified)*: identity creation → `BIND_IDENTITY`; asset-class definition → domain-registry act (§3.2). | via BIND_IDENTITY | as BIND_IDENTITY |
| — | `MOVE` | *(alias)* = `TRANSFER`. | via TRANSFER | as TRANSFER |
| — | `RESERVE`, `ENCUMBER` | *(alias)* = `LOCK`. | via LOCK | as LOCK |
| — | `LEND` | A loan of value with a return obligation. | via LEND (see row 13) | as LEND |
| — | `SETTLE` | Reach economic finality across parties/domains. | **no** (specified-not-built) | reserved for `UVO-0012` / `UVO-0015` |

A name in the "*alias*" rows MUST NOT be given its own `TxBody` variant: doing so
would create a second authorization path for one transition and break the
single-registry rule. A name in the "specified-not-built" rows MUST NOT be
accepted by the engine until its own body variant, applier and conformance
vectors exist.

---

## 3. Split, merge, and creation are not instructions

### 3.1 SPLIT and MERGE are `TRANSFER`

The `Transfer` body consumes a **vector** of input objects and produces a
**vector** of outputs (`inputs: Vec<ObjectId>`, `outputs: Vec<Output>`). Because
the vectors are independent, one instruction expresses every shape:

| Shape | `|inputs|` | `|outputs|` | Conventional name |
|---|---|---|
| move | 1 | 1 | transfer / move |
| **split** | 1 | ≥ 2 | split / fan-out |
| **merge** | ≥ 2 | 1 | merge / fan-in |
| bulk re-balance | ≥ 1 | ≥ 1 | (any of the above) |

Conservation (`INV-01`) is enforced *across the whole vector*: `sum(inputs) ==
sum(outputs)` (`apply_transfer` in `crates/uvo-execution/src/lib.rs`). A `SPLIT`
is therefore not "a transfer that creates objects" and a `MERGE` is not "a
transfer that deletes objects": both are the arithmetic of one conservation law
over vectors. Giving them separate instructions would duplicate that law and the
per-input authorization loop, which is exactly what the concept warned against
("declarative, restricted — not arbitrary code").

A `SPLIT`/`MERGE` that also moves value to a **new owner** is still one
`TRANSFER`; changing the owner is a property of each `Output.to`, not a different
transition.

### 3.2 CREATE is not a value transition

- **Identity creation** — the concept's `CREATE` — is `BIND_IDENTITY` on an
  unknown identity (§4.4). Continuity starts at the founding bind.
- **Asset-class definition** — declaring that asset class `A` exists, and who its
  issuer is — is a **domain-registry act**, not a per-transaction instruction. In
  the Genesis experiment the asset classes are part of the domain's genesis
  state; `ISSUE` then requires the class to be known (`UnknownAsset` otherwise,
  `apply_issue`). A future specification MAY model class definition as a
  governance transaction; until then it is out of the transaction instruction
  set.

---

## 4. Authorization model

Authorization is decided **before** the body is applied, by two layers: a set of
gates common to every instruction, then a per-instruction rule.

### 4.1 Common gates (evaluated in this order, `fn apply`)

1. `tx.domain` MUST equal `state.domain` — else `DomainMismatch` (`INV-10`).
2. `tx.id()` MUST NOT already be in `state.applied` — else `Replay` (`INV-12`).
3. `tx.signers` MUST be non-empty — else `NoSigner` (`INV-03`).
4. **Every** declared signer MUST be recorded as cryptographically verified in
   the caller-supplied `AuthReport` — else `SignatureMissing` (`INV-03`). The
   engine never verifies signatures itself (see UVO-0004); it decides the
   *economic* question on top of HIDE's verdict.
5. Except for `BIND_IDENTITY`, a declared signer whose identity is **known** MUST
   be trusted for its device by that identity — else `UntrustedDevice`
   (`INV-08`). `BIND_IDENTITY` is exempt because it is the operation that
   *changes* the device set (§4.4).

Only after all gates pass does the instruction-specific applier run. If it
returns a `Rejection`, the input state is untouched (UVO-0005b §1.2).

### 4.2 ISSUE

`apply_issue` requires, in order:

1. the asset class is known in the domain — else `UnknownAsset`;
2. the class declares an issuer — else `UnauthorizedIssuance`;
3. a signer **is** the issuer (a `SignerRef` whose identity is the issuer and
   whose device the issuer trusts): `identity_authorised(state, issuer, signers)`
   — else `UnauthorizedIssuance` (`INV-04`);
4. the recipient is a known identity — else `UnknownIdentity`;
5. `amount > 0` — else `ZeroAmount`.

A new `ValueObject` is derived with id `derive_object_id(asset, amount, to,
tx.id(), 0)` and state `Unspent`.

### 4.3 DELEGATE and REVOKE_MANDATE

`apply_delegate` requires a signer that is the mandate's `principal` — else
`NoAuthority`. When the mandate names a `parent`:

- the parent MUST exist — else `MandateMissing`;
- the parent MUST NOT be revoked — else `MandateRevoked`;
- the parent's `delegate` MUST equal this mandate's `principal` — else
  `NoAuthority`;
- the parent MUST be `delegatable` — else `NoAuthority`;
- `check_no_amplification(parent, child)` MUST pass — else
  `SubMandateAmplification` (`INV-17`). A child may not grant a permission, a
  spending limit, or an expiry the parent does not already grant.

`apply_revoke_mandate` requires the mandate to exist (`MandateMissing`) and a
signer that is its `principal` — else `NoAuthority`; it inserts the id into
`state.revoked_mandates` (`INV-09`).

**Delegation in TRANSFER.** When an input's owner is not itself a signer, the
transfer MAY proceed under a mandate: a `Transfer` mandate in `state.mandates`
whose `delegate` is among the tx signers, which is not revoked, and whose **whole
delegation chain is valid and roots at the owner**. A sub-mandate is followed
through its `parent` links to the root principal, and a broken link -- a missing,
revoked, amplifying, foreign-principal or time-invalid hop -- is refused at
**any** hop, not merely against the direct parent (`MandateMissing`,
`MandateRevoked`, `SubMandateAmplification`, `NoAuthority`, `MandateDenied`;
`uvo_authority::verify_delegation_chain_unsigned`). The delegate's device MUST be
trusted (`UntrustedDevice` otherwise). Every hop of the chain is evaluated
against each output that leaves the owner, so the spend draws down the exercised
mandate and every ancestor; only outputs whose `to` is **not** the owner count,
and change returned to the owner does not. The same rule authorises every input
of an EXCHANGE.

### 4.4 BIND_IDENTITY

Exempt from the untrusted-device gate. `apply_bind_identity` requires
`devices` non-empty (`InvalidIdentityUpdate` otherwise) and then:

- **Unknown identity (founding bind).** Some signer MUST satisfy `signer.identity
  == identity` **and** `devices.contains(&signer.device)` — self-authored — else
  `InvalidIdentityUpdate`. The identity is inserted with `epoch = 0`.
- **Known identity (update).**
  - `root` MUST equal the existing `root` — else `InvalidIdentityUpdate`
    (recovery preserves the root; `INV-18`).
  - If `via_recovery`: some signer MUST be the identity with a device in the new
    `devices` set (the recovery key authorised this at the identity layer).
  - Otherwise: some signer MUST be the identity with a device **currently
    trusted** by the existing snapshot.
  - Else `InvalidIdentityUpdate`. The identity's snapshot is replaced with the
    new device set and `epoch = existing.epoch + 1`.

### 4.5 LOCK and UNLOCK

`apply_lock` requires `objects` non-empty (`ObjectNotFound` if empty), every
object to exist (`ObjectNotFound`), all covered objects to share **one** owner
(`NoAuthority` otherwise; the doc-comment restricts locks to one owner), and a
signer that is that owner (`NoAuthority`; `INV-13`). The lock id is
`Lock::derive_id(objects, holder, reason, tx.nonce)`; the lock is inserted and
each covered object's `lock` field is set to it. An OBJECT MAY carry at most the
lock currently assigned by the last covering `LOCK`.

`apply_unlock` requires the lock to exist (`LockNotFound`) and a signer that is
the lock's `holder` (`NotLockOwner` otherwise; `INV-13`). The lock is removed and
the `lock` field of every covered object equal to that id is cleared.

A **locked input** MAY NOT be consumed: `apply_transfer` refuses an input whose
`lock` resolves to an **active** lock (`ObjectLocked`, `INV-13`). A lock is
active unless it has an `expires_at` and `tx.timestamp >= expires_at`
(`Lock::is_active(tx.timestamp)`; `INV-16`).

### 4.6 BURN and CONSUME

Both appliers first run one shared precondition over the covered objects
(`resolve_destroyable`): `objects` MUST be non-empty (`ObjectNotFound`); every
object MUST exist (`ObjectNotFound`), belong to this domain (`DomainMismatch`,
INV-20), be `Unspent` (`DoubleSpend`, INV-02), and carry no **active** lock
(`ObjectLocked`, INV-13; a lock reference that names a lock absent from the state
counts as active, matching `apply_transfer`).

`apply_burn` then requires every covered object to share **one** asset class
(`AssetClassMismatch` otherwise, INV-14), the class to be known (`UnknownAsset`),
the class to declare an issuer, and a signer that **is** that issuer
(`UnauthorizedBurn` otherwise; INV-04). It is the mirror of `apply_issue`: the
issuer owns the supply, and burning debits the issuer's liability (UVO-0018b rule
R5).

`apply_consume` then requires every covered object to share **one** owner
(`NoAuthority` otherwise) and a signer that **is** that owner (`NoAuthority`
otherwise; the `Consume` right of UVO-0006 §6). It does **not** require one asset
class: an owner extinguishes value it holds, whatever the class.

Neither applier creates an output: every covered object is marked `Spent`, so the
class's `total_supply` falls by the covered sum — the `B > 0` case of the
quantity law (`Q_out = Q_in + I − B`, INV-01; UVO-0011 §2.4).

### 4.7 REDEEM

A redemption is a **two-sided discharge of a claim**: the holder surrenders the
claim and the issuer accepts it back, retiring its liability (the mirror of
`ISSUE`, and the debit side of accounting rule R5). `apply_redeem` first runs the
shared destroyable precondition (`resolve_destroyable`, §4.6), then requires:

- every covered object to share **one** asset class (`AssetClassMismatch`
  otherwise, INV-14);
- the class to be known (`UnknownAsset`);
- the class to **declare an issuer** (`UnauthorizedRedemption` otherwise — a
  claim names a counterparty, so a class with no issuer has nothing to redeem);
- every covered object to share **one owner** and a signer that **is** that
  owner — the `Redeem` right of UVO-0006 §6 (`UnauthorizedRedemption`
  otherwise);
- **and** a signer that **is** the class's issuer, who honours the claim
  (`UnauthorizedRedemption` otherwise).

It is the joint owner-and-issuer authority that distinguishes REDEEM from BURN
(issuer only) and CONSUME (owner only): neither an owner acting alone nor an
issuer acting alone may discharge a claim. The applier creates no output; every
covered object is marked `Spent`, so the class's `total_supply` falls by the
covered sum (the `B > 0` case of the quantity law, INV-01, INV-19).

### 4.8 EXCHANGE

`apply_exchange` treats the body as **two legs**, `leg_a` and `leg_b`, and runs,
for each leg, the same precondition as `apply_transfer`. `resolve_leg` requires
every input to exist, belong to this domain, be unspent and carry no active lock;
all of a leg's inputs to share **one** asset class (`AssetClassMismatch`
otherwise, INV-14); and the leg's outputs to reconstruct exactly its inputs
(`ConservationViolation` otherwise, INV-01; an output must name a known recipient
else `UnknownIdentity`, and be positive else `ZeroAmount`). Both legs MUST be
non-empty (`EmptyTransfer` otherwise).

Then `authorise_leg` runs over **every** input of **both** legs with the same rule
as `apply_transfer`: the owner is a signer with a trusted device, *or* a
non-revoked delegate holding a `Transfer` mandate from the owner whose device is
trusted (`NoAuthority` / `UntrustedDevice` / `MandateDenied`). Requiring **both**
parties is exactly what distinguishes EXCHANGE from TRANSFER, which needs only the
single debited owner.

Both legs commit or fail together (INV-06): on success every input of both legs is
marked `Spent` and every output is created, numbered with one **global** index
across the two legs so two otherwise-equal outputs never collide. EXCHANGE
creates and destroys nothing net (`I = B = 0`), so supply is unchanged.

### 4.9 LEASE

`apply_lease` grants a lessee a **time-bounded right of use** over exactly one
object, without moving ownership and without changing supply. It records the
lease as a `Lock` whose `holder` is the **lessee**, so every existing gate that
consults the object's `lock` (transfer, burn, consume, redeem, exchange and a
second lease) refuses the object while the lease is active (INV-13).

Preconditions, in order: the object MUST exist (`ObjectNotFound`); belong to this
domain (`DomainMismatch`); be unspent (`DoubleSpend`); carry no **active**
encumbrance (`ObjectLocked`; a lock entry that is absent counts as active, and a
lock whose `expires_at` has passed does not); a signer MUST be the object's
**owner** (`NoAuthority`); the lessee MUST be a known identity
(`UnknownIdentity`); the lessee MUST NOT be the owner (`LeaseToOwner`); and the
term MUST be strictly in the future (`LeaseExpired`).

The lease ends in either of two ways: the term passes (the lock is no longer
active, so the object moves again), or the **lessee** removes it with `UNLOCK`
(§4.5) -- `apply_unlock` authorises only the lock's holder, so the owner cannot
end a lease it granted before the term runs. That asymmetry is what a lease is:
the lessor gives up, for the term, the power to revoke.

### 4.10 PLEDGE

`apply_pledge` encumbers exactly one object as **collateral** in favour of a
**pledgee**. It shares `apply_lease`'s checks (`encumbrance_prelude`): the object
MUST exist (`ObjectNotFound`), belong to this domain (`DomainMismatch`), be
unspent (`DoubleSpend`) and carry no **active** encumbrance (`ObjectLocked`); a
signer MUST be the object's **owner** (`NoAuthority`); the pledgee MUST be a
known identity (`UnknownIdentity`) and MUST NOT be the owner (`PledgeToOwner`).

The one difference from a lease is that a pledge has **no term**: it is recorded
as a lock whose `expires_at` is `None`, so it does **not** lapse with time. The
pledgee -- and only the pledgee -- releases it with `UNLOCK`, which is how a
creditor acknowledges that the debt it secured has been settled. Ownership,
asset class and supply are all unchanged: a pledge gives the pledgee a claim on
the object, not the object.

### 4.11 LEND

`apply_lend` hands exactly one object to a **borrower** for a term and records
the **debt**. It is the third member of the encumbrance family ("encumbrance"
is now a slight misnomer, and §1.1 states the family as *(who holds it, whether
it lapses)*): `LOCK` and `PLEDGE` and `LEASE` all keep the object in its owner's
hands and suspend it with a `lock`, whereas a loan **moves possession** -- the
borrower's `owner` field is written -- so the borrower may spend the object,
which a lessee or a pledgee can never do. What is recorded instead is the
obligation, in a `loans` map keyed by the object lent.

Preconditions, in order: the object MUST exist (`ObjectNotFound`); belong to this
domain (`DomainMismatch`); be unspent (`DoubleSpend`); carry no **active**
encumbrance (`ObjectLocked`); be under no **outstanding loan** (`ObjectOnLoan`);
a signer MUST be the object's **owner** (the lender, `NoAuthority`); the borrower
MUST be a known identity (`UnknownIdentity`) and MUST NOT be the owner
(`LendToOwner`); the due date MUST be strictly in the future (`LoanDue`); and the
borrower MUST NOT hold a loan whose due date has arrived (`BorrowerInDefault` --
the boundary is inclusive, so a loan due exactly now is already late).

The loan ends when the object **comes home**: a `TRANSFER` that spends the lent
object and pays the lender an amount equal to it discharges the loan (the
repayment is matched by destination and amount, because a transfer mints new
object ids). Spending the object to anyone else is permitted and discharges
nothing -- the debt survives the object, which is what a loan means. Nothing
here creates or destroys value: supply, asset class and conservation are
untouched (`I = B = 0`), and the movement appears as an ordinary change of two
balances.

### 4.12 ATTEST

`apply_attest` records a **signed statement** the `attester` publishes about a
`subject`. It is unlike every other instruction in two ways. First, its subject
is an **identity**, not an object: nothing is named, spent, moved or encumbered.
Second, it changes **nothing but its own registry** -- no balance, no supply, no
lock, no loan; what it adds is the statement itself, `(attester, subject,
digest)`, stored under `Attestation::derive_id(attester, subject, digest)` in the
`attestations` map.

Preconditions, in order: the `attester` MUST be a known identity
(`UnknownIdentity`); the `subject` MUST be a known identity (`UnknownIdentity`);
a signer MUST be the **attester** (`NoAuthority` -- an attestation nobody signed
would be an assertion about someone made by no one); and the triple MUST NOT
already be recorded (`AttestationExists`).

The `digest` is opaque: UVO records that an identity made a statement over some
32-byte value, never what that value means. Independently of the meaning, the
registry is a **set**: recording the same triple twice is refused rather than
duplicated, so membership is proof that the statement was made. An attestation
may be about its own attester -- an identity document is the obvious use.

### 4.13 PROVE

`apply_prove` presents an attestation that is already recorded. It is the only
instruction with **no effect at all**: it writes no registry, moves no value,
spends nothing and returns no next state. What it produces is the signed
presentation itself -- the transaction -- which is what a verifier reads, and
which is why it takes the state and the transaction and nothing else.

Two gates, in order: the named attestation MUST be in the state
(`AttestationNotFound`, because presenting something nobody recorded proves
nothing); and a signer MUST be **the attester named by that record**
(`NoAuthority`). The attester is read from the registry and never from the body,
so a transaction cannot claim someone else's attestation as its own. Note also
that the *subject* of the attestation has no role here: a statement about you is
still its author's to present.

Because nothing is recorded, presenting the same attestation again is not an
error -- an attestation is recorded once (ATTEST, `AttestationExists`) but may be
**shown** as often as its attester likes. That asymmetry is the difference
between writing and citing.

---

## 5. `TxBody` field layout per variant

Every `TxBody` encodes as a canonical CBOR **map**. Key `1` is the instruction
*kind* (the numeric discriminant below); the remaining keys are the variant's
fields, in ascending order `2, 3, …`. The map length is `1 + field_count`. All
integers are unsigned; `bool` is a CBOR boolean; `text` is a UTF-8 string; `Opt`
is a CBOR `null` when absent.

The discriminant of `Instruction` (the value at key `1`) is:

| Value | Instruction |
|---|---|
| 0 | `Issue` |
| 1 | `Transfer` |
| 2 | `Delegate` |
| 3 | `RevokeMandate` |
| 4 | `BindIdentity` |
| 5 | `Lock` |
| 6 | `Unlock` |
| 7 | `Burn` |
| 8 | `Consume` |
| 9 | `Redeem` |
| 10 | `Exchange` |
| 11 | `Lease` |
| 12 | `Pledge` |
| 13 | `Lend` |
| 14 | `Attest` |
| 15 | `Prove` |

Any other value at key `1` is `Malformed("unknown TxBody kind")`.

### 5.1 `Issue` — kind 0, map length 4

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `0` |
| 2 | `asset` | `AssetClassId` |
| 3 | `to` | `EntityId` |
| 4 | `amount` | `Quantity` (u128) |

### 5.2 `Transfer` — kind 1, map length 4

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `1` |
| 2 | `inputs` | array of `ObjectId` |
| 3 | `outputs` | array of `Output` |
| 4 | `memo` | `Opt<String>` (`null` when absent) |

`Output` is itself a 2-entry map: key `1` = `to: EntityId`, key `2` =
`amount: Quantity`.

### 5.3 `Delegate` — kind 2, map length 2

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `2` |
| 2 | `mandate` | `Mandate` |

### 5.4 `RevokeMandate` — kind 3, map length 3

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `3` |
| 2 | `mandate` | `MandateId` |
| 3 | `reason` | `Opt<String>` |

### 5.5 `BindIdentity` — kind 4, map length 5

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `4` |
| 2 | `identity` | `EntityId` |
| 3 | `root` | `Hash32` (HIDE log root, stable across recovery) |
| 4 | `devices` | array of `DeviceId` |
| 5 | `via_recovery` | `bool` |

### 5.6 `Lock` — kind 5, map length 4

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `5` |
| 2 | `objects` | array of `ObjectId` |
| 3 | `reason` | `text` (UTF-8 string, **not** optional) |
| 4 | `expires_at` | `Opt<u64>` |

### 5.7 `Unlock` — kind 6, map length 2

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `6` |
| 2 | `lock` | `LockId` |

### 5.8 The enclosing `Transaction`

A `Transaction` is a 6-entry canonical map; its SHA-256 is the transaction id
(UVO-0005b §3).

| Key | Field | Type |
|---|---|---|
| 1 | `domain` | `DomainId` |
| 2 | `chain` | `ChainId` |
| 3 | `timestamp` | uint (logical time) |
| 4 | `nonce` | uint |
| 5 | `body` | `TxBody` |
| 6 | `signers` | array of `SignerRef` |

`SignerRef` is a 2-element **array** `[identity, device]`. `TxSignature` and
`SignedTransaction` (map key `1` = `tx`, key `2` = `signatures`) are **outside**
the hashed body: the identifier never depends on the crypto layer.

### 5.9 `Burn` — kind 7, map length 2

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `7` |
| 2 | `objects` | array of `ObjectId` |

### 5.10 `Consume` — kind 8, map length 2

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `8` |
| 2 | `objects` | array of `ObjectId` |

All three bodies carry exactly one field (key `2`), so a body of kind `7`, `8`
or `9` with any other key is `Malformed`.

### 5.11 `Redeem` — kind 9, map length 2

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `9` |
| 2 | `objects` | array of `ObjectId` |

### 5.12 `Exchange` — kind 10, map length 5

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `10` |
| 2 | `leg_a.inputs` | array of `ObjectId` |
| 3 | `leg_a.outputs` | array of `Output` |
| 4 | `leg_b.inputs` | array of `ObjectId` |
| 5 | `leg_b.outputs` | array of `Output` |

An `Output` is the 2-entry map defined in §5.2. Outputs are numbered with one
**global** index across both legs, so the effective output vector is
`leg_a.outputs ++ leg_b.outputs`.

### 5.13 `Lease` — kind 11, map length 4

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `11` |
| 2 | `object` | `ObjectId` |
| 3 | `lessee` | `EntityId` |
| 4 | `expires_at` | uint (the term's end; mandatory, and never null) |

Unlike `Lock.expires_at` (§5.10), a lease's term is **not** optional: a body whose
key 4 is absent is malformed, and a term that is not in the future is refused
(`LeaseExpired`).

### 5.14 `Pledge` — kind 12, map length 3

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `12` |
| 2 | `object` | `ObjectId` |
| 3 | `pledgee` | `EntityId` |

A pledge carries **no term field**: unlike `Lease` (§5.13) it has no key 4, and a
body with one is malformed (`map length must be 3`). The absence is the
semantics -- a pledge does not lapse with time.

### 5.15 `Lend` — kind 13, map length 4

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `13` |
| 2 | `object` | `ObjectId` |
| 3 | `borrower` | `EntityId` |
| 4 | `due` | uint (the term's end; mandatory, and never null) |

The body is shaped like a `Lease` (§5.13) and means something different: the
`object` changes hands rather than being locked. A body whose key 4 is absent is
malformed, and a due date that is not in the future is refused (`LoanDue`).

### 5.16 `Attest` — kind 14, map length 4

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `14` |
| 2 | `attester` | `EntityId` |
| 3 | `subject` | `EntityId` |
| 4 | `digest` | `Hash32` (32 bytes; opaque to the engine) |

This is the only body whose key 2 is an **identity** rather than an object, and
the only one that carries a raw hash as a field. All three of `attester`,
`subject` and `digest` are mandatory: a body without a key 4 is malformed, since
a statement with nothing in it is not a statement.

### 5.17 `Prove` — kind 15, map length 2

| Key | Field | Type |
|---|---|---|
| 1 | kind | uint = `15` |
| 2 | `attestation` | `Hash32` (32 bytes; the recorded attestation's id) |

The shortest body of the registry after `Unlock` and `Burn`/`Consume`/`Redeem`:
a proof names one record and nothing else. There is no field for the attester or
the subject — both are read from the registry entry, which is what makes it
impossible to present a statement in someone else's name.

---

## 6. Derived `Instruction` mapping

The instruction of a transaction is **derived**, never declared separately:

```text
Transaction::instruction()  ==  TxBody::instruction()  ==  match body {
    Issue{..}         => Instruction::Issue
    Transfer{..}      => Instruction::Transfer
    Delegate{..}      => Instruction::Delegate
    RevokeMandate{..} => Instruction::RevokeMandate
    BindIdentity{..}  => Instruction::BindIdentity
    Lock{..}          => Instruction::Lock
    Unlock{..}        => Instruction::Unlock
    Burn{..}          => Instruction::Burn
    Consume{..}       => Instruction::Consume
    Redeem{..}        => Instruction::Redeem
  Exchange{..}      => Instruction::Exchange
  Lease{..}         => Instruction::Lease
  Pledge{..}        => Instruction::Pledge
  Lend{..}          => Instruction::Lend
  Attest{..}        => Instruction::Attest
  Prove{..}         => Instruction::Prove
}
```

Because the kind in the encoding is `TxBody::instruction() as u64`, the wire
discriminant and the derived `Instruction` are **always consistent**; there is no
second source of the instruction and no way to encode a body whose field layout
disagrees with its kind. An independent implementation MUST derive the
instruction the same way and MUST reject a body whose map length does not match
its kind's `field_count`.

---

## 7. Status legend

| Term | Meaning |
|---|---|
| **implemented** | A `TxBody` variant and an applier exist; a conformance vector and an invariant test cover it. |
| **specified-not-built** | The name is reserved by this registry; no variant and no applier exist. The engine MUST reject any attempt to use it. |

`docs/invariants-status.md` is the authority on which invariant each instruction
enforces. A claim in this document that contradicts it is wrong; the invariants
decide.
