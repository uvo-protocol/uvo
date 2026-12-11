# UVO-0011 — Monetary models

- **ID:** UVO-0011
- **Status:** specified
- **Crate(s):** `uvo-value` (`AssetClass`, `AssetClass::derive_id`),
  `uvo-state` (`balance_of`, `total_supply`), `uvo-execution`
  (`apply_issue`, `apply_transfer`, `delta`, `RejectionCode`)
- **Depends on:** UVO-0001, UVO-0001b, UVO-0002, UVO-0005, UVO-0010, UVO-0018b
- **Invariants:** INV-01, INV-04, INV-10, INV-14, INV-19

**Normative.** This document is normative **for what UVO does not decide** — the
monetary policy of a deployment — and descriptive of the shape UVO **does**
enforce: authorised creation and per-class conservation. The key words **MUST**,
**MUST NOT**, **SHOULD** and **MAY** are to be interpreted as described in RFC
2119. A specification that contradicts `docs/invariants-status.md` is wrong; the
invariants decide.

UVO is **not a currency** and names none (`docs/00-master-plan.md` §1). A
protocol that fixed a monetary policy would stop being implementation-neutral:
"how money behaves" is exactly what different deployments disagree about. UVO
therefore specifies the *substrate* on which a deployment MAY build any monetary
model — or none — and refuses to pick the model for it.

The one sentence that governs this document: **UVO provides the mechanism for
authorised creation, ownership and movement of value; it does NOT provide a
monetary policy, a unit of account, or a currency.**

---

## 1. Definitions

Every term this document uses has one meaning. Where a term maps onto code, the
crate and symbol are named.

- **Asset class** (`uvo_value::AssetClass`) — the namespace that decides which
  quantities are comparable. Two objects of different asset classes are never
  fungible, even under one issuer (INV-14). Its fields are
  `AssetClass { id, symbol, decimals, issuer, domain }`.
- **AssetClassId** — the identity of an asset class, **derived, not chosen**:
  `AssetClass::derive_id(symbol, decimals, issuer, domain)` is the
  domain-separated tagged hash `"UVO/1.0 asset-class"` over those four inputs
  (VERIFIED, `uvo-value`). The `id`, not the `symbol`, **is** the identity.
- **symbol** — a short human label (e.g. `TEST`, `EUR`). It is **not** the
  identity: two classes that share a symbol but differ in issuer or domain are
  **different** classes with different ids.
- **decimals** — display precision only (`u8`). **The engine never reads it**
  (VERIFIED, `uvo-value`); it changes no comparison and no arithmetic.
- **issuer** — `Option<EntityId>`, the only identity permitted to create units
  of the class (INV-04). `None` means an **issuerless class** (§2.3), whose
  supply is permanently zero.
- **domain** — the `DomainId` the class lives in; part of the class's derived
  identity, and the only space in which its units are spendable (INV-10).
- **Quantity** — an exact unsigned 128-bit integer (`uvo_types::Quantity`,
  wrapping `u128`). **No float exists in any economic field** (UVO-0005b §2).
- **supply of class `a` in state `S`** — the unspent quantity of that class:

  ```
  supply(a, S) = Σ { o.amount | o ∈ S.objects, o.asset = a, o.state = Unspent }
  ```

  This is exactly `uvo_state::State::total_supply(a)` (VERIFIED).
- **issuance `I_a(T)`** — the total quantity of class `a` **created** by
  transaction `T`. Non-zero only for an `Issue`.
- **burn `B_a(T)`** — the total quantity of class `a` **destroyed** by `T`.
  Non-zero only for a `Burn`/`Consume`/`Redeem`, which are **built** (GD-0004,
  GD-0005): all three mark the covered objects spent and so lower the class's
  supply by their sum.
- **quantity law** — `Q_out(a) = Q_in(a) + I_a(T) − B_a(T)` (§2.4), the
  per-class conservation statement.
- **unit of account** — a single common measure in which all prices are
  expressed. **UVO names none and MUST NOT.**
- **monetary-neutral** — a property of UVO: the protocol attaches no monetary
  semantics to any asset class; a class is a namespace, not a promise of money
  (UVO-0001 §5).
- **monetary policy** — the deployment-chosen rules: **issuance policy** (who
  issues, when, how much), **supply cap** (a maximum, or none), **decimals**
  (display scale), and **issuer model** (single issuer, multi-issuer, or
  issuerless). UVO decides none of these (§2.1).
- **conservation** — INV-01: for every applied transaction and every class, the
  quantity law holds.
- **double-entry identity** — `Assets = Liabilities + Equity`, read per asset
  class from the state (UVO-0018b); the accounting face of INV-19 (§2.5).

---

## 2. Normative rules

### 2.1 The axes a deployment decides, and UVO's role on each

UVO is monetary-neutral, so every monetary question is answered by the
deployment, with counsel where the law requires it. The table is the whole
contract: for each axis it names who decides, what UVO does, and what UVO
nevertheless enforces.

| Axis | Decided by | UVO's role | What UVO enforces regardless |
|---|---|---|---|
| **Unit of account** | the deployment | names none | nothing — UVO never equates two classes |
| **Issuance policy** (who, when, how much) | the class issuer and its rule set | models no schedule | authorisation (INV-04) and conservation (INV-01) |
| **Supply cap** (a maximum, or none) | the deployment | imposes none | only that supply changes by exactly `I_a − B_a` (INV-01) |
| **Decimals** (display scale) | the deployment | stores `decimals`, never reads it | the engine works in exact `Quantity` only |
| **Issuer model** (single / multi / issuerless) | the deployment | distinguishes none | an `Issue` requires the class's declared issuer (INV-04) |
| **Meaning of a unit** (claim, credit, right, token) | the deployment's legal/economic design | reads no meaning | uniform treatment; the protocol never interprets |
| **Price, peg, interest, FX, yield, collateral** | outside UVO | not modelled | no external read; determinism `F(S,T)=S'` (INV-05) |
| **Regulatory perimeter of a real monetary asset** | the owner, with counsel | records it as a governance input (§2.6) | never an engineering default |

A deployment therefore MAY issue a coin, and this specification neither
privileges nor forbids one. The project's own monetary scope is a recorded
governance decision (`../../governance/DECISIONS.md` GD-0002, record at
`../../docs/decisions/0002-native-asset-profile.md`), and the reference
implementation in this repository issues nothing.

### 2.2 What UVO MUST NOT decide

- UVO **MUST NOT** name, require or privilege a unit of account.
- UVO **MUST NOT** ship, privilege or reserve a "native" asset class, a genesis
  allocation, or a privileged symbol.
- UVO **MUST NOT** impose a supply cap, an issuance schedule, or any issuance
  rule beyond the authorisation of INV-04.
- UVO **MUST NOT** model a price, peg, interest rate, yield, collateral,
  liquidation, or FX, and **MUST NOT** consult an oracle. The transition
  performs no external read (INV-05; UVO-0005b §3).

### 2.3 What UVO MUST enforce

- An `AssetClass` **MUST** be monetary-neutral: no field of it encodes moneyness
  or a policy. `symbol`, `decimals`, `issuer` and `domain` are its whole content.
- The engine **MUST NOT** read `decimals` for any decision.
- An `Issue` **MUST** be signed by the class's declared issuer and **MUST**
  declare `amount > 0`; otherwise it is refused (INV-04, §3).
- An issuerless class (`issuer == None`) **MUST** have permanently zero supply:
  `apply_issue` refuses an issue on it, a `Burn` of it is refused too
  (`UnauthorizedBurn`, GD-0004) and a `Redeem` of it is refused
  (`UnauthorizedRedemption`, GD-0005), because both the burn and the redemption
  require a declared issuer (VERIFIED, `uvo-execution`). It is a nameable
  namespace with no monetary semantics.
- A `Transfer` **MUST** conserve quantity per class (`Σ inputs = Σ outputs`,
  INV-01) and **MUST NOT** span more than one class (INV-14).
- Quantities **MUST** be exact integers; no float field is permitted anywhere
  normative (UVO-0005b §2).
- An implementation **MUST NOT** sum, compare or convert quantities across asset
  classes. `balance_of` and `total_supply` are read **per class**.

### 2.4 The quantity law, stated per asset class

Define supply as in §1. For a transaction `T` applied to `S`, yielding `S'`:

```
Q_out(a) = Q_in(a) + I_a(T) − B_a(T)
```

where `Q_in(a) = supply(a, S)`, `Q_out(a) = supply(a, S')`, `I_a(T)` is issued
(non-zero only for `Issue`; INV-04 decides who may), and `B_a(T)` is burned
(non-zero only for `Burn`/`Consume`/`Redeem`, all **built** since GD-0004 and
GD-0005). The law is **per asset class** and is **never global**: quantities of
different classes do not combine (INV-14).

| Instruction | `I_a` | `B_a` | Effect on supply | Gate |
|---|---|---|---|---|
| `Transfer` | 0 | 0 | unchanged: `Q_out(a) = Q_in(a)` | INV-01, INV-03, INV-10 |
| `Issue` | `amount` | 0 | increases by `amount` | INV-04 (issuer only), `amount > 0` |
| `Burn` / `Consume` | 0 | `amount` | decreases by `amount` | issuer (BURN) / common owner (CONSUME); INV-01 |
| `Redeem` | 0 | `amount` | decreases by `amount` | common owner **and** class issuer (joint, GD-0005); INV-01 |
| `Exchange` (SWAP) | 0 | 0 | unchanged per class: each leg holds its own `Q_out(a) = Q_in(a)` | INV-01, INV-06 |
| `Lease` | 0 | 0 | unchanged: the object is encumbered, not moved (`Q_out(a) = Q_in(a)`) | INV-01, INV-13 |
| `Pledge` | 0 | 0 | unchanged: the object is encumbered as collateral, not moved (`Q_out(a) = Q_in(a)`) | INV-01, INV-13 |
| `Lend` | 0 | 0 | unchanged: a loan moves possession and records a debt, it creates and destroys nothing (`Q_out(a) = Q_in(a)`) | INV-01, INV-13 |
| `Attest` | 0 | 0 | unchanged: an attestation is a statement, it touches no balance at all | INV-01, INV-03 |
| `Prove` | 0 | 0 | unchanged: a proof is a presentation, it touches nothing | INV-01, INV-03 |

For a `Transfer` the engine enforces `Σ inputs = Σ outputs` and otherwise
returns `RejectionCode::ConservationViolation` (VERIFIED,
`uvo-execution::apply_transfer`). That is INV-01 in code. `Burn`/`Consume`/`Redeem`
are the `B_a(T) = amount` case: they destroy the covered objects and lower the
class's supply by their sum, with the authority in the table above (GD-0004,
GD-0005).

`Exchange` is the `I_a = B_a = 0` case taken to **two** legs: nothing is created
or destroyed, and **each leg independently conserves** its own class
(`Σ leg.inputs = Σ leg.outputs`), so the law above holds per class on both sides
at once. Two classes cross in one atomic step, and no class mixes with another
(INV-14); the swap is the mechanism of UVO-0012 §2.1 and the object of GD-0006.

`Lease` is the `I_a = B_a = 0` case with **no movement at all**: the object stays
owned by the lessor and only becomes encumbered for the term (INV-13), so supply,
ownership and the class's identity are all untouched. A lease is therefore
monetarily neutral by construction -- it is a right of use, not a transfer of
value -- and the object of GD-0007.

`Pledge` is the same `I_a = B_a = 0` case with **no movement and no term**: the
object stands as collateral for a pledgee until that pledgee releases it, so
again supply and ownership are untouched. The engine records no debt and no
price -- a pledge is an encumbrance, not a valuation -- which is why it changes
nothing in the quantity law (GD-0008).

`Lend` is the `I_a = B_a = 0` case that **does** move the value: possession goes
to the borrower, so two balances change, but the total does not -- the same
conservation law as a `Transfer`, with an obligation recorded beside it (the
lender, the borrower and the term end). Returning the object to its lender
discharges the obligation. A loan therefore prices nothing and mints nothing; it
is a claim *on a specific object*, not a valuation of one (GD-0009).
UVO does **not** model money supply as a lever (the endogenous-money critique,
`research/web-research.md` §8.1). Supply is an **output of issuance rules and
authority**, not a dial a central actor turns in isolation. Any study of the
supply those rules produce belongs to the **simulation harness (UVO-0018)**, and
even there it studies issuance, not price, demand or stability.

### 2.5 The accounting relationship UVO MUST NOT violate

Read per asset class, the state satisfies the double-entry identity

```
Assets = Liabilities + Equity
```

equivalently `Σ (signed deltas over all accounts) = 0` for each class after each
transaction. Because the engine refuses any transaction that does not conserve
quantity per class (INV-01, `RejectionCode::ConservationViolation`), UVO cannot
reach a state in which the identity fails. This is **INV-19**, *Accounting
obligations conserved*; the full posting rules and the mapping live in
**UVO-0018b** (`spec/economy/accounting.md`). This document states only the
obligation: a monetary model a deployment builds above UVO **MUST NOT** require
the protocol to violate `Assets = Liabilities + Equity`.

### 2.6 Governance recording (SHOULD)

A deployment **SHOULD** record each monetary choice of §2.1 — issuance policy,
supply cap, decimals, issuer model, and any regulatory classification — as a
**governance input** with its rationale, not as an engineering default. This is a
RECOMMENDED practice, not an enforced rule; the protocol enforces only what the
invariants say.

### 2.7 The EU regulatory perimeter (MiCA) — per-unit, never pre-classified

A unit built **on** UVO can be a regulated crypto-asset in the EU, and UVO cannot
and does not decide that. The relevant frame:

- **Regulation (EU) 2023/1114 (MiCA)** — the *Markets in Crypto-Assets
  Regulation* (CELEX `32023R1114`, `https://eur-lex.europa.eu/eli/reg/2023/1114/oj`)
  — sorts crypto-assets into **ART** (asset-referenced tokens), **EMT** (e-money
  tokens) and **other crypto-assets**, and imposes a **CASP** authorisation regime.
  Its duties attach to *offerors, issuers and service providers*.
- **ESMA** — *Markets in Crypto-Assets Regulation (MiCA)*,
  `https://www.esma.europa.eu/esmas-activities/digital-finance-and-innovation/markets-crypto-assets-regulation-mica`
  — the regulation *"entered into force in June 2023"*; ESMA maintains the
  **Interim MiCA Register** and is completing Level 2/3 measures and
  white-paper/order-book **data standards**. ESMA notes the white papers in its
  register *"have not been reviewed or approved by any competent authority."*

**The rule UVO MUST respect.** Being a *specification* does **not** place units
built on it outside MiCA. MiCA's duties attach to *offerors/issuers/CASPs*, and a
neutral format is not itself an offer — but the **classification of any given unit
(ART / EMT / other) is a per-unit legal determination**, not a property of the
specification. UVO therefore **MUST NOT** pre-classify, and **MUST NOT** claim
that "because UVO is a spec, anything on it is outside MiCA." Any unit a
deployment builds on UVO passes through this document (§2.1, §2.6) and a legal
opinion; the spec records the perimeter as a governance input and stops.

**Honesty tag.** The MiCA EUR-Lex text could **not** be fetched during the
research pass (EUR-Lex extraction failed); the regulation id and the ESMA page
*were* verified. No MiCA **article number** is quoted here, and none may be until
the text is read directly.

---

## 3. Refusals

Every condition below is one a conforming implementation **MUST** reject. The
`RejectionCode` is the machine-readable value (`crates/uvo-execution/src/lib.rs`);
the invariant column names the law protected.

| Condition | `RejectionCode` | Invariant |
|---|---|---|
| an `Issue` whose signer is not the class's issuer | `UnauthorizedIssuance` | INV-04 |
| an `Issue` of a class whose `issuer == None` | `UnauthorizedIssuance` | INV-04 |
| an `Issue` of a class not known in the domain | `UnknownAsset` | INV-04 |
| an `Issue` with `amount == 0` | `ZeroAmount` | INV-01 / INV-04 |
| a `Transfer` with `Σ inputs ≠ Σ outputs` | `ConservationViolation` | INV-01 |
| a `Transfer` whose inputs span more than one asset class | `AssetClassMismatch` | INV-14 |
| a transaction whose `domain` differs from the state's | `DomainMismatch` | INV-10 |
| a `Transfer` output with `amount == 0` | `ZeroAmount` | INV-01 |

No refusal may be defined in terms of a monetary policy: there is no
`SupplyCapExceeded`, no `ScheduleViolation`, no `PriceOutOfBand`. A monetary rule
a deployment wants is enforced **above** UVO, by choosing the transactions it
submits — never by the transition function.

---

## 4. Worked example

The frozen Genesis scenario (`docs/limitations.md` § *What is demonstrated*),
seen through this document's lens. One asset class and three instructions:

- **Asset class** — `symbol = "TEST"`, `decimals = 0`, `issuer = E`, one domain
  `D`. Its id is `AssetClass::derive_id("TEST", 0, E, D)` (a derived value; the
  id, not the symbol, is its identity).
- **Actors** — `E` (emitter / issuer), `alice`, `bob`, `provider` (identities).

| # | Instruction | Detail | `I_TEST` | `B_TEST` | `supply(TEST)` after |
|---|---|---|---|---|---|
| 0 | (genesis state) | empty domain | — | — | `0` |
| 1 | `Issue` | `E` → `alice`, `1000 TEST` | `1000` | `0` | `1000` |
| 2 | `Transfer` | `alice` → `bob`, `300 TEST` | `0` | `0` | `1000` |
| 3 | `Transfer` | `alice` → `provider`, `40 TEST` (under a delegate mandate) | `0` | `0` | `1000` |

Applying the quantity law `Q_out = Q_in + I − B` per step, class `TEST`:

- step 1: `Q_out = 0 + 1000 − 0 = 1000` ✔
- step 2: `Q_out = 1000 + 0 − 0 = 1000` ✔
- step 3: `Q_out = 1000 + 0 − 0 = 1000` ✔

Final positions (VERIFIED, the CLI prints this): **alice `660`**, **bob `300`**,
**provider `40`**, summing to `1000`; the issuer's liability is `1000`. The
conservation proof the CLI prints is `660 + 300 + 40 = 1000`.

**Ledger line** (accounting face, UVO-0018b), per class `TEST`:

```
Issue  1000 TEST → alice          issuer liability +1000 (credit)
Transfer  300 TEST  alice → bob   alice asset −300, bob asset +300
Transfer   40 TEST  alice → provider   alice asset −40, provider asset +40
```

Reading assets and liabilities at the end: `Assets = 1000`,
`Liabilities = 1000`, `Equity = 0`, so `1000 = 1000 + 0` — the identity of §2.5
holds, because the engine never accepted a non-conserving step.

---

## 5. Testability

This document is falsifiable, and its claims are already pinned by tests. To
verify that UVO enforces exactly what §2.3 claims (and nothing monetary in
addition), run:

```
cargo test -p uvo-execution --test invariants
```

The assertions that MUST hold, each with its named test
(`docs/invariants-status.md`):

- **Per-class conservation (INV-01):** `inv01_conservation_positive` accepts a
  transfer with `Σ inputs = Σ outputs`; `inv01_conservation_negative` refuses one
  with `Σ inputs ≠ Σ outputs` and `RejectionCode::ConservationViolation`.
  **Falsifier:** any accepted transfer where `supply(a, S') ≠ supply(a, S)`.
- **Authorised issuance (INV-04):** `inv04_issuance_positive` accepts an issue by
  the class issuer; `inv04_issuance_negative` refuses one by any other signer, or
  one on an issuerless class, with `RejectionCode::UnauthorizedIssuance`.
  **Falsifier:** a successful issue whose signer is not `class.issuer`.
- **Class distinctness (INV-14):** `inv14_asset_distinct_positive` /
  `inv14_asset_distinct_negative` show that two classes with the same symbol but
  different issuers are distinct and that a cross-class transfer is refused with
  `AssetClassMismatch`. **Falsifier:** any sum or comparison across two classes
  that the engine accepts.
- **Monetary neutrality (INV-05):** `inv05_determinism_negative` holds inputs
  fixed while varying the process environment and requires the result not to
  move — there is no external read, and therefore no price, oracle or clock.
  **Falsifier:** a transition whose result depends on anything but `(S, T, auth)`.

An independent implementation reproduces the same accept/reject verdicts by
supplying the same `AuthReport` (UVO-0005b §1.3); the frozen vectors are
`conformance/vectors/rejections.json` for the refusals of §3.

---

## 6. References

- `docs/00-master-plan.md` §1 (what UVO is and is not), §4 (the invariants and
  the quantity law `Q_out = Q_in + I − B`).
- `docs/invariants-status.md` — INV-01, INV-04, INV-10, INV-14, INV-19 and their
  tests.
- `docs/limitations.md` — the implemented instruction subset; the no-token,
  no-mainnet, no-custody position; the Genesis conservation proof.
- `docs/glossary.md` — *Asset class*, *Issue*, *Quantity*, *Domain*, *Commitment*.
- `spec/foundations/01-value-model.md` (UVO-0001) — the value object and the
  derived asset-class id.
- `spec/execution/determinism.md` (UVO-0005b) — no float, no external read.
- `spec/economy/accounting.md` (UVO-0018b) — the posting rules and INV-19.
- `spec/economy/simulation.md` (UVO-0018) — the harness that studies the supply
  an issuance rule set produces.
- `../../governance/DECISIONS.md` GD-0002, `../../docs/decisions/0002-native-asset-profile.md`
  — the recorded monetary-scope decision.
- `research/web-research.md` §8.1 (endogenous money), §8.3 (MiCA, TFR).
- **Regulation (EU) 2023/1114 (MiCA)** (CELEX `32023R1114`,
  `https://eur-lex.europa.eu/eli/reg/2023/1114/oj`) and the **ESMA** MiCA page
  (`https://www.esma.europa.eu/esmas-activities/digital-finance-and-innovation/markets-crypto-assets-regulation-mica`)
  — the EU perimeter, per-unit and not pre-classified (§2.7).
- `uvo-value::{AssetClass, AssetClass::derive_id}`,
  `uvo-state::{balance_of, total_supply}`,
  `uvo-execution::{apply_issue, apply_transfer, delta, RejectionCode}`.
