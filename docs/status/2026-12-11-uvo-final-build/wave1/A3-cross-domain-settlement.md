# A3 — Cross-domain finality & settlement honesty review

**Question.** Read `spec/interoperability/settlement.md` (UVO-0012),
`cross-domain-finality.md` (UVO-0015), their `spec/registry.json` entries,
`docs/limitations.md` and `governance/LEVELS.md` level 6; VERIFIED-confirm what is
actually built (the replay binding + the local atomic `EXCHANGE` swap); confirm
escrow / conditional transfer / external-rail are absent; produce **exact**
wording edits to keep the repo honest; and give an IN/OUT verdict for G-S3, G-S4,
G-C2.

**Scope.** Read-only. One file written: this report. HEAD `86d39297a16e`.

---

## 1. Answer (summary)

The honesty surface is **already close to correct**. Three things are wrong or
imprecise and need the edits in §5:

1. `docs/limitations.md` — the "no escrow" fact is buried inside a bullet that
   gives no credit to the **local atomic exchange that IS built**, and there is
   **no explicit "no external-rail settlement" bullet**. Both must be split out.
2. `governance/LEVELS.md` level 6 — the summary-table row (`Not met`) is **correct
   and stays**; only the evidence/why lines should name the exact code path and
   record the escrow/conditional-transfer verdict (they currently omit escrow).
3. `spec/registry.json` UVO-0012 `"build": "partial"` — **correct, keep it**. The
   document has two halves on one axis: replay binding + local exchange are real;
   escrow / conditional / external-rail are not.

**escrow / conditional transfer verdict: (b) OUT — finality-dependent.** The only
local primitive is `Lock` (custody) and the local `EXCHANGE` (atomic swap between
two principals *inside one domain*). A **conditional** transfer a counterparty can
rely on requires a machine-checkable finality rule the counterparty verifies
without trusting the operator (UVO-0015 SR-11 / XR-3), which does not exist. So
escrow-as-custody is expressible locally (Lock), but conditional transfer and
external-rail settlement are OUT of the Genesis finish line.

---

## 2. VERIFIED — what IS built

### 2.1 The replay binding to `(domain, chain, entrypoint)` — VERIFIED

**Exact code path (the hashed body):**

- `crates/uvo-transaction/src/lib.rs:706` — `Transaction::id()` =
  `TxId::from_hash(uvo_crypto::sha256(&uvo_format::to_canonical(self)))`.
- `crates/uvo-transaction/src/lib.rs:717` — `impl Encode for Transaction` emits a
  **six-field map whose order is the hash pre-image**:
  - field **1** = `domain` (`DomainId`),
  - field **2** = `chain` (`ChainId`),
  - field **3** = `timestamp`,
  - field **4** = `nonce`,
  - field **5** = `body: TxBody` (the **entrypoint** — `TxBody::instruction()`),
  - field **6** = `signers`.
- So `domain` (1), `chain` (2) and the entrypoint body (5) are **inside the hash
  pre-image**. This is the structural replay binding.
- Signature is taken over the id and carried **outside** the body:
  `SignedTransaction` at `crates/uvo-transaction/src/lib.rs:816`; the doc string at
  the top of the crate (`lib.rs:1-9`) states the binding explicitly.
- Engine-level gates that consume the binding (VERIFIED, read):
  - `crates/uvo-execution/src/lib.rs:194` — `apply` refuses
    `tx.domain != state.domain` → `RejectionCode::DomainMismatch`.
  - `crates/uvo-execution/src/lib.rs:200` — `apply` refuses a `TxId` already in
    `state.applied` → `RejectionCode::Replay` (INV-12).
- Test: `crates/uvo-transaction/src/lib.rs:912` — `different_domains_change_the_id`
  mutates `domain` and asserts `id_a != a.id()` with the message *"the domain is
  inside the hashed bytes (replay binding)"*. **VERIFIED by reading the source.**

The caps-offset vector table in settlement.md §4 (`base` / `domain variant` /
`entrypoint variant` → three distinct `TxId`s) is the wire-level proof of the same
fact. **EXPECTED** reproducible (the derivation is `to_canonical` + SHA-256, both
frozen; not re-run here).

### 2.2 The local EXCHANGE atomic swap (GD-0006) — VERIFIED

- `crates/uvo-execution/src/lib.rs:265` — dispatch:
  `TxBody::Exchange { leg_a, leg_b } => apply_exchange(state, &mut next, tx, leg_a, leg_b)?`.
- `crates/uvo-execution/src/lib.rs:1509` — `fn apply_exchange(...)`. Both legs are
  resolved (`resolve_leg`, `lib.rs:1349`), both authorised
  (`authorise_leg`, `lib.rs:1412` — joint two-sided rule), and only then are all
  inputs of both legs marked `Spent` and the outputs written. **All-or-nothing**
  (INV-06) is structural: the successor `next` is discarded on any `Rejection`
  before `apply` commits it (`apply`, `lib.rs:193-286`).
- `TxBody::Exchange` and `Leg` are defined at `crates/uvo-transaction/src/lib.rs:190`
  (`Leg`) and `:112`... (the `Exchange` variant, `kind()` = 10; `instruction()` →
  `Instruction::Exchange`).
- Tests (VERIFIED, read the names/assertions):
  `crates/uvo-execution/tests/invariants.rs:1605`
  `an_exchange_swaps_two_classes_atomically`, plus negatives
  `an_exchange_with_an_empty_leg_is_refused` (`:1627`),
  `an_exchange_leg_must_conserve` (`:1645`),
  `an_exchange_needs_both_parties` (`:1685`),
  `an_exchange_locked_input_is_refused` (`:1703`),
  `an_exchange_spent_input_is_refused` (`:1762`).
- Frozen vector: `conformance/vectors/encoding-bodies.json:65`
  `"id": "txbody-exchange-two-legs"` — the two-leg body is canonically encoded in
  the frozen set.

### 2.3 Escrow / conditional transfer / external rail — ABSENT — VERIFIED

`rg -n "escrow|conditional|external.rail|iso20022|ISO 20022" crates/**/*.rs`
returns **only test strings** (`reason: "escrow"` used as a Lock memo in
`crates/uvo-execution/tests/invariants.rs` and `crates/uvo-ownership/src/lib.rs`) —
**no `Escrow` type, no `Conditional` variant, no rail bridge, no ISO 20022
mapping in code.** Corroborated by:
- `spec/interoperability/settlement.md:311-335` ("What is NOT implemented").
- `spec/interoperability/cross-domain-finality.md:4` (*"no per-domain finality
  proof … exists"*).
- `docs/03-codwen-integration.md:28,30,52` — the codwen integration *plan* lists
  `settlement/clearing/netting, dispute/escrow states` and a `uvo_settlements`
  table as **future** work, and line 52 confirms *"No custody, no real-value
  settlement"* until the licence exists. Nothing is in the Genesis repo.
- `spec/execution/instructions.md:146` — `SETTLE` = **"no"** (specified-not-built),
  *"reserved for `UVO-0012` / `UVO-0015`"*.

---

## 3. Verdict — is escrow / conditional transfer (a) in-line or (b) OUT?

**(b) OUT — finality-dependent.** With the one nuance that pure *custody* exists:

- **Escrow-as-custody (IN, already expressible):** `Lock`/`Unlock`
  (`TxBody::Lock`, kind 5) hold objects so the owner cannot transfer them; a
  third party can be the release authority via a mandate. But there is **no
  first-class `Escrow` instruction and no dispute flow** — release is a manual
  second transaction, not a conditional rule.
- **Conditional transfer (OUT):** a transfer that a counterparty can *rely on* —
  the spec's meaning (UVO-0012 SR-5, SR-11) — requires the *condition* to be a
  machine-checkable finality rule the counterparty verifies **without trusting the
  operator** (UVO-0015 SR-11 / XR-3 / XR-11). No such rule, proof or verifier
  exists. Building it needs the finality layer, which needs a network (UVO-0008)
  and consensus (UVO-0007), neither of which the Genesis phase has.
- **External-rail settlement (OUT):** UVO-0012 SR-12 requires a named mapping
  (ISO 20022) and a **separate profile**; the engine must not be assumed to reach
  any rail. Nothing is implemented.

**Reason in one line:** escrow/conditional transfer is *not* a locally-buildable
primitive the way `EXCHANGE` was — it is a settlement a counterparty must be able
to trust, and trust requires the cross-domain finality proof (UVO-0015), which is
the network/consensus-dependent layer Genesis deliberately omits.

---

## 4. IN / OUT verdicts for the B-gap rows

| gap | item | verdict | one-line reason to record |
|---|---|---|---|
| **G-S3** | Cross-domain finality proofs + duplication prevention (UVO-0015) — the stated differentiator | **OUT** of the Genesis finish line | Finality-layer work that depends on a network (UVO-0008/G-S1) and a consensus rule (UVO-0007/G-S2); Genesis deploys no network, so no per-domain proof can be emitted or consumed — spec is complete and `build: not built` is honest. |
| **G-S4** | Settlement (UVO-0012) — escrow / conditional transfer / external rail | **OUT** of the Genesis finish line (the *built* half is IN and done) | The locally-buildable half — replay binding + atomic local `EXCHANGE` — is **built and tested** (IN, §2); escrow / conditional transfer / external-rail settlement are finality-dependent (OUT, §3), so `build: partial` is the correct, honest state and no further local work is owed. |
| **G-C2** | Vectors do not cover cryptography / network / consensus / cross-domain finality | **OUT** of the Genesis finish line | You cannot freeze a cross-domain (or consensus) vector before the layer exists; the frozen set correctly stops at the deterministic core + canonical codec — add vectors only as G-S1/G-S3 land. |

---

## 5. EXACT copy-paste edits

### 5.1 `docs/limitations.md` — replace the "Consensus, network, settlement" section tail

**Current (VERIFIED, `docs/limitations.md:38-48`):**

```markdown
- **No cross-domain finality proofs.** The interoperability specification
  describes per-domain finality and cross-domain duplication prevention, and the
  replay binding to `(domain, chain, entrypoint)` **is** implemented (the domain
  and chain are inside the hashed transaction body). The finality *proof* between
  two independent domains is **not** implemented.
- **No compute market, no order book, no escrow/dispute flow.**
```

**Proposed:**

```markdown
- **No cross-domain finality proofs.** The interoperability specification
  describes per-domain finality and cross-domain duplication prevention, and the
  replay binding to `(domain, chain, entrypoint)` **is** implemented (the domain
  and chain are fields 1 and 2 of the hashed transaction body, the instruction is
  the body in field 5; `Transaction::id`, `crates/uvo-transaction/src/lib.rs`).
  The finality *proof* between two independent domains is **not** implemented:
  there is no per-domain finality proof, no duplication guard keyed by source
  object id and no cross-domain move instruction (UVO-0015).
- **Atomic local exchange is built; escrow and conditional transfer are not.**
  Two independent principals can swap value atomically **inside one domain**
  (`EXCHANGE`/`SWAP`, `TxBody::Exchange`, kind 10, GD-0006;
  `crates/uvo-execution/src/lib.rs` `apply_exchange`): both legs commit together
  or the whole transition is refused (INV-06). There is still **no escrow** as a
  first-class flow, **no conditional transfer** and no dispute flow. Pure custody
  is expressible with `Lock`/`Unlock`, but a **conditional** settlement a
  counterparty can rely on is not: it needs a machine-checkable finality rule the
  counterparty verifies without trusting the operator (UVO-0012 SR-11), which
  does not exist (UVO-0015).
- **No settlement into external rails.** There is no bridge to a banking rail or
  another chain and no ISO 20022 mapping in code (UVO-0012 SR-12); ISO 20022 is
  noted only as the settlement-domain vocabulary a future profile could map to.
- **No compute market, no order book, no dispute flow.**
```

*(Rationale: credits the built local swap; separates custody from conditional
settlement; adds the previously-implicit external-rail bullet.)*

### 5.2 `governance/LEVELS.md` — level 6 detail (§6)

The summary-table row `| 6 | Interoperability Ready | **Not met** |` is **correct
and unchanged** (exit criteria = finality proofs + duplication prevention
implemented and tested + atomic exchange complete → not built).

**Current (VERIFIED, `governance/LEVELS.md`, §6):**

```markdown
**Evidence.** `spec/interoperability/settlement.md` = `partial`;
`spec/interoperability/cross-domain-finality.md` = `not built`.

**Why not met.** The replay binding to `(domain, chain, entrypoint)` **is**
implemented (the domain and chain are inside the hashed transaction body) and the
atomic *local* exchange is built (`EXCHANGE`, GD-0006), but the finality **proof**
between two independent domains is not (`docs/limitations.md`). Something
implemented is not the whole criterion.
```

**Proposed:**

```markdown
**Evidence.** `spec/interoperability/settlement.md` = `partial` (`"build":
"partial"`, `spec/registry.json`); the atomic *local* exchange is built
(`EXCHANGE`/`SWAP`, `TxBody::Exchange`, kind 10, GD-0006;
`crates/uvo-execution/src/lib.rs` `apply_exchange`), but no escrow, no conditional
transfer and no settlement into an external rail exist (`docs/limitations.md`);
`spec/interoperability/cross-domain-finality.md` = `not built`.

**Why not met.** The replay binding to `(domain, chain, entrypoint)` **is**
implemented (`Transaction::id`, `crates/uvo-transaction/src/lib.rs` — the domain,
chain and instruction are fields 1, 2 and 5 of the hashed body) and the atomic
*local* exchange is built, but the finality **proof** between two independent
domains is not, and escrow / conditional transfer are OUT because they depend on
that proof (`docs/limitations.md`). Something implemented is not the whole
criterion.
```

### 5.3 `spec/registry.json` — UVO-0012 build axis

**Verdict: `"build": "partial"` is CORRECT — no change.** (`spec/registry.json`,
UVO-0012 entry.) The document mixes built and unbuilt parts on one axis: replay
binding + local atomic exchange are built; escrow / conditional transfer /
external-rail are not. UVO-0015 stays `"build": "not built"`.

---

## 6. Commands run

```powershell
# (read-only; no build/test executed — tree may be busy with sibling agents)
rg -n "pub fn id|impl Encode for Transaction|different_domains_change_the_id" crates/uvo-transaction/src/lib.rs
rg -n "Exchange|DomainMismatch|fn apply_transfer|fn apply\(" crates/uvo-execution/src/lib.rs
rg -n "escrow|conditional|external.rail|iso20022" crates/**/*.rs
rg -n "G-S3|G-S4|G-C2" docs/status/2026-12-11-uvo-final-research/B-gaps-inventory.md
rg -n "SETTLE" spec/execution/instructions.md
```

**VERIFIED:** code paths + line numbers above; absence of escrow/conditional/rail
in `crates/**`; registry `build` values; B-gap rows.
**EXPECTED:** the three `TxId` values in settlement.md §4 (derivation-frozen, not
re-run), and that `cargo test -p uvo-execution an_exchange_swaps_two_classes_atomically`
passes (tests read, not executed).

---

## 7. Fix plan

1. Apply §5.1 to `docs/limitations.md` (add the "Atomic local exchange is built;
   escrow … are not" bullet and the "No settlement into external rails" bullet).
2. Apply §5.2 to `governance/LEVELS.md` §6 (evidence/why lines; the table row is
   unchanged).
3. Leave `spec/registry.json` UVO-0012 `"build": "partial"` as-is (correct).
4. Record the G-S3 / G-S4 / G-C2 verdicts from §4 as **OUT of the Genesis finish
   line** in the B-gaps tracker (they remain open programmes, not Genesis gates).
5. If a live proof is wanted, run
   `cargo test -p uvo-execution --test invariants an_exchange` and
   `cargo test -p uvo-transaction different_domains_change_the_id` (both exist;
   not run here).
