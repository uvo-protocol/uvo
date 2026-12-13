# MiCA — the unit description a classification attaches to

> **This document makes no classification, grants no permission to mint, and is
> not legal advice.** It is a form: the description a unit must carry before a MiCA
> classification can be commissioned, and nothing more.

- **Prepared:** 2026-12-13
- **Decision:** `governance/DECISIONS.md` **GD-0002** (the standard may define a
  native-asset profile; the reference implementation issues nothing) and
  **GD-0016** (no monetary policy is chosen, by decision, not by omission).
- **Status:** unfilled — no unit is described, so none is classified. The fields
  below are supplied by an issuer when a unit is first contemplated.
- **Companion:** `docs/legal/mica-classification-brief.md` — the regulation's own
  decision tree with its article numbers. This document does not repeat them; it
  maps the facts to the gates the companion brief sets out.
- **Standing:** not legal advice; it settles nothing, pre-classifies nothing and
  replaces no counsel.

**It makes no classification, grants no permission to mint, offer, admit to
trading, custody or transfer anything, and is not legal advice.**

---

## Why the classification cannot start without this

MiCA classifies a **unit**, its **issuer** and its **offer** — not a codebase and
not a specification. Its definitions and duties attach to facts about a specific
thing offered by a specific person in a specific place; the article text behind
each gate is in the companion brief, `docs/legal/mica-classification-brief.md`.

The specification is **monetary-neutral**. `spec/economy/monetary-models.md`
(UVO-0011 §2.2) names no unit of account and states that it "MUST NOT ship, privilege
or reserve a 'native' asset class"; it models no price, peg, interest, yield,
collateral or oracle, and its §2.7 states that the classification of any given
unit (ART / EMT / other) "is a per-unit legal determination, not a property of
the specification". A unit is therefore classified **per unit**, and a
specification cannot be classified on its own facts.

**GD-0002** permits the *standard* to define a native-asset profile, while the
*reference implementation* in this repository issues nothing — it mints no asset,
runs no validator set, holds nothing for anyone and deploys no network.
**GD-0016** records that **no monetary policy is chosen**: the standard fixes no
supply, no issuance schedule, no burn rate and no peg, and a deployment chooses
its own.

What is missing to classify is therefore not an article or a decision tree — the
companion brief carries those — but a **description of a specific unit**. This
document is that description, as a form: the facts a classifier needs, each
mapped to the gate it feeds. The form is deliberately unfilled.

---

## The unit description (to be supplied by the issuer)

Each field is a question the issuer answers when a unit is contemplated; the form
records no value. The third column names, in words, the gate the answer feeds.
The article text behind each gate is in `docs/legal/mica-classification-brief.md`
and is not restated here.

| Field | What to state | The gate it feeds |
|---|---|---|
| What the unit represents | What does the unit represent to its holder — a right, a claim, a credit, an access right to a good or service, or nothing beyond the state entry itself? | In-scope test (is it a transferable digital representation of value or of a right?), then the financial-instrument / deposit / fund exclusions |
| Reference | Does the unit purport to maintain a stable value by referencing another value or right, a basket of such, one official currency, or nothing at all? | The reference, which decides ART vs EMT vs "other" |
| Redemption | Is there a promise that anyone will redeem the unit — on what terms, at what value, on whose request, and by whom? | Redemption promise: a defining feature of an ART and of an EMT, and absent from an "other" crypto-asset |
| Issuer | Who would issue the unit; what is its legal form; and which Member State is its home? | The issuer's legal form and home Member State, which decides the offeror and issuer duties |
| Reserve or backing | Does the unit have a reserve or backing assets; if so what are they, who custodies them, and how are they segregated from the issuer's own assets? | Reserve of assets (required for an ART) and funds safeguarding (for an EMT) |
| Interest or yield | Does the unit grant, or is it intended to grant, any interest or yield to holders? | Interest/yield prohibition: a unit that pays yield cannot be an EMT |
| Transferability and DLT | Is the unit transferable; and on which distributed ledger technology or similar technology does it run? | In-scope test (transferable, held on DLT) and the fungibility exclusion |
| Offer — how and where | Is the unit offered to the public or on a restricted basis; in which Member States; and by what means? | Whether it is offered to the public in the Union |
| Admission to trading | Is admission to trading on a trading platform sought? | Admission to trading, and whether it removes an offer exemption |
| Holders' rights | What rights does a holder have — redemption, a claim on the issuer, voting, information, none? | What the unit is (right / claim) — the ART / EMT / "other" determinacy |
| Service and provider | Will any crypto-asset service (custody, exchange, trading platform, transfer, advice or other) be provided for the unit, and by whom? | The service-provider perimeter, the transfer-money-laundering duties and the financial-instrument exclusion |

---

## The gates, as questions

The classifier answers these first, in order; each points to
`docs/legal/mica-classification-brief.md` for the article text.

1. **Is the unit within MiCA's scope at all** — is it a transferable digital
   representation of value, and is it fungible? (The companion brief's scope
   gate and its non-fungibility exclusion.)
2. **Is it excluded** as a financial instrument, a deposit, a fund, or a
   pension/insurance product, which would place it in another regime outside
   MiCA? (The companion brief's exclusions.)
3. **What is it** — does it purport to maintain a stable value by reference, and
   if so to one official currency (an EMT), to another value or right or a
   basket (an ART), or to nothing (an "other" crypto-asset)? (The companion
   brief's ART and EMT definitions and its default Title II route.)
4. **Is it offered to the public in the Union**, or admitted to trading in the
   Union, and does an exemption apply? (The companion brief's offer and
   admission-to-trading branch.)
5. **Will any crypto-asset service be provided for it** — custody, exchange, a
   trading platform, transfer or other — and by whom? (The companion brief's
   service-provider perimeter.)

---

## What counsel returns

For each described unit, counsel returns:

- **One classification** — outside MiCA (and, if so, into which regime), an
  asset-referenced token, an e-money token, or another crypto-asset — stated per
  unit, never for the specification.
- **The obligations the classification triggers**: any authorisation the issuer
  or offeror needs and its legal form, any reserve or funds-safeguarding duty,
  any redemption duty and its terms, whether interest may be granted, and the
  market-abuse and organisational duties that apply.
- **Whether a white paper is due**, and **to whom it is notified** — the
  competent authority of the home Member State — together with the publication
  and marketing duties.
- **Any transfer-of-funds implication** under the Transfer of Funds Regulation
  (Regulation (EU) 2023/1113) where a transfer service is provided, and who the
  obliged entities are.

The article text that fixes each of these duties is in
`docs/legal/mica-classification-brief.md`.

---

## What this document does not do

- It **describes no unit, classifies nothing and names no issuer**. Every field
  in the description table is a question, not an answer.
- It **grants no permission** to mint, issue, offer to the public, admit to
  trading, custody, transfer or otherwise move value.
- It confirms that **nothing in this repository may mint, deploy or custody** —
  not on the strength of this document, of the companion brief, or of GD-0002.
- It makes **no statement** that any unit is, or is not, inside MiCA.

---

## Ground rules

- **Not legal advice.** This is a form and a request package; the classification
  is made by counsel.
- **The classification is per unit** and cannot be settled on the specification
  alone (UVO-0011 §2.7). The specification is monetary-neutral and carries none
  of the factual ingredients a classification turns on; those appear only if and
  when a deployment adds them.
- **GD-0002's preconditions stand unmet**: a MiCA classification by counsel, a
  legal opinion on the perimeter (including the Transfer of Funds Regulation for
  any transfer service), and a decision recorded in `governance/DECISIONS.md`
  naming the perimeter and the issuer. None is engineering, and none has been
  satisfied.
- **No article numbers are quoted here.** They are in
  `docs/legal/mica-classification-brief.md`, and a gate that cannot be tied to a
  quoted article is described in words rather than given a number this document
  does not hold.
