# Invariant status

The twenty invariants are the real specification. Each is enforced in code, and
each has a **positive** test (the rule holds) and a **negative** test (breaking
the rule is refused). The status column is deliberately conservative.

Where a test lives:
- `crates/uvo-execution/tests/invariants.rs` — the economic ones,
- `crates/uvo-format/tests/properties.rs` — the encoding ones,
- `conformance/` — the same rules reproduced by a second implementation.

| ID | Property | Enforced in | Positive test | Negative test | Status |
|---|---|---|---|---|---|
| INV-01 | Quantity conservation per asset class | `uvo-execution::apply_transfer`; `apply_burn`/`apply_consume`/`apply_redeem` destroy objects (B > 0); `apply_exchange` conserves each leg (I = B = 0) | `inv01_conservation_positive`, `burn_by_the_issuer_reduces_the_supply`, `consume_by_the_owner_reduces_the_supply`, `redeem_by_the_owner_and_the_issuer_reduces_the_supply`, `an_exchange_swaps_two_classes_atomically` | `inv01_conservation_negative`, `a_burn_not_signed_by_the_issuer_is_refused`, `a_redeem_without_the_issuer_is_refused`, `an_exchange_leg_must_conserve` | tested |
| INV-02 | No double-spend of finalized objects | `uvo-execution::apply_transfer` (spent tombstone) | `inv02_double_spend_positive` | `inv02_double_spend_negative` | tested |
| INV-03 | Every operation is authorized | `uvo-execution::apply` + `identity_authorised`, `apply_attest` (the attester must be a signer), `apply_prove` (the presenter must be the record's attester) | `inv03_authorization_positive`, `an_attestation_is_recorded_and_moves_nothing`, `an_identity_may_attest_about_itself`, `a_different_digest_is_a_different_statement`, `the_attestations_registry_is_part_of_the_state`, `a_proof_presents_a_recorded_attestation_and_writes_nothing`, `a_proof_may_be_presented_again` | `inv03_authorization_negative`, `only_the_attester_may_attest`, `an_attestation_by_an_unknown_attester_is_refused`, `an_attestation_about_an_unknown_subject_is_refused`, `an_identical_attestation_may_not_be_recorded_twice`, `only_the_attester_may_prove`, `a_proof_of_an_unrecorded_attestation_is_refused`, `the_subject_of_an_attestation_may_not_prove_it` | tested |
| INV-04 | No unauthorized issuance | `uvo-execution::apply_issue` (issuer check); `apply_burn` (issuer check); `apply_redeem` (issuer must honour the claim) | `inv04_issuance_positive`, `burn_by_the_issuer_reduces_the_supply` | `inv04_issuance_negative`, `a_burn_not_signed_by_the_issuer_is_refused`, `a_redeem_without_the_issuer_is_refused` | tested |
| INV-05 | Deterministic execution `F(S,T)=S'` | pure `apply` (no clock, no I/O) | `inv05_determinism_positive` | `inv05_determinism_negative` | tested |
| INV-06 | Atomicity of local transactions | `apply` builds `S'` before committing | `inv06_atomicity_positive` | `inv06_atomicity_negative` | tested |
| INV-07 | History integrity (hash-linked) | `Transaction::id` covers domain/chain/body | `inv07_history_positive` | `inv07_history_negative` | tested |
| INV-08 | Revocations are respected | `apply` untrusted-device gate | `inv08_revocation_positive` | `inv08_revocation_negative` | tested |
| INV-09 | Delegation limits are respected | `uvo-authority::evaluate` + `apply_transfer` | `inv09_delegation_positive` | `inv09_delegation_negative` | tested |
| INV-10 | Economic domains are separated | `apply` domain gate | `inv10_domain_positive` | `inv10_domain_negative` | tested |
| INV-11 | No unauthorized negative balances | unsigned `Quantity` + conservation | `inv11_overdraw_positive` | `inv11_overdraw_negative` | tested |
| INV-12 | No reuse of finalized transactions | `State::applied` set | `inv12_replay_positive` | `inv12_replay_negative` | tested |
| INV-13 | Locks/encumbrances respected | `apply_transfer` lock gate, `apply_lock`, `apply_burn`/`apply_consume`/`apply_redeem`, `apply_exchange`, `apply_lease`/`apply_pledge` (`encumbrance_prelude`), `apply_lend` + `discharge_repaid_loans` (the loan registry) | `inv13_locks_positive`, `a_lease_encumbers_the_object_and_the_lessee_releases_it`, `a_lease_may_follow_an_expired_lock`, `a_lease_lapses_when_its_term_passes`, `a_pledge_encumbers_the_object_and_the_pledgee_releases_it`, `a_pledge_does_not_lapse_with_time`, `a_lend_moves_possession_and_the_borrower_may_spend`, `returning_the_object_to_its_lender_discharges_the_loan`, `the_loans_registry_round_trips_and_changes_the_commitment` | `inv13_locks_negative`, `a_burn_of_a_locked_object_is_refused`, `a_redeem_of_a_locked_object_is_refused`, `an_exchange_locked_input_is_refused`, `a_lease_of_a_locked_object_is_refused`, `a_lease_whose_term_is_not_in_the_future_is_refused`, `a_pledge_of_a_locked_object_is_refused`, `a_second_loan_of_the_same_object_is_refused`, `a_loan_to_its_own_owner_is_refused`, `a_loan_to_an_unknown_borrower_is_refused`, `only_the_owner_may_lend_its_object`, `a_loan_due_now_or_in_the_past_is_refused`, `a_borrower_in_default_may_not_borrow_again`, `spending_a_lent_object_to_a_third_party_does_not_discharge_it`, `a_partial_repayment_does_not_discharge_the_loan`, `a_loan_of_a_missing_spent_or_encumbered_object_is_refused`, `a_loan_of_a_foreign_domain_object_is_refused` | tested |
| INV-14 | Assets of different issuers are distinct | asset-class equality in `apply_transfer` / `apply_exchange` | `inv14_asset_distinct_positive` | `inv14_asset_distinct_negative`, `an_exchange_leg_may_not_mix_classes` | tested |
| INV-15 | Binary representation compatibility | canonical CBOR codec | `inv15_binary_positive` | `inv15_binary_negative` | tested |
| INV-16 | Expiry conditions respected | `uvo-authority::evaluate` (`valid_from`/`expires_at`) | `inv16_expiry_positive` | `inv16_expiry_negative` | tested |
| INV-17 | No privilege amplification via delegation | `uvo-authority::check_no_amplification` | `inv17_amplification_positive` | `inv17_amplification_negative` | tested |
| INV-18 | Identity continuity across recovery | `apply_bind_identity` (root fixed) | `inv18_recovery_positive` | `inv18_recovery_negative` | tested |
| INV-19 | Accounting obligations conserved | conservation ⇒ Σ deltas = 0 | `inv19_accounting_positive` | `inv19_accounting_negative` | tested |
| INV-20 | Cross-domain asset migration consistency | object-domain gate in `apply_transfer` | `inv20_cross_domain_positive` | `inv20_cross_domain_negative` | tested |

## What "tested" means, and what it does not

- **tested** — a named test exercises the rule, and a single-byte mutation or a
  code change that breaks the rule makes that test fail. The relationship
  between a rule and its failure state is checked by the negative test and by
  the mutation suite (see `docs/limitations.md` for the exact coverage).
- **proven** — nobody has produced a machine-checked proof (`formal/tla/` holds
  the model of the transition function, not a proof of its refinement). No
  invariant is marked *proven*. The TLA+ model is checked by TLC in CI
  (`scripts/check-formal.mjs`) and states twelve of the twenty invariants
  (INV-01, INV-02, INV-03, INV-04, INV-08, INV-09, INV-10, INV-12, INV-13,
  INV-14, INV-18, INV-20) over the reachable states of a bounded abstraction — a
  regression guard on the model, not a proof covering the engine.
- **not demonstrated** — see `docs/limitations.md`. Several restrictions that a
  reader might assume are present (cross-domain finality proofs, a transparency
  service, a networked consensus) are genuinely absent and are listed there.

Changing an invariant, its enforcement or either of its tests **requires**
updating this file in the same commit. A status that moves backwards is a
finding, not an edit.
