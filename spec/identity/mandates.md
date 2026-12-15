# UVO-0009 — AI mandates

**Status:** implemented. **Normative.** Enforced in `uvo-authority`
(`evaluate`, `check_no_amplification`) and applied in `uvo-execution`.

A mandate is a **signed, scoped, bounded, revocable grant** from a *principal* to
a *delegate*. It is the mechanism that gives an AI (or any delegate) **no implicit
economic authority**: the protocol — never the model — enforces the limits. This
document defines the mandate object, its evaluation, its spending accounting, its
sub-mandates and its revocation, and positions it against prior art.

The evaluation is a **pure, deterministic, deny-by-default** function: no clock
reads, no I/O, no floating point. Given the same mandate, request and amount spent
so far, it returns the same verdict on every machine (INV-05, INV-09, INV-16,
INV-17).

---

## 1. The model

```
principal (EntityId)  ──grants──▶  Mandate  ──▶  delegate (EntityId)
                                       │
             signed with the principal's device key under "UVO/1.0 mandate"
```

- The **principal** is the identity whose value is at stake. Only it may grant,
  revoke, or authorise a `BindIdentity`/`Lock` under the mandate.
- The **delegate** is the identity that may act *within* the mandate. A delegate
  acts through a **currently-trusted device** of its own identity
  (`spec/identity/identity-and-ownership.md`); the mandate says *what*, the device
  membership says *who may sign right now*.
- The protocol enforces the mandate; the delegate's software (e.g. an AI model)
  is never trusted to. A model that ignores its mandate simply produces a
  transaction the engine **denies**.

A delegate whose device is revoked loses the ability to act immediately (the
identity snapshot no longer trusts it), independently of the mandate.

---

## 2. The `Mandate` object

`uvo_authority::Mandate` is the body. Its canonical encoding is the object of
reference; the fields are:

| # | Field | Type | Meaning |
|---|---|---|---|
| — | `id` | `MandateId` | **derived** identifier (§4); not part of the hashed body separately — it *is* the hash of the body |
| 1 | `principal` | `EntityId` | the authority holder granting the mandate |
| 2 | `delegate` | `EntityId` | the identity receiving the authority |
| 3 | `permissions` | `Vec<Permission>` | what the delegate may do (§3) |
| 4 | `limit` | `Option<Quantity>` | total value the delegate may move **across all uses**; `None` = unbounded |
| 5 | `asset` | `Option<AssetClassId>` | the single asset class the delegate may touch; `None` = any (**only checked when `amount > 0`**) |
| 6 | `domain` | `DomainId` | the domain the mandate is valid in; must equal the transaction's domain |
| 7 | `recipients` | `Recipient` | who the delegate may pay (§3.2) |
| 8 | `valid_from` | `u64` | not valid before this **logical** time |
| 9 | `expires_at` | `Option<u64>` | invalid **at and after** this logical time; `None` = no expiry |
| 10 | `nonce` | `u64` | a unique nonce, so two mandates with otherwise-equal fields are distinct |
| 11 | `delegatable` | `bool` | whether the delegate may create sub-mandates (§6) |
| 12 | `parent` | `Option<MandateId>` | the mandate this one was derived from, when it is a sub-mandate |

Two notes that the object makes explicit:

- **One limit, one asset per mandate.** The concept listed *plural* spending
  limits and assets; the implemented body carries **one** `limit` and **one**
  `asset`. A delegate that needs several assets, or several independent budgets,
  uses several mandates (or a sub-mandate chain) — not one mandate with lists.
- **`amount` gates the asset/recipient/limit checks.** Asset, recipient and limit
  are evaluated only when the request's `amount > 0` (§5). A zero-amount call
  (e.g. a non-spending action) consumes no limit and is not recipient-checked.

### 2.1 Permissions

`uvo_authority::Permission` is a closed set. Its **encoding tag** is stable and
part of the wire format:

| Permission | Tag | Grants the right to |
|---|---|---|
| `Transfer` | 0 | move value **out of the principal's objects** |
| `Issue` | 1 | issue new value of an asset class the principal issues |
| `Delegate` | 2 | create a sub-mandate (**only when `delegatable`**) |
| `RevokeMandate` | 3 | revoke a mandate |
| `BindIdentity` | 4 | register or update an identity's device set |
| `Lock` | 5 | place a lock |
| `Unlock` | 6 | remove a lock |

### 2.2 Recipients

`uvo_authority::Recipient`:

| Variant | Meaning |
|---|---|
| `Any` | anyone |
| `Only(Vec<EntityId>)` | only the listed identities (an **empty** list authorises nobody) |
| `Not(Vec<EntityId>)` | anyone except the listed identities (an **empty** list = anyone) |

The recipient of a transfer is the `to` of each output. For the
**spending-limit** accounting the principal is always exempt (§5) — paying the
principal back is never recipient-checked against a limit.

---

## 3. Identity of a mandate and its signature

- **The identifier is derived, not chosen.** `Mandate::derive_id(body)` =
  `SHA-256` of the canonical encoding of the mandate **body** (the 12 fields
  above, in the map order 1–12). `Mandate::with_id` recomputes and stores it; the
  **decoder recomputes it** on every parse, so a wire form never carries a
  trusted `id` — the id is always re-derived from the fields.
- **The signature covers the id.** The principal signs the 32-byte `MandateId`
  with a device key under the context **`UVO/1.0 mandate`**
  (`uvo_hide::sign_mandate` / `verify_mandate`,
  `spec/identity/hide-profile.md` §4). `SignedMandate` carries the body plus an
  `Option<Signature>`:
  - `Some(sig)` — the mandate is transported on its own;
  - `None` — the mandate is carried **inside** a signed transaction, whose
    transaction signature already covers it (the mandate is inside the hashed
    transaction body).
- **Granting requires the principal.** `apply_delegate` accepts a mandate only
  when a signer is the **principal identity with a trusted device**
  (`RejectionCode::NoAuthority` otherwise).

---

## 4. Evaluation: pure and deny-by-default

`uvo_authority::evaluate(mandate, request, spent_so_far) -> Decision` is the whole
decision procedure. It returns `Allow` only when **every** check passes; the first
failing check returns `Deny(reason)`. The checks are applied in this exact order:

| Order | Condition (deny when …) | `DenyReason` |
|---|---|---|
| 1 | `mandate.domain != request.domain` | `DomainMismatch` |
| 2 | `mandate.principal != request.principal` | `PrincipalMismatch` |
| 3 | `mandate.delegate != request.delegate` | `NotDelegated` |
| 4 | `request.permission ∉ mandate.permissions` | `PermissionNotGranted` |
| 5 | `request.now < mandate.valid_from` | `NotYetValid` |
| 6 | `expires_at = Some(e)` **and** `request.now >= e` | `Expired` |
| 7 | **only if `amount > 0`:** | |
| 7a | `asset = Some(a)` **and** `Some(a) != request.asset` | `AssetNotAllowed` |
| 7b | recipient fails the `recipients` policy | `RecipientNotAllowed` |
| 7c | `limit = Some(l)` **and** `spent_so_far + amount > l` (or the add overflows) | `LimitExceeded` |

`Decision` is `Allow` or `Deny(DenyReason)`. `AuthorityRequest` supplies the
`permission`, `principal`, `delegate`, `asset`, `amount`, `recipient`, `domain`
and `now`.

Properties the definition guarantees:

- **Deny-by-default.** An absent `permissions` entry, a missing asset match, a
  recipient not covered, an exhausted limit — each denies. Nothing is allowed by
  default.
- **No clock, no I/O.** `now` is a field of the request, supplied by the caller;
  `evaluate` reads nothing. Choosing a trustworthy `now` is the caller's problem
  and is not solved here (`docs/limitations.md`).
- **Overflow is a deny, not a wrap.** `spent_so_far + amount` that would overflow
  `u128` denies with `LimitExceeded`; quantities never silently wrap.

`DenyReason` values: `DomainMismatch`, `PrincipalMismatch`, `NotDelegated`,
`PermissionNotGranted`, `AssetNotAllowed`, `RecipientNotAllowed`, `NotYetValid`,
`Expired`, `LimitExceeded`.

---

## 5. Spending accounting: only value that **leaves** the principal counts

A mandate's `limit` bounds value the delegate takes **away from the principal**. It
does **not** bound gross volume.

In `apply_transfer`, when a delegate moves an owner's objects:

- The set of transfers charged against the limit is **`outputs where output.to !=
  principal`** — i.e. **only payments that leave the principal**.
- **Change back to the principal is free**: an output whose `to` is the principal
  identity is never evaluated against the recipient policy or the limit.
- The running total per mandate is `State::mandate_spent: BTreeMap<MandateId,
  Quantity>` (INV-09). For each charged output the engine calls
  `evaluate(mandate, request, spent)` and then advances `spent` by that output's
  amount; the updated total is written back to the next state.

Worked shape (Genesis numbers): Alice grants the agent `limit = 50`. The agent
pays a compute provider 40 → charged 40, `mandate_spent = 40`. It then pays 20 →
`40 + 20 = 60 > 50` → `Deny(LimitExceeded)`, the transfer is refused. Had part of
a transfer returned to Alice, that part would not have been charged.

The limit is a **cumulative** cap across all uses, not a per-transaction cap.

**Chains.** The same accounting applies at **every** hop of a sub-mandate chain
(§6): a spend through a sub-mandate draws down the exercised mandate **and** every
ancestor, and it is the **owner** (the chain's root principal) whose objects move
-- so the charge set is outputs whose `to` is not the owner, evaluated once per
hop. A cumulative bound therefore cannot be evaded by hiding a spend behind a
deeper grant.

---

## 6. Sub-mandates: no amplification (INV-17)

A delegate may grant a **sub-mandate** only when the mandate is `delegatable`
(`Permission::Delegate` in the parent is also required to *use* the delegate path).
`apply_delegate` enforces, before a sub-mandate is accepted:

| Rule | Denied as |
|---|---|
| the `parent` exists | `RejectionCode::MandateMissing` |
| the parent is not revoked | `RejectionCode::MandateRevoked` |
| `child.principal == parent.delegate` (a sub-mandate's principal is the parent's delegate) | `RejectionCode::NoAuthority` |
| `parent.delegatable` is true | `RejectionCode::NoAuthority` |
| **no amplification** (`check_no_amplification`) | `RejectionCode::SubMandateAmplification` |

`uvo_authority::check_no_amplification(parent, child)` refuses a child that
exceeds its parent. It enforces exactly:

1. **Permissions.** Every `child.permissions` entry MUST be in
   `parent.permissions`; otherwise `PermissionNotGranted`.
2. **Limit.** If the child declares a `limit`, the parent MUST declare a
   `limit` and `child.limit ≤ parent.limit`; otherwise `LimitExceeded`. (A
   bounded child of an **unbounded** parent is refused: there is no parent bound
   for the child to be a subset of.)
3. **Expiry.** If the parent has an `expires_at`, the child MUST have one and
   `child.expires_at ≤ parent.expires_at`; otherwise `Expired`. A child of a
   time-bounded parent cannot outlive it.

**Scope of the check (named, so no reader assumes more).** The no-amplification
check covers **permissions, the limit and expiry**. It does **not** currently
constrain the **asset class**, the **recipient policy**, or **`valid_from`**; a
profile that requires those to be non-amplifying must say so and is not
implemented here (`docs/limitations.md`, "Mandate evaluation is single-hop").

**The whole chain is walked.** `check_no_amplification` is applied pairwise at
**every** hop of a chain of any length, not only against the direct parent. When
a transfer is presented under a mandate, the engine enumerates the chain from the
exercised mandate up to the root principal
(`uvo_authority::verify_delegation_chain_unsigned`, the state-level twin of
`verify_delegation_chain`) and refuses the transfer if **any** hop amplifies,
names a foreign principal, is missing, is revoked, or is outside its validity
window. Because permission-subsethood, the limit bound and the expiry bound are
each transitive, checking no-amplification pairwise at every hop bounds the
whole chain. The walk is bounded by `MAX_MANDATE_CHAIN_DEPTH`; a deeper chain is
refused rather than silently truncated. At use time the engine also evaluates
**every** hop against the request, so each mandate's own asset, recipient policy
and validity window apply to the spend, and the spend draws the limit of the
exercised mandate **and every ancestor**.

---

## 7. Revocation

- Only the **principal** may revoke: `apply_revoke_mandate` requires a signer that
  is the mandate's principal with a trusted device (`RejectionCode::NoAuthority`
  otherwise). Revocation is `Instruction::RevokeMandate` (tag `3`), body carries
  the `MandateId` and a free reason.
- A revoked mandate is recorded in `State::revoked_mandates`; the engine refuses
  any transfer that would rely on it, and refuses a sub-mandate whose parent was
  revoked.
- Revoking a mandate does **not** refund or reverse value already moved under it;
  it stops future use.
- Revocation of a **device** (identity level) and revocation of a **mandate**
  (authority level) are independent: the first removes *who may sign*, the second
  removes *what was granted*. A mandate to a delegate whose only device was
  revoked stops working because the identity snapshot no longer trusts the device.

---

## 8. Comparison with prior art

UVO does not replace a settlement rail. It is the **authorization object** and the
**ledger** beneath any rail: a card network (as in AP2) or a blockchain (as in
x402 / ERC-4337) can settle underneath a UVO mandate. The table records where each
scheme enforces its limits and what a delegate may be.

| | Authority object | Enforced **where** | Scope & expiry | Spend limit | Sub-delegation | Trust anchor | A value ledger? |
|---|---|---|---|---|---|---|---|
| **Google AP2** (Agent Payments Protocol, 2025) | "mandates" carried as **verifiable credentials** — Intent / Cart / Payment — signed by user, agent, merchant | by each counterparty **verifying the credential chain** through the payment flow | per-transaction lifecycle; constraints carried in the credential | expressed in the credential; the rail enforces settlement | not a delegation *graph*; mandates describe one purchase flow | the signer identities of the VCs + the underlying card rail | no — it authorises payments on existing rails |
| **x402** (Coinbase) | a signed **payment payload** in an HTTP header (HTTP 402 revival) | a **facilitator** verifies and settles | one request = one payment | the amount of that request | none | the payer's wallet key | yes, on the settlement chain (stablecoin) |
| **ERC-4337 session keys** | a **session key** on a smart-contract account | **on-chain**, by `validateUserOp` / modules | `validAfter` / `validUntil` window | whatever the module checks (e.g. allowlist, per-token cap) | possible only if the account code allows it | the account contract + the chain | yes (the chain) |
| **UVO mandate** | a canonical **signed `Mandate`** value (`uvo-authority`) | a **pure, deny-by-default** evaluator with no clock and no I/O, applied by the engine | permission set, one asset, recipient policy, domain, `valid_from`/`expires_at` | one cumulative `limit`, tracked in `mandate_spent` (change to the principal is free) | **first-class**: `parent` + `delegatable` + `check_no_amplification` (INV-17) | the principal's device key (hybrid, `spec/identity/hide-profile.md`) | yes — UVO is the ledger (`uvo-state`), independent of any rail |

**Positioning.**

- **Versus AP2.** Both use the word *mandate* and both sign the grant. AP2's
  mandates are **verifiable credentials exchanged through a purchase flow** and
  settle on card rails; UVO's mandate is a **state-transition authority object**
  evaluated deterministically by a ledger, with an explicit cumulative spend
  accumulator and a first-class sub-mandate graph. AP2 is not a value model; UVO
  is.
- **Versus x402.** x402 authorises **one payment per request** with the amount on
  the request; it has no delegation, no scoped budget and no notion of a delegate
  identity distinct from the payer. UVO authorises a **reusable, bounded grant**
  that a distinct delegate identity can exercise many times.
- **Versus ERC-4337 session keys.** ERC-4337 achieves similar *effects* (time
  windows, per-token caps) through **chain-specific smart-contract code**. UVO
  makes the same object **portable, rail-agnostic and deterministic**: the
  decision is a pure function an independent implementation can reproduce, with
  no EVM and no gas, and it is enforced by the economic engine rather than by an
  account contract.

### 8.1 The W3C Verifiable Credentials interop profile, and the other canonicalisation

A UVO mandate is **not** a W3C Verifiable Credential, and UVO's authority model is
**not** the VC model. Where UVO must **interoperate** with the W3C ecosystem it
does so through an interop profile, and that profile must be stated precisely
because the two models differ in exactly the way that matters:

- **W3C Verifiable Credentials Data Model v2.0** (W3C Recommendation, 15 May 2025,
  `https://www.w3.org/TR/vc-data-model-2.0/`) defines issuer/holder/subject roles
  and a *claim of truth* secured by Data Integrity 1.0 or VC-JOSE-COSE. **§5.9
  ("Authorization")** is explicit that the specification does *"not provide a
  complete solution for RBAC or ABAC. Authorization is not an appropriate use for
  this specification without an accompanying authorization framework."* A VC
  therefore asserts *that a claim is true*; a UVO **mandate** asserts *authority
  over value* under UVO's own framework — which is precisely the "accompanying
  authorization framework" VC §5.9 says VC does not supply. UVO's mandate **is**
  that framework; a VC, at most, **carries** a mandate's body in the interop
  profile.
- **The other canonicalisation.** If a UVO surface is expressed as a VC/JSON-LD
  graph, that graph is canonicalised and signed with **RDF Dataset Canonicalization
  1.0 (RDFC-1.0)** — the W3C Recommendation of 21 May 2024, successor to URDNA2015,
  `https://www.w3.org/TR/rdf-canon/` — **not** with UVO's deterministic CBOR. "One
  canonical encoding" is true **only inside UVO's CBOR** (`spec/value/binary.md`);
  it is **not** a claim that every UVO-adjacent surface uses one canonical form.
  The interop profile names RDFC-1.0 as *its* canonicalisation and does not pretend
  CBOR applies there.
- **Status lists and unlinkability.** VC 2.0 §4.10 requires that status lists
  *"MUST NOT enable tracking of individuals."* A UVO interop profile that carries
  `credentialStatus` inherits that duty; UVO's own revocation (State, §7) has no
  per-credential "phoning home" and no status-list dependence.

### 8.2 Versus AP2, x402 and ERC-4337 — where the authority lives

The §8 table records the comparison; the two points that must not be lost:

- **Versus AP2 (Google Agent Payments Protocol, 16 September 2025).** AP2's
  *Mandate* is a set of **verifiable credentials** (Intent / Cart / Payment) signed
  through a purchase flow on card rails, bound to A2A/MCP. UVO's mandate is a
  **state-transition authority object**, monetary-neutral and rail-independent,
  enforced by a deterministic ledger; the sub-mandate graph and the cumulative
  spend accumulator are first-class. AP2 is payments-centric; UVO is a value model,
  not a payments flow.
- **Versus x402 / ERC-4337.** x402 (HTTP-402 revival, Coinbase,
  `https://x402.org/`) authorises **one payment per request** with no delegation
  and no delegate identity distinct from the payer; ERC-4337 session keys
  (`https://eips.ethereum.org/EIPS/eip-4337`) achieve time-windows and per-token
  caps through **chain-specific contract code**, with signatures bound to `chainid`
  and the `EntryPoint` against replay. UVO makes the object **portable,
  rail-agnostic and deterministic** (no EVM, no gas), and puts the replay binding
  into the **canonical signed payload itself** (`spec/value/binary.md`, UVO-0012),
  not into an EIP convention layered over a chain. Both x402 and ERC-4337 settle
  *under* a UVO mandate; neither is UVO's authority model.

---

## 9. Rejection codes

The engine lifts a denied mandate into a typed `RejectionCode` (INV-09, INV-16,
INV-17):

| Code | When |
|---|---|
| `NoAuthority` | no signer is the owner or an authorised delegate; or a grant/revoke is not from the principal; or a delegation-chain link names a foreign principal |
| `MandateMissing` | a referenced (parent or ancestor) mandate does not exist |
| `MandateRevoked` | the mandate, or a link in its delegation chain, was revoked |
| `MandateDenied` | `evaluate` returned `Deny` (any reason; `LimitExceeded` carries the explicit limit message); or a hop of the chain is outside its validity window |
| `UntrustedDevice` | the delegate's device is not trusted by its identity |
| `SubMandateAmplification` | `check_no_amplification` refused a hop (the child against its parent) at **any** hop of a chain (INV-17) |

---

## 10. What this document does not claim

- It does **not** provide a trustworthy **time source**; `valid_from` and
  `expires_at` are compared against a caller-supplied logical time.
- It does **not** confine a sub-mandate's asset, recipients or `valid_from`
  (§6, scope of the check).
- It **does** walk sub-mandate chains of any length up to
  `MAX_MANDATE_CHAIN_DEPTH` at use time (through `parent` links to the root
  principal); it does **not** enumerate a chain deeper than that, which is
  instead refused.
- It does **not** guarantee that a mandate is *revocable-by-device* before it is
  used; revocation is a transaction like any other and takes effect at the state
  it is applied to.
- It does **not** revoke a mandate automatically on **expiry**; an expired
  mandate simply denies (`Expired`) unless the principal also revokes it.

---

## References

- `spec/identity/identity-and-ownership.md` (UVO-0003) — `EntityId`, the identity
  snapshot and the trusted-device test the delegate must pass.
- `spec/identity/hide-profile.md` (UVO-0004) — the hybrid signature and the
  `UVO/1.0 mandate` context.
- `spec/execution/determinism.md` (UVO-0005b) — why `evaluate` is pure.
- `spec/value/binary.md` (UVO-0002) — the canonical signed payload the replay
  binding lives in.
- W3C **Verifiable Credentials Data Model v2.0** (Recommendation, 15 May 2025,
  `https://www.w3.org/TR/vc-data-model-2.0/`) — the interop profile and the §5.9
  "Authorization" limit (§8.1).
- W3C **RDF Dataset Canonicalization** (RDFC-1.0 / URDNA2015, Recommendation,
  21 May 2024, `https://www.w3.org/TR/rdf-canon/`) — the *other* canonicalisation
  a VC/JSON-LD surface uses (§8.1).
- **Google AP2** — Agent Payments Protocol, 16 September 2025 (§8.2).
- **x402** (`https://x402.org/`) and **ERC-4337**
  (`https://eips.ethereum.org/EIPS/eip-4337`) — the agent-payment and
  account-abstraction neighbours (§8.2).
- `docs/invariants-status.md` — INV-09, INV-16, INV-17 and their tests.
- `docs/related-work.md` — the full prior-art positioning (AP2, x402, ERC-4337,
  and the rest).
