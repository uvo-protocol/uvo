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
| D8 | 2026-12-07 | Naming | "UVO" stays provisional until legal clearance | It collides with the Kia automotive mark in Nice classes 9/36/42. *(The collision was NOT confirmed by the public-register reading of 2026-12-11 - no Kia "UVO" in classes 9/36/42 was found, and classes 9/42 are crowded with `...UVO...` marks. The decision stands; only its recorded ground is unverified. See the note under the governance tables.)* | accepted |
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
| GD-0011 | 2026-12-10 | `PROVE` becomes an engine instruction | The reserved name had **no normative text**; this record writes it. A proof **presents** an attestation that is already recorded: `TxBody::Prove { attestation }` gains wire discriminant **15**, the shortest body of the registry (map length 2), and frozen vectors. It is the only instruction with **no effect at all** — it writes no registry, moves no value, spends nothing and returns no next state; what it produces is the signed presentation itself, which is what a verifier reads. Its two gates are read-only: the named attestation MUST be recorded (`AttestationNotFound`), and a signer MUST be the attester **named by that record** (`NoAuthority`) — read from the registry, never from the body, so a transaction cannot present someone else's statement as its own, and the attestation's *subject* has no role. Because nothing is recorded, the same attestation may be presented repeatedly, which is exactly the asymmetry with ATTEST that makes the pair worth having: ATTEST is the one act that **writes**, PROVE is the many acts that **cite**. One new code (`AttestationNotFound`); **no new state field**, since a proof records nothing. | UVO-0005 §1.1 counts a registry entry as one transition with its own authorization rule and body shape; a proof has both (authority over a record rather than over a statement being created; a body that names one record and no parties) and no existing instruction can express it — `ATTEST` would refuse a second identical triple, and `TRANSFER`/`LOCK` and friends move or freeze value. It also completes the reserved vocabulary: **`SETTLE` alone remains specified-not-built**, and it is deliberately *not* an engine transition (GD-0006). Record: `docs/decisions/0011-prove.md`. | accepted |

### Governance decisions taken on 2026-12-11 — the programme rows

Contiguous with the table above: `GD-0012`..`GD-0016`. They close the five programme rows
(WP-2, WP-7, WP-8, WP-9, WP-10) as **recorded decisions with named conditions**, which is what
makes each one closable rather than merely open. `docs/status/2026-12-11-uvo-final-build/WP-programmes.md`
is the index: one row per programme, its decision, what is built, the condition that closes it and
who holds that condition.

| ID | Date | Title | Decision | Rationale | Status |
|---|---|---|---|---|---|
| GD-0012 | 2026-12-11 | The networked prototype is `crates/uvo-net`, and it deploys nothing | A loopback-only, in-process prototype of **one** multi-writer ordering round exists as `crates/uvo-net`: a fixed leader proposes a batch, every node applies it with `uvo_execution::apply` and publishes its `State::commitment`, a round commits when a quorum of `2f+1` of `3f+1` signs the same commitment, a silent leader is replaced after N logical ticks, and an **equivocating** leader is *detected* as a split view — agreement is never reported for that round. It binds no socket outside its own tests, runs no public validator set, is never deployed, and `uvo-execution::apply` stays the only transition function. The five questions UVO-0007 §3 asks of any concurrent-writer profile are answered **for the prototype only** (fixed in-process membership; leader-proposed ordering; view change on silence; `f = floor((n-1)/3)`; the agreement value is the state commitment). **No consensus protocol is committed to.** | D2 fixed Genesis as local and single-writer so the state model is proven first, and GD-0002 keeps *this repository* from deploying a network; a prototype confined to loopback answers "can two writers be made to agree on a commitment, and is equivocation catchable" without contradicting either. UVO-0007 §4 obliges any future consensus claim to name one protocol **and** its safety proof, so none is named here. Record: `docs/decisions/0012-network-prototype.md`. | accepted |
| GD-0013 | 2026-12-11 | Escrow and conditional settlement are a protocol, not an instruction | Escrow with a conditional release exists as `crates/uvo-escrow`, composing instructions the engine already has: `BindIdentity` binds a deterministically derived escrow identity, `Delegate` gives it a bounded transfer mandate, **`PLEDGE` is the hold** (`TxBody::Lock` cannot hold for a third party — `apply_lock` records the object's *owner* as the holder), and `Unlock` + `Transfer` release to the payee or refund the payer. **No new `TxBody` variant, wire discriminant or state field.** States are `Open → Released | Refunded | Expired`: the arbiter may release or refund before the deadline, after it only the payee may claim, a closed escrow can never reopen, and neither party may spend the held object. SR-14..SR-20 were added to UVO-0012. **Cross-domain escrow stays OUT** — it needs the per-domain finality proof of SR-11, which does not exist. | GD-0006 recorded `SETTLE` as a finality-layer predicate and left "a conditional settlement a counterparty can rely on" as a named gap; inside one domain the local single-writer finality of UVO-0007 §2 (now atomic, commitment-verified and exclusively claimed) *is* the machine-checkable rule the counterparty verifies, so the gap closes there and only there. A 17th engine instruction was rejected: the engine would have to evaluate a *condition*, i.e. depend on a document format — the reason GD-0010 kept the attested digest opaque. Record: `docs/decisions/0013-escrow-and-conditional-settlement.md`. | accepted |
| GD-0014 | 2026-12-11 | The security programme: its three conditions, and what it does not claim | Three conditions, each **outside this repository**: (1) a third-party **cryptographic audit**, with the scope named — the hybrid Ed25519 + ML-DSA-65 signature combiner, the canonical CBOR codec, the mandate evaluator and the store; (2) **hardware key protection**, a key held by a device rather than a software seed; (3) an **operated key-transparency log** with a co-signing witness. **The audit is not commissioned and this record claims none.** What closed in-repo on 2026-12-11 is the durability half: `uvo-storage` replaces the state atomically, refuses a store whose commitment does not match, takes an exclusive single-writer claim and releases it on drop, and `break_lock` reclaims a stale lock while refusing a live holder. No invariant is marked *proven*: the TLA+ model now checks **twelve** of the twenty over a bounded abstraction. | The row is a programme with an owner (the owner) and external dependencies (an auditor, a secure element, an operator); recording the conditions is what makes it closable, and level 7 of `governance/LEVELS.md` is not met by a model. Two facts are stated rather than hidden: the model's `Transfer` action had been **dead** (its bounds forced two outputs where the encoding allowed one, so INV-01 and INV-02 were vacuous there) and was fixed; and INV-14's guard removal trips INV-01 first, so INV-14's independent falsification is not isolated. Record: `docs/decisions/0014-security-programme.md`. | accepted |
| GD-0015 | 2026-12-11 | The name stays provisional, and the site address is `uvo.apps.codwen.com` | D8 stands: "UVO" remains provisional. The documentation site address `https://uvo.apps.codwen.com` is configured in the site build **and is live since 2026-12-11**: the `codwen.com` zone (Cloudflare nameservers) carries one record for the host — `CNAME uvo.apps → uvo-8v0.pages.dev`, proxied — the origin is a Cloudflare Pages project named `uvo` holding the static build, and the address answers `200` over HTTPS with `301` from `http://` (the DNS answer was measured on both authoritative nameservers, on `1.1.1.1`, on `8.8.8.8` and on the local resolver). No credential on this machine can write that zone — the Brivio OAuth session has no `dns:read`/`dns:write` and the `wrangler` Cloudflare session has only `zone:read` and expired 2026-11-11, both measured 2026-12-11 — so the record was created in the owner's own dashboard session rather than by the agent. **The premise of OWN-1 could not be verified**: a reading of the public registers found **no Kia "UVO" mark in Nice classes 9/36/42** — the only exact `UVO` mark EUIPO returns is W01808367, class 34, **removed from the register**, held by VERANO IP, LLC; classes 9 and 42 are crowded with `…UVO…` marks (MuVo, NUVOLO, RUVOLUM, KUVO) and class 36 showed none; USPTO and WIPO were unreachable to a non-browser client and are recorded UNVERIFIED. OWN-1 therefore stays **open**, restated with this evidence instead of closed. | The address is a fact, and a reversible one — publishing it does not clear the name, which is why OWN-1 stays open. The collision was a 2026-12-07 research note, not a register reading, and restating it as established is exactly what a decision log must not do; the crowded-class risk is real and belongs to counsel, whose question is recorded with the evidence. Record: `docs/decisions/0015-name-stays-provisional-and-the-site-address.md`. | accepted |
| GD-0016 | 2026-12-11 | No monetary policy is chosen, deliberately | UVO-0011's policy axis stays **unchosen by decision, not by omission**: the standard fixes no supply, no issuance schedule, no burn rate and no peg, and a deployment chooses its own. GD-0002 already fixed the perimeter (MiCA) and the precondition (a classification by counsel before any coin exists); `docs/legal/mica-classification-brief.md` now carries the regulation's own article numbers for that conversation. `spec/registry.json` keeps UVO-0011 at `status: specified` with `build: not built`, which is the complete and honest state of a document whose subject is deliberately absent. | Level 8 of `governance/LEVELS.md` is *not met*, and choosing a policy to make it reachable would invert its own criterion ("chosen with counsel"). The tier list in `spec/economy/monetary-models.md` stays a menu, not a default, so no reader can mistake one tier for the project's choice. Record: `docs/decisions/0016-monetary-policy-deliberately-unchosen.md`. | accepted |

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

**The MiCA conversation now has its evidence.** `docs/legal/mica-classification-brief.md`
(2026-12-11) lays out the regulation's own decision tree with its article numbers — Art 3(1)(6) and
3(1)(7) for the ART and EMT definitions, Title II Art 4 for the white-paper duty on "other
crypto-assets", Art 16/36/39 for an ART issuer and Art 48 for an EMT issuer — and lists the
questions a classifier must answer per unit. It makes **no** classification and grants **no**
permission to mint. The regulation's text was retrieved from the EU Publications Office Cellar
(CELEX 32023R1114); EUR-Lex itself serves an AWS WAF challenge to a non-browser client, which is why
the earlier note could not quote an article number.

**D8's collision premise is UNVERIFIED, and D8 is not edited.** D8 (2026-12-07) recorded that "UVO"
collides with the Kia automotive mark in Nice classes 9/36/42. A reading of the public registers on
2026-12-11 (`docs/legal/trademark-search-OWN-1.md`) **could not confirm or refute that**: EUIPO
returns no Kia "UVO" mark in classes 9/36/42, the only exact `UVO` mark it holds is class 34 and
removed from the register, and USPTO and WIPO were unreachable to a non-browser client. The
decision D8 took — the name stays provisional until legal clearance — is unchanged and GD-0015
re-affirms it; what changes is that the *reason* quoted for it is a research note, not a register
reading. OWN-1 stays open with the new evidence, and the guard stands: no public renaming and no
clearance claim until counsel answers.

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
| OWN-5 | 2026-12-13 | The cryptographic audit and the hardware key | Commission the third-party cryptographic audit (the scope is `docs/audit-scope.md`), and choose the platform whose secure element holds a signing key? | A spend and procurement decision with an engagement to sign, and a platform choice that outlives one slice. The scope is written so it can be priced; the hardware-key criteria are written so "met" is checkable. Decision input — the platform candidates, the single decisive question per class, and the hybrid-signature constraint that shapes the choice: `docs/status/2026-12-13-own-5-and-own-6-decision-input.md`. | open — owner |
| OWN-6 | 2026-12-13 | The key-transparency log | Who operates the key-transparency log with a co-signing witness, on what infrastructure, under what availability claim? | Running a log and a witness is an operated service, not a code change: an operator with an availability claim is the missing party (`docs/audit-scope.md` § *Condition (3)*). Decision input: `docs/status/2026-12-13-own-5-and-own-6-decision-input.md`. | open — owner |

**Re-checked 2026-12-11 (the programme round).** The three rows above are still open and now each
has a named condition, so a reader can see what would close it rather than only that it is open:

- **OWN-1 (trademark)** — the public-register evidence is in
  `docs/legal/trademark-search-OWN-1.md`. What closes it: counsel's clearance opinion (or a rename)
  for Nice classes 9/36/42, given that classes 9 and 42 are crowded with `…UVO…` marks and the
  Kia-collision premise could not be confirmed. Record of the state: **GD-0015**.
  The brief to hand counsel is `docs/legal/counsel-brief-OWN-1.md`: the ask, the scope of search
  required (including the registers the 2026-12-11 reading could not reach), the evidence in hand,
  and what a usable opinion must contain.
- **OWN-2 (domains)** — `uvo.apps.codwen.com` is configured in the site build (GD-0015) **and, since
  2026-12-11, serves the site**: the zone carries a proxied `CNAME uvo.apps → uvo-8v0.pages.dev`
  whose origin is a Cloudflare Pages project, and the address answers `200` over HTTPS. The record
  needed no credential from this machine (the Brivio OAuth session has no `dns:*` scope and the
  `wrangler` Cloudflare session has only `zone:read` and expired 2026-11-11; measured 2026-12-11),
  so it was created in the owner's own dashboard session. What remains open on OWN-2 is the
  **defensive-registration spend** — which further names to register and in which TLDs.
- **OWN-4 (governance composition)** — unchanged, and it is the gate on `governance/LEVELS.md`
  level 9 together with OWN-1.

**Prepared for the third parties, 2026-12-13.** Each external condition now has the artifact the
third party works from, so it is commissionable rather than only named:
`docs/legal/counsel-brief-OWN-1.md` (the trademark clearance, closing OWN-1);
`docs/audit-scope.md` (the cryptographic audit scope, plus the acceptance criteria for hardware key
protection and for an operated transparency log with a witness); and
`docs/legal/mica-unit-description.md` (the per-unit description a MiCA classification attaches to,
with the regulation's article text staying in `docs/legal/mica-classification-brief.md`). These are
**inputs, not outcomes**: no clearance is held, no audit is commissioned and no classification is
made. The two engagements they prepare are recorded as **OWN-5** (commission the audit; choose the
hardware-key platform) and **OWN-6** (operate the log).

The five programme rows (WP-2, WP-7, WP-8, WP-9, WP-10) are **closed as recorded decisions**
(GD-0012..GD-0016) whose conditions are listed in
`docs/status/2026-12-11-uvo-final-build/WP-programmes.md`; closing a condition is a new round's work
and, where the condition is legal or financial, not an agent's.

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
