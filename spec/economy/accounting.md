# UVO-0018b — Accounting profile (`Assets = Liabilities + Equity`)

- **ID:** UVO-0018b
- **Status:** specified (code built)
- **Crate(s):** `uvo-state` (`balance_of`), `uvo-value` (`AssetClass`,
  `ValueObject`), `uvo-execution` (`apply`, `delta`, `RejectionCode`)
- **Depends on:** UVO-0001, UVO-0001b, UVO-0005, UVO-0011, UVO-0018
- **Invariants:** INV-01, INV-06, INV-14, INV-19

**Normative as a mapping; optional as a profile.** This document is normative in
the sense that, *if* a deployment materialises accounting, the mapping to journal
entries and the identities below are fixed and MUST be followed exactly — an
implementer cannot choose a different reading and still claim this profile. It is
**optional** in the sense that a deployment MAY ignore the profile entirely: it
changes no wire format, no identifier and no conformance vector, and the protocol
guarantees the precondition (`INV-01`) from which it follows. The key words
**MUST**, **MUST NOT**, **SHOULD** and **MAY** are interpreted per RFC 2119.

UVO is monetary-neutral (UVO-0011) and owns no accounting of its own. This
document defines a **reading** of a UVO state as a set of accounts, chosen so
that the per-class conservation the engine already enforces (INV-01) becomes the
double-entry rule `Σ deltas = 0` — the accounting form of **INV-19**,
*Accounting obligations conserved*.

---

## 1. Definitions

- **Account** — a named, per-class place where a signed quantity is recorded. An
  account is always scoped to exactly one identity and one asset class:
  `(identity, class, kind)`. No account spans two classes.
- **Asset account** (holding account) — the identity's **position** in a class;
  a *debit* (positive) balance.
- **Liability account** (issued account) — for an identity that is the **issuer**
  of a class, the amount it has issued and not burned; a *credit* (negative)
  balance.
- **Equity account** — the residual for an identity, `Assets − Liabilities`
  (per identity, computed from its asset and liability accounts).
- **Position** — `uvo_state::State::balance_of(owner, a)`, the sum of the
  identity's **unspent, unlocked** objects of class `a` (VERIFIED). Always per
  asset class (INV-14).
- **Delta** — the signed change to an account's balance caused by one applied
  transaction. `ΔA` is the change in a position, `ΔL` the change in a liability.
- **Debit / credit convention** — assets are positive (debit), liabilities are
  negative (credit); a balanced set of entries sums algebraically to zero.
- **Journal entry** — one posting: `(account, Δ)` for a single account under a
  single applied transaction.
- **Balanced entry** — a set of journal entries for one class under one
  transaction whose signed deltas sum to `0`.
- **Posting rule** — the deterministic function that maps an instruction
  (`Issue`, `Transfer`, `Burn`) plus its effects into journal entries (§3).
- **Chart of accounts** — the set of accounts a deployment maintains; this
  profile fixes only the three kinds above and leaves any richer chart to the
  deployment.

**Type split.** A UVO **balance** is an unsigned `u128` (`uvo_types::Quantity`,
VERIFIED); the **deltas** of this profile are signed integers (`i128`, or a sign
bit carried beside a `Quantity`). The protocol stays unsigned; only the profile
introduces signs. **No rounding:** `AssetClass.decimals` is display precision
only and "the engine never sees this" (VERIFIED, `uvo-value`); all profile
arithmetic uses the exact integer `Quantity`, and any division is an application
concern outside the profile.

---

## 2. The identity

For every applied transaction and every asset class, the accounting entries of
the whole system net to zero. In classical form:

```
Assets = Liabilities + Equity
```

In UVO's form, the constraint that makes it hold at every step is:

```
Σ (signed deltas over all accounts) = 0     for each asset class, after each transaction
```

Because the engine refuses any transaction that does not conserve quantity per
class (INV-01, `RejectionCode::ConservationViolation`), the system cannot reach a
state in which the identity fails. The profile simply *exhibits* that fact in
accounting terms.

---

## 3. Normative rules (the posting rules)

The rules below are normative **for any implementation of this profile**. Each is
a `MUST`; deviations are profile bugs, not choices.

- **R1 — Per-class scope.** Every account is scoped to one asset class. Posting
  rules operate on one class at a time, and no total may be summed across
  classes (INV-14).
- **R2 — Sign convention.** Asset accounts are positive (debit), liability
  accounts are negative (credit). A balanced set of entries sums algebraically
  to zero.
- **R3 — Transfer is pure movement.** A `Transfer` consumes inputs owned by one
  or more identities (total `Σin`) and produces outputs to recipients (total
  `Σout`), with `Σin = Σout` enforced by INV-01
  (`uvo-execution::apply_transfer`). Its posting MUST be:

  | Account | Asset Δ | Liability Δ | Equity Δ |
  |---|---|---|---|
  | each input owner `A` | `−(that owner's inputs)` | `0` | `0` |
  | each recipient `R` | `+(amount to R)` | `0` | `0` |
  | **net** | `−Σin + Σout = 0` | `0` | `0` |

  No account is created or destroyed; only the composition of assets across
  identities changes. `I = B = 0`, so supply is unchanged (`Q_out = Q_in`,
  UVO-0011 §2.4).
- **R4 — Issue is authorised creation with a counterparty.** An `Issue` MUST
  post **both** sides: `+amount` to the holder's asset account **and** `+amount`
  (credit) to the issuer's liability account. Equity is unchanged. An issue with
  no liability entry is unbalanced and is a defect.
- **R5 — Burn, consume and redeem are symmetric destruction** (the engine
  instructions are **built**, GD-0004 and GD-0005; this profile's journal entries
  are built too). A `Burn`/`Consume`/`Redeem` MUST post `−amount` to the holder's asset
  account and `+amount` (debit) to the issuer's liability account, so the
  liability shrinks with the asset. `B = amount` in the quantity law (UVO-0011
  §2.4). The engine implements the destruction; the two journal entries above are
  this profile's mapping and are built.
- **R6 — Balance after every step.** After every applied transaction, for every
  class, `Σ deltas = 0` MUST hold as a **hard** check (INV-19). A non-zero sum is
  a conservation bug upstream, never a tolerated state.
- **R7 — The profile does not decide acceptance.** Whether a transaction is
  accepted is `uvo-execution::apply`'s decision (INV-01…INV-20). No accounting
  choice MAY change an accept/reject verdict.
- **R8 — Unsigned protocol, signed profile.** Protocol balances remain unsigned;
  signs appear only inside this profile (§1, type split).
- **R9 — Issuerless classes.** An issuerless class (UVO-0011 §2.3) has a
  permanently zero supply, so its only entries are the empty set; it MUST NOT be
  given a liability account.

### 3.1 Why Issue and Transfer are different in kind

The two events are different in kind, not just in direction, and the accounting
identity shows why. **Transfer = movement:** nothing is created or destroyed; the
total per class is fixed, and over identities `Σ deltas = 0`. **Issue = authorized
creation:** something real is added, so double-entry demands a **counterparty
account** that also changes — the **issuer's liability** (the issued value is an
obligation of the issuer). Without the liability side, an issue would be a
creation *ex nihilo* and the identity would break. This is why UVO keeps `Issue`
and `Transfer` as separate instructions: **"create" and "move" are different
events with different authorities.** A profile that treats them alike is not
modelling UVO.

---

## 4. Refusals

This profile adds no wire refusal — every refusal it observes is the engine's
(`uvo-execution::RejectionCode`). What the profile MUST do is treat the following
as errors; each is a condition a conforming implementation MUST detect and MUST
NOT paper over:

| Condition | The profile MUST | Engine `RejectionCode` it depends on |
|---|---|---|
| an accepted transaction leaves `Σ deltas ≠ 0` for some class | treat it as a conservation defect and fail the check (INV-19) | — (should be impossible; INV-01) |
| a `Transfer` would bridge two asset classes | not attempt to post across classes; the transaction is refused | `AssetClassMismatch` (INV-14) |
| a `Transfer` with `Σ inputs ≠ Σ outputs` | not post a partial/unbalanced entry; the transaction is refused whole | `ConservationViolation` (INV-01) |
| an `Issue` by a non-issuer, or on an issuerless class | post nothing; the transaction is refused | `UnauthorizedIssuance` (INV-04) |
| an `Issue` with `amount == 0` | post nothing; the transaction is refused | `ZeroAmount` (INV-01 / INV-04) |
| a signed-delta sum that overflows `i128` | refuse the computation (overflow is never a wrap) | — (integer rule, UVO-0005b §2) |

Because the engine refuses the whole transaction (INV-06, atomicity), there is no
partial application and therefore no unbalanced intermediate state for the
profile to observe.

---

## 5. Worked example (two-entry)

Using the frozen Genesis numbers (VERIFIED, `docs/limitations.md`), one class
`TEST` (issuer `E`), signed deltas per step:

**Step 1 — `Issue` 1000 `TEST` to Alice** (authorized creation; two entries):

| # | Account | Debit | Credit |
|---|---|---|---|
| 1 | `alice : asset : TEST` | `1000` | |
| 2 | `E : liability : TEST` | | `1000` |

Net per class: `+1000 − 1000 = 0`. Equity unchanged.

**Step 2 — `Transfer` Alice → Bob, 300 `TEST`** (movement; two entries):

| # | Account | Debit | Credit |
|---|---|---|---|
| 3 | `bob : asset : TEST` | `300` | |
| 4 | `alice : asset : TEST` | | `300` |

Net per class: `+300 − 300 = 0`. No liability and no equity entry.

**Step 3 — `Transfer` Alice → Provider, 40 `TEST`** (under a delegate mandate,
INV-09; two entries):

| # | Account | Debit | Credit |
|---|---|---|---|
| 5 | `provider : asset : TEST` | `40` | |
| 6 | `alice : asset : TEST` | | `40` |

Net per class: `+40 − 40 = 0`.

**Balances at the end (class `TEST`).** Positions: `alice 660`, `bob 300`,
`provider 40` (sum `1000`); issuer liability `1000`. Therefore

```
Assets (660 + 300 + 40 = 1000) = Liabilities (1000) + Equity (0)
```

This is the same fact the CLI prints as `660 + 300 + 40 = 1000`, seen through the
accounting lens. Note that no step ever carried a liability delta except the
`Issue`; every step netted to zero per class.

---

## 6. Testability

The profile is falsifiable by one assertion per state, and it ships its own
covering suite over the engine's objects. A conforming implementation MUST be
able to run:

```
cargo test -p uvo-accounting
cargo test -p uvo-execution --test invariants
```

and MUST pass the profile's `journal` suite
(`crates/uvo-accounting/tests/journal.rs`) plus the two named engine tests
(`docs/invariants-status.md`, INV-19):

- **Positive — `inv19_accounting_positive`:** for a transaction the engine
  accepts, the signed per-class delta sum is exactly `0`
  (`Σ_identities Δposition(owner, a) + Σ_issuers Δliability(issuer, a) = 0`).
- **Negative — `inv19_accounting_negative`:** a mutation that would create value
  without a counterparty account (an `Issue` with no liability entry, or a
  transfer that does not conserve) is caught — the engine refuses the whole
  transaction with `ConservationViolation` / `UnauthorizedIssuance`, so no
  unbalanced state is ever produced.

The deltas are computed on the `i128` differences of `u128` balances
(`uvo-execution::delta`) so that `Σ deltas = 0` is checked without leaving
integer arithmetic (UVO-0005b §2). A test that compares a value with itself pins
nothing: the negative test above MUST fail when the counterparty posting is
removed, or it is not testing INV-19.

---

## 7. What the profile is not

- **Not a wire-format feature.** It changes no encoding, identifier or vector; an
  implementer who needs no accounting MAY ignore this document entirely.
- **Not a valuation model.** It does not map a class to fiat, model FX, interest,
  accrual, or provision for the *value* of a claim. Whether a class is money or a
  mere right is a deployment and legal question (UVO-0011 §2.1, §2.6).
- **Not a prescribed ledger product.** Codai's `packages/pay-ledger`
  (double-entry, append-only, hash-chained — `docs/01-research-synthesis.md` §2)
  is **prior art** that instantiates this shape; it is not a UVO dependency and
  is not required to conform.
- **Not arithmetic across classes.** The identity holds **per asset class**
  (INV-14); a single "total assets" figure across classes is meaningless in UVO.

---

## 8. References

- `docs/invariants-status.md` — INV-01, INV-06, INV-14, INV-19; the tests
  `inv19_accounting_positive` / `inv19_accounting_negative`.
- `docs/limitations.md` — the implemented instruction subset; the Genesis
  conservation proof `660 + 300 + 40 = 1000`.
- `docs/glossary.md` — *Issue*, *Quantity*, *Asset class*, *Object*.
- `spec/economy/monetary-models.md` (UVO-0011) — the quantity law and the
  money-vs-claim question; the `Assets = Liabilities + Equity` obligation.
- `spec/economy/simulation.md` (UVO-0018) — the trace this profile reads.
- `spec/execution/determinism.md` (UVO-0005b) — the no-float, no-wrap integer
  rule that makes `Σ deltas = 0` a check on integers.
- `docs/01-research-synthesis.md` §2 — the codai double-entry ledger as prior art.
- `uvo-state::State::balance_of`, `uvo-value::{AssetClass, ValueObject}`,
  `uvo-execution::{apply, delta}`.
