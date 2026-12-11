# TLA+ invariant coverage — `formal/tla/UvoTransition.tla`

- **Date:** 2026-12-11
- **File:** `formal/tla/UvoTransition.tla` (module), `formal/tla/UvoTransition.cfg` (TLC config)
- **Gate:** `node scripts/check-formal.mjs` (also the `formal` job in `.github/workflows/ci.yml`)

This is what the bounded **model** checks, and — for each of the twenty invariants
— whether the state-transition abstraction can express it. It is not a refinement
proof; see `formal/tla/README.md`.

## The gate run

```
$ node scripts/check-formal.mjs
check-formal: config lists all 13 expected invariants.
... Model checking completed. No error has been found.
12409 states generated, 1592 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 4.
Finished in 01s ...
check-formal: PASS - TLC found no error; 1592 distinct states.
```

- **Distinct states:** 1592 (**MEASURED**, one run; TLC reports 12409 generated).
- **Wall clock:** ~1 s for the whole gate (TLC alone). The gate's own timeout is 10 min;
  the run is far under the ~3 min budget.
- **Exit code:** 0.

The gate ALSO fails if the config's `INVARIANTS` list is not exactly the 13 names
`scripts/check-formal.mjs` requires (`EXPECTED_INVARIANTS`), so removing an
invariant from the config turns it red — see the mutation evidence below.

To run TLC by hand (from `formal/tla/`):

```powershell
java -XX:+UseParallelGC -cp ..\..\.copilot-tmp\tla2tools.jar tlc2.TLC -deadlock -workers 4 -config UvoTransition.cfg UvoTransition.tla
```

## Coverage of the twenty invariants

`TypeOK` (the state is well-typed) is checked too but is not an INV id.

| INV | Property | Modelled? | Where it appears in the model |
|---|---|---|---|
| INV-01 | Quantity conservation per asset class | **yes** | `Inv01Conservation` — `UnspentOf(a) = issued[a]` |
| INV-02 | No double-spend | **yes** | `Inv02NoDoubleSpend` — `consumed[i] <= 1` |
| INV-03 | Every operation authorised | **yes** | `Inv03Authorised` — `unauthorized = {}` |
| INV-04 | Issuance only by the issuer | **yes** | `Inv04IssuerOnly` — `\A p \in issuers : p[2] = IssuerOf[p[1]]` |
| INV-05 | Deterministic `F(S,T)=S'` | no | a property of the Rust `apply`, not of the modelled relation |
| INV-06 | Atomicity of local transactions | no | a property of the Rust `apply` (clone-then-commit) |
| INV-07 | Hash-linked history | no | a property of the `TxId` codec (SHA-256 of canonical body) |
| INV-08 | Revocations respected | **yes** | `Inv08TrustedDevice` — `badTrust = {}` |
| INV-09 | Delegation limits respected | **yes** | `Inv09Delegation` — `mandateSpent[k] <= MandateLimit` ∧ `overLimit = {}` |
| INV-10 | Economic domains separated | **yes** | `Inv10DomainSeparation` — `foreignTx = {}` |
| INV-11 | No negative balances | no | a property of the unsigned `Quantity` type |
| INV-12 | No reuse of finalized transactions | **yes** | `Inv12NoReplay` — `appliedCount[t] <= 1` |
| INV-13 | Locks/encumbrances respected | **yes** | `Inv13Locks` — `lockedSpent = {}` (a lock is active/absent; no expiry) |
| INV-14 | Assets of different issuers are distinct | **yes** | `Inv14AssetDistinct` — `classMixed = {}` |
| INV-15 | Binary representation compatibility | no | a property of the canonical CBOR codec |
| INV-16 | Expiry conditions respected | no | needs a clock the model does not carry |
| INV-17 | No privilege amplification | no | needs nested mandates the model reduces away |
| INV-18 | Identity continuity across recovery | **yes** | `Inv18IdentityContinuity` — `rootChanged = {}` ∧ root `= GenesisRoot` |
| INV-19 | Accounting obligations conserved | no | the entity-level restatement of INV-01 |
| INV-20 | Cross-domain migration consistency | **yes** | `Inv20CrossDomain` — `foreignObjectSpent = {}` |

**Twelve modelled** (INV-01/02/03/04/08/09/10/12/13/14/18/20). The eight not
modelled are outside a pure state-transition abstraction (implementation,
codec, type system, clock); stating them in this model would be faking it. They
are covered by `crates/uvo-execution/tests/invariants.rs` and
`crates/uvo-format/tests/properties.rs`.

## Liveness: each modelled invariant fails when its guard is removed

A predicate that can never be false pins nothing. Every modelled invariant was
mutation-checked: remove the single guard it mirrors, re-run TLC, see it report
the invariant (VERIFIED — each message below was observed), then restore the
guard byte-exact. The command for each is the hand-run TLC command above.

| Invariant | Guard removed from `UvoTransition.tla` | TLC output observed |
|---|---|---|
| `Inv13Locks` | `~ objects[i].locked` (Transfer input) | `Error: Invariant Inv13Locks is violated.` |
| `Inv10DomainSeparation` | `txDomain = MyDomain` (Transfer) | `Error: Invariant Inv10DomainSeparation is violated.` |
| `Inv09Delegation` | `WithinLimit(owner, sid, outs)` (Transfer) | `Error: Invariant Inv09Delegation is violated.` |
| `Inv18IdentityContinuity` | `newRoot = identities[identity].root` (BindIdentity) | `Error: Invariant Inv18IdentityContinuity is violated.` |
| `Inv20CrossDomain` | `objDomain = MyDomain` (Issue) **and** `objects[i].domain = MyDomain` (Transfer) | `Error: Invariant Inv20CrossDomain is violated.` |
| `Inv14AssetDistinct` | `objects[i].asset = a` (Transfer) | trips `Inv01Conservation` first — the two are coupled (a class-mixed transfer also breaks conservation in this encoding), so INV-14's independent falsification is not isolated |

The original six (INV-01/02/03/04/08/12) are ghost-checked the same way; their
guards were already present, so they are unchanged here.

## Mutation evidence for the gate itself

The gate must go red when a listed invariant is removed from the config, not only
when TLC finds a counterexample. That is what `EXPECTED_INVARIANTS` enforces.

```
$ node scripts/check-formal.mjs            # with Inv13Locks deleted from the cfg
check-formal: FAIL - the config's INVARIANTS list does not match the 13 invariants this gate requires.
  missing: Inv13Locks
MUT-EXIT=1
```

The config was restored byte-exact (SHA-256 before and after the removal
identical: `464B298382BAA01C372C9B884D095B66ECCDAF724A26C94252406B7D57C77636`),
and the gate re-run green (`PASS - ... 1592 distinct states.`, exit 0).

## A defect this round fixed: `Transfer` was dead

In the previous revision the existential was

```
outs \in UNION { [ 1 .. j -> OutputRec ] : j \in 1 .. MaxOut },
outSlots \in [ 1 .. MaxOut -> ObjectIds ]
```

with `ObjectIds = {1,2}` and `MaxOut = 2`. `outSlots` is a total function on
`1..2`, and the guard `DOMAIN outSlots = DOMAIN outs` then forces **two outputs**,
so a transfer needs three distinct slots (one input + two free outputs) — more
than the two that exist. **`Transfer` could never fire**, making INV-01/INV-02
vacuously true there. Fixed by making the output count a bound (`j \in 1..MaxOut`)
and using `MaxOut = 1` with the existing two slots, so 1-in/1-out moves are
reachable (VERIFIED: removing `~ objects[i].locked` now produces a counterexample
through a real transfer, which it did not before).

## Scope notes

- **Model, not proof.** TLC checks the predicates over the reachable states of
  the abstraction; nothing here proves the Rust refines the module.
- **Bounds chosen to stay small and live:** 2 assets, 2 identities, 1 device,
  `Amounts = {1,2}`, 2 object slots, 3 transaction ids, `MaxOut = 1`, 2 domains,
  2 roots. `MaxOut = 1` is the bound that keeps `Transfer` reachable (above).
- **Not touched this round:** `docs/invariants-status.md` (outside this task's
  file set) still says the model checks *six*; it should be updated to *twelve*
  by whoever owns it.
