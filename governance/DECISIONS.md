# Decision log

The record of every decision taken for UVO, and the decisions that are still the
owner's to make. `../GOVERNANCE.md` states the rules; `README.md` in this
directory states how a normative change is made. A **normative** change adds a
full decision record under `docs/decisions/` (which does not exist yet) and a row
here; this file is the log of decisions already taken, not the record of any one
change.

Dates are the date of the research synthesis and the build, **2026-12-07**. D1–D10
are taken from `docs/01-research-synthesis.md` §6; the rationale is the one
recorded there.

## Decisions taken

| ID | Date | Title | Decision | Rationale | Status |
|---|---|---|---|---|---|
| D1 | 2026-12-07 | Build home and crypto boundary | Build at `E:\gh\uvo`; reuse HIDE; do not fork it | Crypto is not UVO's job. | accepted |
| D2 | 2026-12-07 | Genesis scope | Genesis = a local, deterministic engine only | Prove the state model before consensus. | accepted |
| D3 | 2026-12-07 | Canonical encoding | Deterministic CBOR (RFC 8949 §4.2.1), pinned and fuzzed | Signatures need byte-exact agreement. | accepted |
| D4 | 2026-12-07 | Authority model | Every authority (human or AI) is a signed, scoped, revocable mandate | Makes "AI is not an implicit authority" mechanical. | accepted |
| D5 | 2026-12-07 | Object classes | Owned-vs-shared object classes are written before coding | It sets the whole performance and threat profile. | accepted |
| D6 | 2026-12-07 | Cross-domain safety | Cross-domain finality proofs and replay binding to `(domain, chain, entrypoint)` are P0 | Bridges are where value dies. | accepted |
| D7 | 2026-12-07 | Independence gate | At least two independent implementations before 1.0 | A single-implementation standard is not a standard. | accepted |
| D8 | 2026-12-07 | Naming | "UVO" stays provisional until legal clearance | It collides with the Kia automotive mark in Nice classes 9/36/42. | accepted |
| D9 | 2026-12-07 | No value launch | No token, no mainnet, no custody in the Genesis phase | Legal and safety. | accepted |
| D10 | 2026-12-07 | Ownership | Codwen adopts UVO as its first ecosystem, never owns it | Independence is the point. | accepted |

## Governance decisions

These record decisions about the project and the standard itself. A decision that changes what the
specification *permits* is normative and carries a record under `docs/decisions/`.

| ID | Date | Title | Decision | Rationale | Status |
|---|---|---|---|---|---|
| GD-0001 | 2026-12-07 | The decision log | This file is the record of decided questions; every normative change adds a record under `docs/decisions/` and a row here | A standard that cannot show why it changed is not auditable. | accepted |
| GD-0002 | 2026-12-07 | Monetary scope | The standard **may** define a native-asset profile and a permissionless network, so a deployment may issue a coin under it. The reference implementation in this repository still issues nothing, runs no validator set, holds nothing for anyone and deploys no network. | Owner decision, 2026-12-07, answering the open question in `docs/01-research-synthesis.md` section 7. Record: `docs/decisions/0002-native-asset-profile.md`; analysis: `docs/legal/monetary-scope-options.md`. | accepted |
| GD-0003 | 2026-12-08 | Registry status carries two axes | Each `spec/registry.json` entry carries `status` (document maturity: draft, specified, implemented) and `build` (implementation state: implemented, partial, not built, n/a) as two independent fields; the Specification-Ready level is judged on `status` alone | The old single field conflated "is the document written?" with "is the code built?", so the Specification-Ready level was unmeasurable. Record: `docs/decisions/0003-registry-status-axes.md`. | accepted |
| GD-0004 | 2026-12-08 | `BURN` and `CONSUME` become engine instructions | The two names UVO-0005 reserved as specified-not-built gain `TxBody` variants, appliers, wire discriminants 7 and 8 and frozen vectors. Both destroy value objects, so supply falls (the `B > 0` case of INV-01); BURN is authorised by the asset class's issuer (the mirror of ISSUE, and the debit side of accounting rule R5), CONSUME by the common owner of the objects (the `Consume` right of UVO-0006 §6). | The semantics were already normative in the quantity law and the accounting profile; building them moves UVO-0005's build axis from partial to implemented and leaves the engine's deny-by-default rule intact. Record: `docs/decisions/0004-burn-and-consume.md`. | accepted |
| GD-0005 | 2026-12-10 | `REDEEM` becomes an engine instruction | The name UVO-0005 reserved as specified-not-built gains a `TxBody` variant, an applier, wire discriminant 9 and frozen vectors. A redemption returns a claim to its issuer: the covered objects become `Spent`, so supply falls (the `B > 0` case of INV-01). It is authorised **jointly** by the common owner of the objects (the `Redeem` right of UVO-0006 §6) and the asset class's issuer, who honours the claim. | The `Redeem` right was already normative in the rights model (UVO-0006 §6); a redemption is a two-sided discharge of a claim, so the joint owner-and-issuer authority is the one rule that distinguishes it from BURN (issuer only) and CONSUME (owner only). It moves the instruction registry one step closer to complete. Record: `docs/decisions/0005-redeem.md`. | accepted |
| GD-0006 | 2026-12-10 | `EXCHANGE` (alias `SWAP`) becomes an engine instruction | The name UVO-0005 reserved as specified-not-built gains a `TxBody` variant, an applier, wire discriminant 10 and frozen vectors. An exchange couples **two legs** of value objects that commit together or not at all (UVO-0012 §2.1): each leg names its own inputs and outputs, and **each leg independently conserves** its own class (`I_a = B_a = 0`), so two classes cross in one atomic step and supply does not change. Every input is authorised by its owner or by a `Transfer` mandate from that owner. Because the `SWAP` name carried no semantics the registry did not already give `EXCHANGE`, **`SWAP` is an alias, not a separate instruction** — one discriminant, one applier. | An atomic swap was already normative (SR-5) and the "not built" gap was explicit; building it needs no new rejection code (a bad leg reuses `ConservationViolation`, `AssetClassMismatch`, `NoAuthority` and the lock/spent gates). **`SETTLE` is deliberately *not* made an instruction**: it is a finality-layer predicate, not an engine transition (SR-10..SR-13, UVO-0007/UVO-0015), so it stays specified-not-built. Record: `docs/decisions/0006-exchange.md`. | accepted |
| GD-0007 | 2026-12-10 | `LEASE` becomes an engine instruction | The reserved name had **no normative text**; this record writes it. A lease grants a **time-bounded right of use** over one object to a **lessee**: it gains a `TxBody` variant, an applier, wire discriminant 11 and frozen vectors, and is recorded as a lock whose **holder is the lessee**. Nothing moves and nothing is created, so supply is unchanged. It is **not** an alias of `LOCK`: `LOCK` is the owner encumbering its own object with an **optional** term and itself as holder, whereas `LEASE` names a **third party**, requires a **mandatory future** term, and therefore changes who may release it — `apply_unlock` authorises the holder, so the **lessee** may end it early and the **owner may not**. Two new codes, `LeaseExpired` (term not in the future) and `LeaseToOwner` (lessee is the owner); everything else reuses the lock/transfer codes. No new state and no state-encoding change are needed. | The naming rules of UVO-0005 §1.1 count a registry entry as one transition *with its own authorization rule*, which the release asymmetry supplies; the term is mandatory because a perpetual non-revocable right of use is a transfer in all but name. Record: `docs/decisions/0007-lease.md`. | accepted |
| GD-0008 | 2026-12-10 | `PLEDGE` becomes an engine instruction | The reserved name had **no normative text**; this record writes it. A pledge encumbers **one** object as **collateral** in favour of a **pledgee**: it gains a `TxBody` variant, an applier, wire discriminant 12 and frozen vectors, and is recorded as a lock whose holder is the pledgee with **no term at all**. Supply and ownership are unchanged. It shares LEASE's checks through `encumbrance_prelude` and differs in exactly one respect — lifetime: a **lease** has a mandatory future term and lapses, a **pledge** has none and is discharged only by the pledgee's release. The family is therefore *(holder, term)*: `LOCK` (owner, optional), `PLEDGE` (counterparty, none), `LEASE` (counterparty, mandatory) — and that pair also decides who may release it, since `apply_unlock` authorises the holder. One new code, `PledgeToOwner` (the pledgee is the owner); a body of map length 4 is malformed because the absence of a term **is** the semantics. No new state and no state-encoding change are needed. | Without the no-term rule a pledge would be indistinguishable from a lease, so UVO-0005 §1.1 would make it an alias; declaring the absence in the wire format keeps the three encumbrance instructions disjoint. Record: `docs/decisions/0008-pledge.md`. | accepted |
| GD-0009 | 2026-12-10 | `LEND` becomes an engine instruction | The reserved name had **no normative text**; this record writes it. A loan hands **one** object to a **borrower** for a term: it gains a `TxBody` variant, an applier, wire discriminant 13 and frozen vectors. It is the first instruction of the encumbrance family that **moves possession** — the borrower's `owner` field is written, so the borrower may spend the object, which a lessee or a pledgee can never do — and what the engine records instead is the **obligation** (lender, borrower, due) in a new `loans` map keyed by the object lent. That key is what makes the two new rules checkable in constant time: an object under an outstanding loan cannot be lent again (`ObjectOnLoan`), and a borrower whose loan's due date has arrived cannot borrow again (`BorrowerInDefault`). The loan is discharged when the object comes **home**: a `TRANSFER` that spends the lent object and pays the lender an amount equal to it ends the obligation; spending it to anyone else is permitted and discharges nothing, because the debt survives the object. Two further codes, `LendToOwner` and `LoanDue`. Supply is unchanged (`I = B = 0`) — the movement is an ordinary change of two balances — but unlike LEASE and PLEDGE this slice **does** change the state encoding, which gains one field (`loans`, key 11 of the state map). | UVO-0005 §1.1 counts a registry entry as one transition *with its own authorization rule*; a loan has one (the lender alone may lend, the borrower's default bars the next loan) and its own body shape, and neither LEASE nor PLEDGE can express it, because both keep the object with its owner. Building it also closes the last of the six names that §1.1 listed as reserved but unbuilt. Record: `docs/decisions/0009-lend.md`. | accepted |
| GD-0010 | 2026-12-10 | `ATTEST` becomes an engine instruction | The reserved name had **no normative text**; this record writes it. An attestation records a **signed statement** one identity publishes about another: `TxBody::Attest { attester, subject, digest }` gains wire discriminant **14** and frozen vectors, and the statement is kept in a new `attestations` map keyed by `Attestation::derive_id(attester, subject, digest)`. It is the first instruction whose subject is an **identity rather than an object** and the first that changes **nothing but its own registry** — no balance, supply, lock, loan or object is touched. The `digest` is deliberately **opaque**: the engine records that a statement was made over some 32-byte value, never what it means, so one instruction serves a document hash, a HIDE transparency record or an application payload without the engine learning a new vocabulary. Authority is the whole gate: the **attester MUST be a signer**, both identities MUST be known, and the same triple is recorded once (`AttestationExists`), which makes the registry a set whose membership is proof of the statement. One new code (`AttestationExists`) and one new state field (`attestations`, key 12 of the state map, so this slice also changes the state encoding). | UVO-0005 §1.1 counts a registry entry as one transition *with its own authorization rule and body shape*; this one has both (a signature-owned statement, a body pairing two identities with an opaque digest) and no existing instruction can express it — `LOCK`, `LEASE`, `PLEDGE` and `LEND` all name value objects, and none of them records a statement. The digest stays opaque because interpreting it would make the engine depend on a document format, which is precisely what a value-object protocol must not do. `PROVE` (presenting an attestation) stays specified-not-built and is the next slice. Record: `docs/decisions/0010-attest.md`. | accepted |

**GD-0002 does not supersede D9, and the two must be read together.** D9 governs the *artifact*
in this repository - the Genesis engine ships no token and no network - and it stands unchanged.
GD-0002 governs the *standard*: it says the specification must not forbid a native asset, so that a
future deployment can define one. Publishing the spec is not issuing an asset.

**What GD-0002 requires before any coin exists** (all of it outside this repository, none of it an
engineering default): a **MiCA classification** of the intended asset, a legal opinion on the
perimeter, and a decision recorded here. The `legal-ai-tech-regulation` review skill used in this
workspace covers the AI Act, the DSA, the EAA, the Data Act and NIS2 and does **not** cover MiCA,
which is why that classification is a human lawyer's call. Until then, nothing in this tree may
mint, deploy or custody.

## Open owner decisions

These are not an agent's call. They are recorded here so they stay visible; each
remains `open — owner` until the owner decides, at which point it moves into
"Decisions taken" (with a decision record under `docs/decisions/` when it is
normative).

| ID | Date | Title | Question | Why it is the owner's | Status |
|---|---|---|---|---|---|
| OWN-1 | 2026-12-07 | Trademark | Coexist with the Kia mark in Nice classes 9/36/42, or rename? | Legal clearance and the brand decision are the owner's. | open — owner |
| OWN-2 | 2026-12-07 | Domains | Which domains to register, and which defensive registrations? | A naming and spend decision the owner controls. | open — owner |
| OWN-4 | 2026-12-07 | Governance composition | Who composes the initial technical council or foundation, and when? | A structural decision about who holds the standard, not a technical one. | open — owner |

**OWN-3 (Token / MiCA) was answered by the owner on 2026-12-07** and moved into the *Governance
decisions* table as **GD-0002**, with the record at `docs/decisions/0002-native-asset-profile.md`.
The question as posed - "any native asset at all, and under which EU regulatory perimeter?" - was
answered: the standard permits one, and the applicable perimeter is **MiCA**, to be established by
counsel before any coin exists.

## Adding an entry

- **Taken decision:** append a row to "Decisions taken"; if it is normative, also
  add `docs/decisions/NNNN-<slug>.md` and ship the vectors it requires (see
  `README.md`).
- **Superseding a decision:** do not edit the old row's meaning — set its `status`
  to `superseded by D<n>` and add the new row.
- **An open owner decision becomes taken:** move it into "Decisions taken" with a
  date and a status of `accepted`, and note where the owner recorded it.
