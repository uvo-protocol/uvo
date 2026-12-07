# Invariants as modelled in `formal/tla/UvoTransition.tla`

This file maps the invariants that the TLA+ model expresses to their INV ids, to
the Rust code that enforces them (`crates/uvo-execution/src/lib.rs`) and to the
tests named in [`docs/invariants-status.md`](../../docs/invariants-status.md).

The model covers **five** of the twenty invariants. The other fifteen are not
modelled; that is stated, not hidden (see the bottom of this file).

> **Scope of a check.** The predicates below are ordinary TLA+ state predicates.
> When TLC is run with `UvoTransition.cfg` it evaluates each one in every
> reachable state of the *bounded model* and reports the first counterexample, if
> any. This checks that the model's **guards** rule out the bad states — it is
> **not** a proof that the Rust refines the model. `docs/invariants-status.md`
> keeps every invariant marked *tested*, never *proven*, and this model does not
> change that.

The state predicates read a **ghost log** `history` (a sequence of accepted
steps). The log is what lets a transition property ("a spent object is never
spent again", "a tx id is never applied twice") be written as a *state*
predicate ("the log contains no repeated slot / tx id"). Each entry records the
signer `<<sid, sdev>>`, whether that device was trusted at the time (`trusted`),
the consumed slots (`inSet`), and the asset/amount for an Issue.

---

## INV-01 — Quantity conservation per asset class

- **Property.** For each asset class, the total unspent supply equals the total
  authorised issuance; a transfer moves value without creating or destroying it.
- **Rust.** `uvo-execution::apply_transfer` (the `total_in != total_out` check);
  `apply_issue` raises issuance and supply together. Enforced paths:
  `apply_transfer`, `apply_issue`.
- **Tests.** `inv01_conservation_positive`, `inv01_conservation_negative`
  (`crates/uvo-execution/tests/invariants.rs`).
- **Model predicate.**
  ```tla
  Inv01Conservation == \A a \in Assets : TotalUnspent(a) = IssuedFromHistory(a)
  ```
  `TotalUnspent(a)` sums the unspent objects of asset `a`; `IssuedFromHistory(a)`
  sums the amounts of the `"issue"` entries for `a`. The `Transfer` guard
  `InputTotal(ins) = OutputTotal(outs)` spends a sum `S` and creates the same sum
  `S`, so `TotalUnspent` is unchanged; `Issue` raises both sides by the same
  amount. Remove the guard and the predicate fails.

## INV-02 — No double-spend of finalized objects

- **Property.** An object can be consumed at most once; a spent object is never
  spendable again.
- **Rust.** `uvo-execution::apply_transfer` — the `ObjectState::Spent` tombstone
  check (`object.state != ObjectState::Unspent` ⇒ `DoubleSpend`).
- **Tests.** `inv02_double_spend_positive`, `inv02_double_spend_negative`.
- **Model predicate.**
  ```tla
  Inv02NoDoubleSpend ==
      \A i, j \in DOMAIN history :
          i < j => history[i].inSet \cap history[j].inSet = {}
  ```
  Only executed `Transfer`s have a non-empty `inSet`. The guard
  `ins \subseteq SpendableSlots` forbids consuming a slot that is already spent,
  so no slot can appear in two entries. Without that guard the intersection is
  non-empty and the predicate fails.

## INV-04 — No unauthorized issuance

- **Property.** Only the issuer of an asset class may issue it.
- **Rust.** `uvo-execution::apply_issue` — the `identity_authorised(state, issuer,
  &tx.signers)` check and the `class.issuer` lookup.
- **Tests.** `inv04_issuance_positive`, `inv04_issuance_negative`.
- **Model predicate.**
  ```tla
  Inv04IssuerOnly ==
      \A k \in DOMAIN history :
          history[k].kind = "issue" => history[k].sid = Issuer(history[k].asset)
  ```
  The `Issue` guard requires `sid = Issuer(a)`. If a non-issuer could issue, the
  log would record a `"issue"` entry whose `sid` is not the issuer and the
  predicate would fail.

## INV-08 — Revocations are respected (trusted device)

- **Property.** A transaction is authorised only by a device that its identity
  trusts *at the time*; a device removed from the trusted set can no longer
  authorise. `BindIdentity` is exempt — it is the operation that changes the set.
- **Rust.** `uvo-execution::apply` — the untrusted-device gate
  (`!trusted(state, signer.identity, signer.device)` ⇒ `UntrustedDevice`), with
  the explicit `BindIdentity` exemption; `identity_authorised` / `trusted`.
- **Tests.** `inv08_revocation_positive`, `inv08_revocation_negative`.
- **Model predicate.**
  ```tla
  Inv08TrustedDevice ==
      \A k \in DOMAIN history :
          history[k].kind # "bind" => history[k].trusted
  ```
  `trusted` on each entry is computed from the *pre-state*
  (`sdev \in identities[sid]`), and every non-bind guard requires it to hold, so
  the log records `TRUE` for those steps. The `"bind"` entries are exempt, as in
  the Rust: a founding or recovery bind may be signed by a device that is not yet
  trusted. If, say, `Transfer` omitted the trust guard, an entry with
  `trusted = FALSE` could appear and the predicate would fail.

## INV-12 — No reuse of finalized transactions

- **Property.** A transaction id is applied at most once; a replay is refused.
- **Rust.** `uvo-execution::apply` — the `state.applied.contains(&tx_id)` check;
  `State::applied` (`BTreeSet<TxId>`).
- **Tests.** `inv12_replay_positive`, `inv12_replay_negative`.
- **Model predicate.**
  ```tla
  Inv12NoReplay ==
      \A i, j \in DOMAIN history : i < j => history[i].tx # history[j].tx
  ```
  Every action's guard requires `t \notin applied`, and `applied` only grows.
  `applied` is a set (so it cannot hold a duplicate by construction); the ghost
  log *can*, which is why the check is stated over the log — it fails if a guard
  ever let a finalized id be applied again.

---

## Supporting predicates (not themselves an INV)

- `TypeOK` — every variable stays in its intended set. Guards reachable states;
  catches an action that would build a malformed object, identity, mandate, tx id
  or log entry.
- `AppliedConsistent` — the `applied` set and the ghost log agree on exactly
  which transaction ids are finalized; the two representations cannot drift.
  ```tla
  AppliedConsistent ==
      \A t \in TxIds :
          (t \in applied) <=> (\E k \in DOMAIN history : history[k].tx = t)
  ```

---

## What this model does NOT cover

The following INV ids are **not** expressed in `UvoTransition.tla`:

INV-03 (authorization, other than issuer/delegate), INV-05 (determinism),
INV-06 (atomicity), INV-07 (history integrity), INV-09 (delegation limits),
INV-10 (domain separation), INV-11 (negative balances), INV-13 (locks),
INV-14 (asset distinctness), INV-15 (binary compatibility), INV-16 (expiry),
INV-17 (no amplification), INV-18 (identity continuity), INV-19 (accounting),
INV-20 (cross-domain migration).

Among these, INV-14 is *implicitly* respected by the model (a transfer is single-
asset by guard) but is not stated as an invariant here. The others depend on
features the model deliberately abstracts away — the codec (INV-15, INV-07), the
clock (INV-16), the mandate limits and recipient sets (INV-09, INV-17), locks
(INV-13), domains (INV-10, INV-20) and the HIDE identity log (INV-18). They are
enforced and tested in Rust; see `docs/invariants-status.md` for their tests. This
file does not claim them.

Because the model abstracts cryptography, monetary precision and the identity
log, agreement between the model and `docs/invariants-status.md` on *these five*
is a design statement, not a proof. No invariant is *proven* in either document.
