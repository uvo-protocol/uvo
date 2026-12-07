# UVO-0011 — Monetary models

> **Status: draft.** This document is normative for what UVO *does not* decide,
> and descriptive of the shape UVO *does* enforce. A specification that
> contradicts `docs/invariants-status.md` is wrong; the invariants decide.

UVO is **not a currency** and defines none (`docs/00-master-plan.md` §1). A
protocol that fixed a monetary policy would stop being implementation-neutral:
"how money behaves" is the thing different deployments disagree about. UVO
therefore specifies the *substrate* on which a deployment may build any monetary
model — or none — and refuses to pick the model for it.

---

## 1. What UVO decides, and what it leaves to the deployment

| Question | Decided by | UVO's role |
|---|---|---|
| Is there a native token? | the deployment / the owner | none — UVO privileges no asset class and ships no built-in one |
| How much is issued, when, and by whom? | the issuer of an asset class and its rule set | enforces only **authorization** (INV-04) and **conservation** (INV-01) |
| What a unit *is* (a claim, a metered credit, a right, a token)? | the deployment's legal and economic design | treats every class uniformly; the protocol never reads the meaning |
| Price, peg, interest, FX, yield, collateral? | outside UVO | not modelled; the engine performs no external reads |
| Regulatory perimeter of a real monetary asset? | the owner, with counsel | records it as a **governance input** (§6), never an engineering default |

The single sentence that governs this document: **UVO provides the mechanism for
authorized creation, ownership and movement of value; it does not provide a
monetary policy, a unit of account, or a currency.**

A deployment therefore *may* issue a coin, and this specification neither privileges nor forbids
one. That is a design property of the standard, not a statement of intent by this project: the
project's own monetary scope is a recorded governance decision (`../../governance/DECISIONS.md`
GD-0002, with the record at `../../docs/decisions/0002-native-asset-profile.md`), and the reference
implementation in this repository issues nothing.

---

## 2. The unit UVO reasons about: the asset class

An **asset class** (`uvo-value::AssetClass`) is the namespace that decides which
quantities are comparable. Two objects of different asset classes are never
fungible, even if their issuer is the same (INV-14). Its fields are:

| Field | Role |
|---|---|
| `id: AssetClassId` | the identity of the class (derived, not chosen) |
| `symbol: String` | a short human label (e.g. `TEST`, `EUR`); **not** the identity |
| `decimals: u8` | display precision only — "the engine never sees this" |
| `issuer: Option<EntityId>` | the identity permitted to issue, when there is one |
| `domain: DomainId` | the economic domain the class lives in (INV-10) |

The identifier is **derived** (VERIFIED, `uvo-value::AssetClass::derive_id`): a
domain-separated tagged hash `"UVO/1.0 asset-class"` over
`(symbol, decimals, issuer-or-zero, domain)`. Consequences an implementer must
hold onto:

- The `id`, not the `symbol`, is the identity. Two classes that share a symbol
  but differ in issuer or domain are **different** classes.
- Changing any input changes the id; there is no "the same class, renamed".

### 2.1 An asset class carries an issuer and a domain

The issuer is the only identity that may create units of the class (INV-04), and
the domain is the only space in which those units are spendable (INV-10). Both
are part of the class's derived identity, so a class is inseparable from *who
may create it* and *where it lives*.

### 2.2 The issuer field is optional, and an issuerless class cannot be issued

`apply_issue` refuses an issue when `class.issuer == None`, with
`RejectionCode::UnauthorizedIssuance` and the detail "asset class declares no
issuer, so nothing may be issued" (VERIFIED, `uvo-execution`). Because only
`Issue` creates objects and every other instruction consumes existing ones, an
issuerless class has a **permanently zero supply** under the implemented
instruction set. It is a nameable namespace with no monetary semantics — useful
as a schema placeholder or a test fixture, never as a unit of value.

### 2.3 No native token is required

There is:

- **no built-in asset class**, no genesis allocation and no privileged symbol;
- **no rule** that elevates one class over another;
- **no requirement** that any class be issued at all.

A conforming deployment satisfies UVO with classes it chooses. The Genesis
experiment issues exactly one class — `TEST`, `decimals = 0`, `issuer =` the
emitter identity — and demonstrates the conservation proof `660 + 300 + 40 =
1000` (VERIFIED, `docs/limitations.md` § *What is demonstrated*). Value in UVO
is whatever a deployment issues and its participants accept; the protocol
contributes ownership, authorization and conservation, not a coin.

---

## 3. The quantity law, stated per asset class

Define the supply of a class `a` in a state `S`:

```
supply(a, S) = Σ { o.amount | o ∈ S.objects, o.asset = a, o.state = Unspent }
```

This is exactly `uvo-state::State::total_supply(a)` (VERIFIED). For a transaction
`T` applied to `S`, yielding `S'`, the **quantity law** is:

```
Q_out(a) = Q_in(a) + I_a(T) − B_a(T)
```

where

- `Q_in(a) = supply(a, S)` — unspent supply before the transaction,
- `Q_out(a) = supply(a, S')` — unspent supply after it,
- `I_a(T)` — the total **issued** of class `a` by `T` (non-zero only for an
  `Issue`; INV-04 decides who may),
- `B_a(T)` — the total **burned** of class `a` by `T` (non-zero only for a
  `Burn`/`Consume`, which are specified but **not built** — `docs/limitations.md`).

The law is **per asset class** and is **never global**: quantities of different
classes do not combine (INV-14).

| Instruction | `I_a` | `B_a` | Effect on supply | Gate |
|---|---|---|---|---|
| `Transfer` | 0 | 0 | unchanged: `Q_out(a) = Q_in(a)` | INV-01 (Σ inputs = Σ outputs), INV-03, INV-10 |
| `Issue` | `amount` | 0 | increases by `amount` | INV-04 (issuer only), `amount > 0` |
| `Burn` / `Consume` | 0 | `amount` | decreases by `amount` | **specified, not built** |

For a `Transfer` the engine enforces `Σ inputs = Σ outputs` and otherwise returns
`RejectionCode::ConservationViolation` (VERIFIED, `uvo-execution::apply_transfer`).
That is INV-01 in code. `I_a` is gated by INV-04: an issue signed by anyone other
than the class's issuer is refused. Until `Burn`/`Consume` are implemented,
`B_a(T) = 0` for every class and every transaction.

### 3.1 Why not the quantity equation `MV = PY`

UVO does not model money supply as a lever. Supply is an **output of issuance
rules and authority**, not a dial a central actor turns in isolation (the
endogenous-money critique in `research/web-research.md` §8.1). Any "monetary"
study therefore belongs to the **simulation harness (UVO-0018)**, and even there
it studies *issuance and credit rules* and the supply they produce — **not**
price, demand or stability.

---

## 4. What counts as "monetary" is a deployment property

The following all have **identical representation** in UVO — they are asset
classes with an issuer and a domain — and UVO distinguishes none of them:

- a **fiat claim** (a redeemable obligation of the issuer);
- a **metered service credit** (e.g. compute units; the codai
  `usage_events` → `wallet_ledger` pipeline is prior art for this shape,
  `docs/01-research-synthesis.md` §2);
- a **mutual-credit** or clearing unit between parties;
- a **security or utility token**;
- **points**, a loyalty unit, or any other internal accounting token;
- a **non-monetary right** represented as a transferable object;
- a claim on a physical commodity.

Which of these is "money", and what obligations attach, is a **legal and
economic** question the deployment answers — not the protocol. This neutrality
across value types is the niche the research identifies
(`docs/01-research-synthesis.md` §5).

---

## 5. What UVO deliberately does not implement

Stated so an implementer does not build it into the protocol by accident:

- **No reference rate, oracle, peg or price.** The engine performs no external
  reads; determinism `F(S,T)=S'` forbids it (INV-05).
- **No interest, yield, collateral or liquidation.**
- **No monetary-policy rule of any kind** and no privileged issuance schedule.
- **No unit of account.** UVO never equates two classes; a "conversion" is an
  application's business, done by exchanging objects, never by arithmetic inside
  the engine.

A deployment may build any of the above *above* UVO. None of it is part of the
standard, and none of it changes the canonical wire format (UVO-0002).

---

## 6. The EU regulatory perimeter — a governance decision, with counsel

Any asset class that is *transferable and references value* may fall inside a
regulatory perimeter. UVO chooses **none** of that, and an engineer must not
choose it implicitly.

- **MiCA — Regulation (EU) 2023/1114** (*Markets in Crypto-Assets*). Its
  taxonomy distinguishes **asset-referenced tokens (ART)**, **e-money tokens
  (EMT**, referencing a single official currency**)**, and **"other
  crypto-assets"**, alongside the **CASP** authorization regime.
- **TFR — Regulation (EU) 2023/1113** (the "transfer of funds" / travel rule)
  extends originator/beneficiary information requirements to crypto-asset
  transfers.

Citations and the honest caveat that the exact application dates must be
confirmed on EUR-Lex are in `research/web-research.md` §8.3.

Stated as facts, not as choices this document makes:

- **The Genesis phase launches no token** — no issuance of a real monetary asset,
  no mainnet, no custody. That keeps UVO outside the perimeter by construction
  (`docs/00-master-plan.md` D9; `docs/limitations.md` § *Legal and naming*).
- **A deployment that issues a real monetary asset must decide its perimeter
  with counsel before it launches**: is the class an EMT, an ART, an "other
  crypto-asset", or a MiFID instrument? Who is the CASP? What
  originator/beneficiary data does TFR require on every transfer?
- **This is a governance decision, recorded as such** — the transcript's
  UVO-0016 *Governance* and UVO-0019 *Conformance*, and the process in
  `GOVERNANCE.md`. UVO provides the mechanism (domains, mandates, provenance,
  conservation); it does **not** assert compliance, and this document is not
  legal advice.

---

## 7. Consequences for an implementer

- Do not add a special "native" class. There is none; adding one is a profile
  decision, not a protocol change.
- Do not compare, sum or convert across asset classes. Use `balance_of` and
  `total_supply` **per class** (INV-14).
- Do not assume an issue exists. A conforming deployment may run with zero
  issuance for its whole life.
- If a class your deployment registers represents money, treat §6 as a blocking
  legal question **before** launch — not a documentation footnote.
- Enforcement map: **INV-01** per-class conservation, **INV-04** authorized
  issuance, **INV-10** domain separation, **INV-14** distinct issuers/classes.

---

## References

- `docs/00-master-plan.md` §1 (what UVO is and is not), §4 (the invariants and
  the quantity law `Q_out = Q_in + I − B`).
- `docs/invariants-status.md` — INV-01, INV-04, INV-10, INV-14 and their tests.
- `docs/limitations.md` — the implemented instruction subset; the no-token,
  no-mainnet, no-custody position.
- `docs/glossary.md` — *Asset class*, *Issue*, *Quantity*, *Domain*.
- `research/web-research.md` §8.1 (endogenous money), §8.3 (MiCA, TFR).
- `docs/01-research-synthesis.md` §2 (metered value prior art), §5 (the niche).
- `uvo-value::AssetClass`, `uvo-state::{balance_of, total_supply}`,
  `uvo-execution::{apply_issue, apply_transfer}`.
