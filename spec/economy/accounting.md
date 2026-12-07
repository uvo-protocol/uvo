# UVO-0018b — Accounting profile (`Assets = Liabilities + Equity`)

> **Status: draft.** The profile is **normative as a mapping** and **optional as
> a deployment choice**: a conforming UVO deployment *may* materialise it, and
> the protocol guarantees the precondition from which it follows. It does not
> change the wire format, any identifier, or any conformance vector.

UVO is monetary-neutral (UVO-0011) and owns no accounting of its own. This
document defines a **reading** of a UVO state as a set of accounts, chosen so
that the per-class conservation the engine already enforces (INV-01) becomes the
double-entry rule `Σ deltas = 0` — the accounting form of **INV-19**,
*Accounting obligations conserved*.

---

## 1. The identity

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

## 2. Reading a UVO state as accounts

- **Position.** An identity's holding of class `a` is
  `uvo-state::State::balance_of(owner, a)` — the sum of its **unspent, unlocked**
  objects of that class (VERIFIED). A position is always **per asset class**;
  classes are never summed together (INV-14).
- **Account model.** For each identity and each asset class, the profile uses two
  signed accounts:
  - an **Asset (holding) account** — the identity's position in the class, a
    *debit* (positive) balance;
  - a **Liability (issued) account** — for an identity that is the issuer of a
    class, the amount it has issued and not burned, a *credit* (negative)
    balance.
- **Equity.** The residual, `Assets − Liabilities`, for that identity. For a pure
  mint with no other activity, equity is unchanged (see §4).

**Signed convention.** Assets are positive, liabilities are negative; a balanced
set of entries sums algebraically to zero. Note the type split: a UVO
**balance** is an unsigned `u128` (`uvo-types::Quantity`, VERIFIED); **deltas**
in this profile are signed integers (`i128`, or a sign bit carried beside a
`Quantity`). The protocol stays unsigned; only the profile introduces signs.

**No rounding.** `AssetClass.decimals` is display precision only and "the engine
never sees this" (VERIFIED, `uvo-value`). All profile arithmetic uses the exact
integer `Quantity`; any division is an application concern outside the profile.

---

## 3. A transfer is a movement, not creation

A transfer consumes inputs owned by one or more identities (total `Σin`) and
produces outputs to recipients (total `Σout`), with `Σin = Σout` enforced by
INV-01 (`uvo-execution::apply_transfer`). Its accounting is pure movement:

| Account | Asset Δ | Liability Δ | Equity Δ | Reason |
|---|---|---|---|---|
| Each input owner `A` | −(that owner's inputs) | 0 | 0 | value leaves the holder |
| Each recipient `R` | +(amount to `R`) | 0 | 0 | value arrives |
| **Net** | **−Σin + Σout = 0** | 0 | 0 | conservation (INV-01) |

No account is created or destroyed; only the *composition* of assets across
identities changes. `I = B = 0`, so supply is unchanged (`Q_out = Q_in`,
UVO-0011).

### 3.1 Worked example — the Genesis numbers

Using the frozen Genesis scenario (VERIFIED, `docs/limitations.md`), one asset
class `TEST`, emitter identity `E`:

1. **Issue** — `E` issues 1000 `TEST` to Alice.
   `E` liability **+1000** (credit / negative), Alice asset **+1000**. Net `0`.
2. **Transfer** Alice → Bob, 300.
   Alice asset **−300**, Bob asset **+300**. Net `0`.
3. **Transfer** Alice → Provider, 40, executed by a **delegate** under a mandate
   (INV-09: `mandate_spent` +40, within limit).
   Alice asset **−40**, Provider asset **+40**. Net `0`.

Final positions: **Alice 660, Bob 300, Provider 40** (sum `1000`), and the
issuer's liability `1000`. Then `Assets (1000) = Liabilities (1000) + Equity
(0)`. This is the same fact the CLI prints as `660 + 300 + 40 = 1000`, seen
through the accounting lens.

---

## 4. Issue vs transfer — the difference the profile makes explicit

The two events are different in kind, not just in direction, and the accounting
identity shows why.

- **Transfer = movement.** Nothing is created or destroyed; the total per class
  is fixed (`I = B = 0`). Over identities, `Σ deltas = 0` — the implemented form
  of INV-19. A transfer needs only **ownership or a mandate** and passes the
  conservation check (INV-01, INV-03).

- **Issue = authorized creation.** Something real is added to the system, so
  double-entry demands a **counterparty account** that also changes. That
  counterparty is the **issuer's liability**: the issued value is an *obligation
  of the issuer*. So an issue moves

  ```
  +amount  to the holder's Asset account
  +amount  to the issuer's Liability account   (equity unchanged)
  ```

  and only then does the system balance. Without the liability side, an issue
  would be a creation *ex nihilo* and the accounting identity would break. An
  issue additionally needs an **issuer** and passes the authorization check
  (INV-04); an issue by anyone else is `RejectionCode::UnauthorizedIssuance`.

This is precisely why UVO keeps `Issue` and `Transfer` as separate instructions:
**"create" and "move" are different events with different authorities.** A
profile that treats them alike is not modelling UVO.

- **Burn / Consume** (specified, **not built**, `docs/limitations.md`) is the
  symmetric destruction: it removes the asset from the holder and the liability
  from the issuer, `B = amount` in the quantity law (UVO-0011). Until it is
  implemented, `B = 0` for every class.

An **issuerless class** (UVO-0011 §2.2) has no liability account worth keeping:
its supply is permanently zero, so its only entries are the empty set.

---

## 5. The precise invariant (INV-19)

**Statement.** For every transaction `T` accepted by `apply(S, T) = S'`, and for
every asset class `a`:

```
Σ_identities Δposition(owner, a)  +  Σ_issuers Δliability(issuer, a)  =  0
```

where `Δposition` is the signed change in holdings and `Δliability` counts value
issued and not burned.

For a **transfer** this reduces to `Σ_identities Δposition = 0`, which is exactly
the engine's `Σin = Σout` (INV-01). The engine enforces the **precondition**; the
profile is the accounting **interpretation** of that precondition. Nothing in the
wire format encodes accounting — INV-19 holds by construction.

**Enforcement.** `inv19_accounting_positive` / `inv19_accounting_negative`
(`docs/invariants-status.md`; "conservation ⇒ Σ deltas = 0"). Conservation is not
an accounting *choice*: any `ConservationViolation` refuses the whole transaction,
which is INV-06 (atomicity) — there is no partial application and therefore no
unbalanced intermediate state.

---

## 6. What the profile is not

- **Not a wire-format feature.** It changes no encoding, identifier or vector; an
  implementer who needs no accounting may ignore this document entirely.
- **Not a valuation model.** It does not map a class to fiat, model FX, interest,
  accrual, or provision for the *value* of a claim. Whether a class is money or a
  mere right is a deployment and legal question (UVO-0011 §6, the MiCA/TFR
  perimeter) — not this profile's.
- **Not a prescribed ledger product.** Codai's `packages/pay-ledger`
  (double-entry, append-only, hash-chained — `docs/01-research-synthesis.md` §2)
  is **prior art** that instantiates this shape; it is not a UVO dependency and
  is not required to conform.
- **Not arithmetic across classes.** The identity holds **per asset class**
  (INV-14); a single "total assets" figure across classes is meaningless in UVO.

---

## 7. Implementer checklist

- Keep protocol positions **unsigned**; introduce signs only inside the profile.
- Hold the identity **per asset class**; never sum across classes (INV-14).
- Model an **issue** as *issuer liability **and** holder asset, both* — an issue
  with no liability entry is unbalanced and is a defect.
- After **every** applied transaction, assert `Σ deltas = 0` per class as a
  **hard** check; a non-zero sum means a conservation bug upstream.
- Never let an accounting choice change whether a transaction is accepted:
  acceptance is `uvo-execution::apply`'s decision (INV-01…INV-20), not the
  profile's.

---

## References

- `docs/invariants-status.md` — INV-01, INV-06, INV-14, INV-19; the tests
  `inv19_accounting_positive` / `inv19_accounting_negative`.
- `docs/limitations.md` — the implemented instruction subset; the Genesis
  conservation proof `660 + 300 + 40 = 1000`.
- `docs/glossary.md` — *Issue*, *Quantity*, *Asset class*, *Object*.
- `spec/economy/monetary-models.md` (UVO-0011) — the quantity law and the
  money-vs-claim question.
- `spec/economy/simulation.md` (UVO-0018) — the trace this profile reads.
- `docs/01-research-synthesis.md` §2 — the codai double-entry ledger as prior art.
- `uvo-state::State::balance_of`, `uvo-value::{AssetClass, ValueObject}`,
  `uvo-execution::apply`.
