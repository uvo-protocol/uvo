# UVO-0001b — State, Transition and the Twenty Invariants

- **ID:** UVO-0001b
- **Status:** specified
- **Crate(s):** `uvo-state` (`State`, `IdentitySnapshot`), `uvo-execution`
  (`apply`, `validate`, `Rejection`, `RejectionCode`)
- **Depends on:** UVO-0000, UVO-0001
- **Invariants:** INV-01 … INV-20 (this document is their home)

The key words **MUST**, **MUST NOT**, **SHOULD** and **MAY** in this document are
to be interpreted as described in RFC 2119. This is the authoritative list of the
twenty invariants; every other specification refines or serves one of them.

## 1. Definitions

### 1.1 The state `S = (E, O, A, R, L, P, H)`

The authoritative state of one economic domain is the tuple

$$
S = (E,\ O,\ A,\ R,\ L,\ P,\ H)
$$

It is a **pure value**: cloning it and applying a transaction yields the next
state, with no interior mutability, no clock and no I/O. Each letter class maps
onto a concrete field of `uvo_state::State` (the tuple has seven classes; the
struct needs ten fields, so `R` and `P` are one-to-many):

| Tuple | Meaning | `uvo_state::State` field(s) | Type |
|---|---|---|---|
| $E$ | entities — the identity snapshots | `identities` | `BTreeMap<EntityId, IdentitySnapshot>` |
| $O$ | objects — every value object, spent ones included | `objects` | `BTreeMap<ObjectId, ValueObject>` |
| $A$ | asset classes known to the domain | `assets` | `BTreeMap<AssetClassId, AssetClass>` |
| $R$ | rights — live mandates, their spend counters, the revoked set | `mandates`, `mandate_spent`, `revoked_mandates` | `BTreeMap<MandateId, Mandate>`, `BTreeMap<MandateId, Quantity>`, `BTreeSet<MandateId>` |
| $L$ | locks — encumbrances over objects | `locks` | `BTreeMap<LockId, Lock>` |
| $P$ | position — the domain and the monotone sequence number | `domain`, `seq` | `DomainId`, `u64` |
| $H$ | history — every applied transaction id | `applied` | `BTreeSet<TxId>` |

`IdentitySnapshot { root, devices, epoch }` is the engine's view of one identity:
`root` is the HIDE log root (stable across recovery, INV-18), `devices` the
currently-trusted set, `epoch` a monotone counter bumped on every update.

`S` is bound to one domain: `State.domain` fixes which domain `S` is the state
**of**, and no transaction from another domain applies to it (INV-10).

**`S` is committed, not trusted.** `State::commitment()` is the SHA-256 of the
canonical encoding of `S` (`uvo_crypto::sha256(to_canonical(S))`); two nodes that
agree on the state agree on one 32-byte value, which is the object a signature or
an audit pins. `S` round-trips exactly through `to_bytes` / `from_bytes` (INV-15).

### 1.2 The transition `T : S → S'`

A transaction `T` is a 6-field record (UVO-0002 for the bytes):

| Field | Type | Role |
|---|---|---|
| `domain` | `DomainId` | the economic domain it applies to |
| `chain` | `ChainId` | the ledger instance inside the domain |
| `timestamp` | `u64` | the logical time it is valid at (**a field**, not a clock) |
| `nonce` | `u64` | a nonce made unique by the submitter |
| `body` | `TxBody` | one variant per `Instruction` |
| `signers` | `Vec<SignerRef>` | the identities+devices whose signatures it declares |

`Transaction::id()` is `SHA-256(canonical(T))`, covering `domain` and `chain`
(INV-07). `Valid(S, T)` holds, equivalently `apply(S, T, auth)` returns
`Ok(S')`, iff **none** of the guards in §2.1 fails.

## 2. Normative rules

### 2.1 The transition function

`apply` (`crates/uvo-execution`) is the one transition function,
`(S, T, AuthReport) → Result<S', Rejection>`:

- it reads **no clock, no network, no environment** — `T.timestamp` is a field
  supplied by the caller (INV-05);
- it takes a second argument, an `AuthReport`, recording which declared signer
  devices had a *cryptographically verified* signature. Signature validity is
  HIDE's job; the engine decides only the **economic** question — is this signer
  *allowed* to do this here, now, for this amount.

The guard order is normative (the first failure wins):

| Guard (in order) | `RejectionCode` | Invariant |
|---|---|---|
| `T.domain == S.domain` | `DomainMismatch` | INV-10 |
| `T.id() ∉ S.applied` | `Replay` | INV-12 |
| at least one signer declared | `NoSigner` | INV-03 |
| every declared signer has a verified signature | `SignatureMissing` | INV-03 |
| every signer's device is trusted (except `BindIdentity`) | `UntrustedDevice` | INV-08 |
| body-specific rules (§3) | various | INV-01/02/04/09/13/14/17/18 |

On success `apply` **MUST** insert `T.id()` into `S'.applied` and increment
`S'.seq` by one, and **MUST** mutate nothing else outside the chosen applier. On
failure `S` **MUST** be byte-for-byte unchanged: `apply` builds `S'` on a clone
and returns the next state only on the success path (INV-06).

`validate(S, T, auth)` is `apply(S, T, auth).map(|_| ())`, i.e. it answers
`Valid(S,T)` without materialising `S'`.

### 2.2 The quantity law

For one asset class in one domain, over one transition:

$$
Q_{out} = Q_{in} + I - B
$$

- $Q_{in}$ — the spendable quantity of the class before the transition;
- $Q_{out}$ — the spendable quantity after it;
- $I$ — quantity **issued** by the transition (`Issue`, INV-04);
- $B$ — quantity **burned / consumed** by the transition.

The reference engine implements `Issue` ($I > 0$), every transfer with
$I = B = 0$, and `BURN`/`CONSUME` with $B > 0$ (GD-0004; both destroy the
covered objects and so lower the class's supply by their sum). Special cases:

- **Transfer** ($I = B = 0$): $Q_{out} = Q_{in}$ — this is INV-01.
- **Issue** ($I > 0$, $B = 0$): $Q_{out} = Q_{in} + I$, only by the asset's
  issuer (INV-04).
- Quantities are exact `u128` and arithmetic is checked, so no branch of this law
  can wrap or go negative (INV-11, INV-15).

### 2.3 The twenty invariants (authoritative)

Each invariant **MUST** have a positive test (the rule holds) and a negative test
(breaking the rule is refused); "enforced in" and the test names are the reference
implementation's, the **formal statement** is normative, and the **falsification**
is the one-line test that must fail when the rule breaks.

| ID | Property | Formal statement (what MUST hold) | Falsification (what MUST be rejected) |
|---|---|---|---|
| **INV-01** | Quantity conservation per asset class | For an accepted `Transfer` whose inputs $X$ and outputs $Y$ share one asset class $a$: $\sum_{y\in Y} \mathrm{amount}(y) = \sum_{x\in X} \mathrm{amount}(x)$; supply of $a$ changes only by $+I$ or $-B$. | A transfer whose outputs sum to inputs + 1 → `ConservationViolation` (`inv01_conservation_negative`). |
| **INV-02** | No double-spend of finalized objects | If `o.state = Spent` in `S`, no transaction accepted on `S` lists `o` among its inputs. | Spend `o` once, then submit a second transfer with `o` as an input → `DoubleSpend` (`inv02_double_spend_negative`). |
| **INV-03** | Every operation is authorized | Every declared signer of an accepted `T` has a verified signature, and the required actor (owner, issuer or principal) is a signer whose device is trusted by its identity. | Drop the owner from the `AuthReport`, or sign with an unregistered identity → `SignatureMissing` / `UnknownIdentity` / `NoAuthority` (`inv03_authorization_negative`). |
| **INV-04** | No unauthorized issuance | An `Issue` of class `a` is accepted only if a signer is `a.issuer` with a trusted device, and the amount is positive. | Issue `a` from a non-issuer signer, or from a class whose `issuer` is `None` → `UnauthorizedIssuance` (`inv04_issuance_negative`). |
| **INV-05** | Deterministic execution `F(S,T)=S'` | `apply` is a pure function: for fixed `(S, T, AuthReport)` it yields one `S'` with one `commitment()`, on every run and every machine. | Apply twice to clones of `S` and compare `commitment()`; any clock/IO/env read diverges (`inv05_determinism_negative`). |
| **INV-06** | Atomicity of local transactions | `apply` returns either `S'` or a `Rejection`; a rejected `T` leaves `S` byte-identical (no partial mutation). | Submit a `T` that fails late (a later output breaks conservation); assert `S.to_bytes()` unchanged (`inv06_atomicity_negative`). |
| **INV-07** | History integrity (hash-linked) | `TxId = SHA-256(canonical body)` and the body covers `domain` and `chain`, so any change to any field changes the id. | Flip one byte of a `TxBody` before re-hashing; assert the id changes and the old id is refused (`inv07_history_negative`). |
| **INV-08** | Revocations are respected | A signer whose device is not in its identity's current `devices` cannot authorize any transition except `BindIdentity`. | Remove device `d` from the `IdentitySnapshot`, sign a transfer with `d` → `UntrustedDevice` (`inv08_revocation_negative`). |
| **INV-09** | Delegation limits are respected | A delegate transfer is accepted only if `evaluate(mandate, req, spent) = Allow` for every output leaving the principal, and $\sum \text{spent} \le \text{mandate.limit}$. | Let the delegate spend `limit + 1` counting cumulative spend → `MandateDenied` (`inv09_delegation_negative`). |
| **INV-10** | Economic domains are separated | `T.domain = S.domain`, and every input object has `object.domain = S.domain`. | Apply a transaction built for domain $D_2$ to a `State` of domain $D_1$ → `DomainMismatch` (`inv10_domain_negative`). |
| **INV-11** | No unauthorized negative balances | `Quantity` is unsigned and `balance_of` is a checked sum; a transfer needs $\sum X \ge \sum Y$, so no balance is representable below zero. | `checked_sub` below zero yields `QuantityUnderflow`; a transfer exceeding the balance fails conservation (`inv11_overdraw_negative`). |
| **INV-12** | No reuse of finalized transactions | If `T.id() ∈ S.applied`, `T` is refused. | Apply the same `Transaction` twice → `Replay` (`inv12_replay_negative`). |
| **INV-13** | Locks/encumbrances respected | An input object with an active lock (`lock.is_active(now)` — `expires_at` absent or in the future) may not be spent. | Lock `o`, transfer `o` before expiry → `ObjectLocked`; after expiry the same transfer is accepted (`inv13_locks_negative`). |
| **INV-14** | Assets of different issuers are distinct | All inputs of a transfer share one `AssetClassId`, and `AssetClassId = H(symbol, decimals, issuer, domain)`, so distinct issuers ⇒ distinct ids. | Mix inputs of two asset classes in one transfer → `AssetClassMismatch` (`inv14_asset_distinct_negative`). |
| **INV-15** | Binary representation compatibility | The canonical encoding is a bijection: `decode(encode(x)) = x`, and any non-canonical byte string is refused. | Mutate a single canonical byte and re-decode (must differ or error); feed a non-canonical map order → `NonCanonical` / `Malformed` (`inv15_binary_negative`). |
| **INV-16** | Expiry conditions respected | A mandate authorizes a request only when `valid_from ≤ req.now < expires_at` (within its domain, permissions, asset and recipient scope). | Evaluate a request with `req.now ≥ expires_at` → `Decision::Deny(DenyReason::Expired)` (`inv16_expiry_negative`). |
| **INV-17** | No privilege amplification via delegation | `check_no_amplification(parent, child)`: `child.permissions ⊆ parent.permissions`, `child.limit ≤ parent.limit` when the parent is bounded, and `child.expires_at ≤ parent.expires_at`. | Create a sub-mandate with `limit > parent.limit` → `SubMandateAmplification` (`inv17_amplification_negative`). |
| **INV-18** | Identity continuity across recovery | For any accepted `BindIdentity` of identity `i`, the stored `root` equals the previous `root`; only `devices` and `epoch` (`+1`) change across recovery. | Submit a bind that changes `root` → `InvalidIdentityUpdate` (`inv18_recovery_negative`). |
| **INV-19** | Accounting obligations conserved | `Assets = Liabilities + Equity`, so over any accepted transition $\sum_{\text{entities}} \Delta \mathrm{balance}(\cdot, a) = 0$ for each asset class $a$ (Σ deltas $=0$). | Construct a transition with a non-zero net delta (creates value); conservation fails and Σ deltas $\neq 0$ (`inv19_accounting_negative`). |
| **INV-20** | Cross-domain asset migration consistency | An object's `domain` is fixed at creation; no transfer may consume an object whose `domain ≠ S.domain`, so value crosses domains only through a specified burn/mint + per-domain finality proof. | Present an input whose `object.domain ≠ state.domain` to a transfer → `DomainMismatch` (the object-domain gate) (`inv20_cross_domain_negative`). |

### 2.4 Status convention

- **tested** — a named test exercises the rule, and a change that breaks the rule
  makes that test fail (the negative test and the mutation suite establish this).
- **proven** — a machine-checked proof exists. **No invariant is marked proven**;
  `formal/tla/` models the transition, it does not refine the Rust.
- **not demonstrated** — see `docs/limitations.md` for restrictions a reader
  might assume are present (cross-domain finality proofs, a transparency service,
  a networked consensus) but which are genuinely absent.

Changing an invariant, its enforcement or either of its tests **MUST** update
`docs/invariants-status.md` in the same commit. A status that moves backwards is a
finding, not an edit.

## 3. Refusals

Every condition under which `apply` **MUST** reject is enumerated here, each with
its `RejectionCode` (`crates/uvo-execution/src/lib.rs`) and the invariant it
enforces. A conforming implementation **MUST** use the same code for the same
condition.

| `RejectionCode` | Condition that MUST be rejected | Invariant |
|---|---|---|
| `DomainMismatch` | `tx.domain != state.domain`, **or** an input object's `domain != state.domain` | INV-10, INV-20 |
| `Replay` | `tx.id()` is already in `state.applied` | INV-12 |
| `NoSigner` | the transaction declares no signer | INV-03 |
| `SignatureMissing` | a declared signer has no verified signature in the `AuthReport` | INV-03 |
| `UntrustedDevice` | a signer's device is not trusted by its identity (except `BindIdentity`), or a delegate's device is untrusted | INV-08 |
| `UnknownIdentity` | a referenced identity (recipient, etc.) is not registered | INV-03 |
| `ObjectNotFound` | a referenced object does not exist | — |
| `DoubleSpend` | an input object is already `Spent` | INV-02 |
| `ObjectLocked` | an input object has a lock active at `tx.timestamp` | INV-13 |
| `AssetClassMismatch` | inputs belong to different asset classes | INV-14 |
| `ConservationViolation` | outputs do not sum to inputs (also input/output overflow) | INV-01, INV-11 |
| `UnauthorizedIssuance` | an `Issue` is not signed by the asset's issuer, or the class has no issuer | INV-04 |
| `UnknownAsset` | the `Issue` names an asset class unknown to the domain | INV-04 |
| `ZeroAmount` | a zero amount where a positive one is required (issue, output) | INV-01/INV-04 |
| `EmptyTransfer` | a `Transfer` lists no inputs | INV-01 |
| `NoAuthority` | the operation needs the owner/issuer/principal and no signer holds it | INV-03, INV-09 |
| `MandateMissing` | a referenced mandate (to revoke, or a parent) does not exist | INV-09 |
| `MandateRevoked` | the (parent) mandate was revoked | INV-09 |
| `MandateDenied` | `evaluate` denies the payment (scope, recipient, expiry, or `spent + amount > limit`) | INV-09, INV-16 |
| `SubMandateAmplification` | a sub-mandate grants more than its parent | INV-17 |
| `InvalidIdentityUpdate` | a `BindIdentity` keeps no device, changes `root`, or is not authorised | INV-18 |
| `LockNotFound` | a referenced lock does not exist | INV-13 |
| `NotLockOwner` | the unlocker is not the lock holder | INV-13 |

## 4. Worked example

The frozen Genesis scenario (`conformance/scenarios/genesis.json`), one domain
`D = domain("genesis")`, asset `TEST` (issuer `emitter`). `S_0 = (E=∅, O=∅,
A={TEST}, R=∅, L=∅, P=(D, 0), H=∅)`.

| Step | Transaction | Effect on `S` | Outcome |
|---|---|---|---|
| 1 | `issue1`: emitter issues `1000` TEST to alice | insert object `o1 = (TEST, 1000, alice, index 0)`; `seq=1`, `applied={id(issue1)}` | accepted (INV-04) |
| 2 | `transfer1`: alice signs; inputs `[o1]`; outputs `[{bob,300},{alice,700}]` | `o1` → `Spent`; insert `o2=(TEST,300,bob)`, `o3=(TEST,700,alice)`; `seq=2` | accepted: `300+700=1000` (INV-01) |
| 3 | `delegate1`: alice → agent, `Transfer`, `limit=50`, asset `TEST` | insert mandate; `mandate_spent[..]=0` | accepted (INV-09) |
| 4 | `agent_pay`: agent signs; inputs `[o3]`; outputs `[{provider,40},{alice,660}]` | charge `40 ≤ 50` to the mandate; `o3`→`Spent`; new objects | accepted (INV-09); `mandate_spent=40` |
| 5 | `double_spend`: inputs `[o1]` again | none | **refused `DoubleSpend`** (INV-02) |

Final balances: alice `660`, bob `300`, provider `40`; total `1000` — conservation
holds (INV-01) and the per-entity deltas sum to zero (INV-19). Step 5 shows the
refusal path: the transaction produces no `S'`, and `S` is unchanged (INV-06).

## 5. Testability

The document is falsified by the invariant tests and the conformance gate:

1. `crates/uvo-execution/tests/invariants.rs` holds `invNN_*_positive` and
   `invNN_*_negative` for INV-01 … INV-20. A change that removes a guard **MUST**
   make the matching negative test fail; a change that breaks a rule with no test
   failing means this section is false.
2. `crates/uvo-format/tests/properties.rs` covers INV-15 (round-trip and
   single-byte mutation).
3. `node conformance/harness/run.mjs --require-complete` reproduces every
   outcome in `conformance/scenarios/genesis.json` and
   `conformance/scenarios/invariants.json` — including the refusals named in the
   right-hand column above (`DoubleSpend`, `ConservationViolation`,
   `UnauthorizedIssuance`, `MandateDenied`, `ObjectLocked`, `UntrustedDevice`,
   `SignatureMissing`) — in **every** listed implementation.
4. `docs/invariants-status.md` **MUST** stay in sync: it names the enforcing
   function and both tests per invariant; a divergence between it and this table
   is a defect.

## References

- State and its commitment: `crates/uvo-state/src/lib.rs` (`State`,
  `IdentitySnapshot`, `State::balance_of`, `State::total_supply`,
  `State::commitment`).
- The transition function and every rejection code: `crates/uvo-execution/src/lib.rs`
  (`apply`, `validate`, `AuthReport`, `Rejection`, `RejectionCode`, `delta`,
  `total_supply_all`).
- Mandate evaluation and no-amplification: `crates/uvo-authority/src/lib.rs`
  (`evaluate`, `check_no_amplification`, `DenyReason`, `Decision`).
- Authoritative status of each invariant: `docs/invariants-status.md`.
- Frozen vectors that reproduce these rules: `conformance/` (`vectors/`,
  `scenarios/`).
- What is not proven: `docs/limitations.md`.
