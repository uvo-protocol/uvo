# MiCA classification brief — prepared for counsel

> **This is a research brief prepared for a lawyer. It is not legal advice.**
> It makes **no** classification of any asset, it grants **no** permission to
> mint, issue, offer, admit to trading, custody or transfer anything, and it does
> not replace counsel. It exists to prepare the classification that
> `governance/DECISIONS.md` **GD-0002** requires before any coin exists.

- **Prepared:** 2026-12-11
- **Subject:** the classification under Regulation (EU) 2023/1114 (the *Markets in
  Crypto-Assets Regulation*, "MiCA") of any unit built on the UVO standard.
- **Why now:** `governance/DECISIONS.md` GD-0002 permits the *standard* to define a
  native-asset profile (so a deployment may issue a coin), while the *reference
  implementation* in this repository issues nothing. GD-0002 requires, before any
  coin exists: (1) a **MiCA classification** by counsel; (2) a legal opinion on the
  perimeter (and the Transfer of Funds Regulation, Regulation (EU) 2023/1113, for
  any transfer service); (3) a decision recorded in `governance/DECISIONS.md`.
  Record: `docs/decisions/0002-native-asset-profile.md`. Analysis:
  `docs/legal/monetary-scope-options.md`.
- **Standing of the sources:** the MiCA article numbers and quotations below were
  read directly from the Official Journal text (OJ L 150, 9.6.2023) retrieved on
  2026-12-11. See §6 for the exact source and how it was reached. EUR-Lex itself
  was unreachable from this environment (AWS WAF JavaScript challenge, HTTP 202 —
  see §6); this is stated as a fact, not hidden.

---

## 1. The artifact — facts that matter to a classification

These are statements about *this repository* and *what the standard permits*;
each carries a pointer to where it is recorded. The lawyer needs them because
MiCA classifies a *unit*, its *issuer* and its *offer*, not a codebase.

1. **The standard permits a native-asset profile; it does not require one.**
   `spec/economy/monetary-models.md` (UVO-0011) is *monetary-neutral*: it names no
   unit of account and "MUST NOT ship, privilege or reserve a 'native' asset
   class" (UVO-0011 §2.2). A deployment *may* issue a coin; the specification
   neither privileges nor forbids one (UVO-0011 §2.1, §2.7). Recorded decision:
   GD-0002 (`governance/DECISIONS.md`).

2. **The reference implementation issues nothing and deploys no network.**
   It "issues no asset, mints nothing, runs no validator set, holds nothing for
   anyone and deploys no network" (GD-0002; `docs/decisions/0002-native-asset-profile.md`).
   `docs/limitations.md` (§ *Consensus, network, settlement*; § *Legal and
   naming*) records the same as a fact, not a feature. `apps/uvo-node` is a local,
   unauthenticated loopback HTTP wrapper over the CLI, "not a network node".

3. **A unit built on the standard is classified per unit.** UVO-0011 §2.7 states
   that the classification of any given unit (ART / EMT / other) "is a per-unit
   legal determination, not a property of the specification", and that the
   standard "MUST NOT pre-classify" nor claim that "because UVO is a spec,
   anything on it is outside MiCA".

4. **There is no peg, no reserve, no backing asset and no issuer defined.**
   UVO-0011 §2.2: UVO "MUST NOT model a price, peg, interest rate, yield,
   collateral, liquidation, or FX, and MUST NOT consult an oracle". An
   `AssetClass` is `{ id, symbol, decimals, issuer, domain }`; `issuer` is
   `Option<EntityId>`, and `None` means an *issuerless* class whose supply is
   permanently zero (UVO-0011 §1, §2.3). Nothing in the engine references an
   official currency, a reserve or a stabilisation mechanism.

**Consequence to put to the lawyer.** The engineering artifacts described above
carry *none* of the factual ingredients MiCA's definitions turn on (no reference
to a currency or other value, no reserve, no redemption promise, no issuer
identified). Those ingredients appear only if and when a *deployment* adds them.
The classification therefore attaches to a *specific, described future unit* —
its reference, its redemption, its issuer, its offer — and cannot be settled on
the specification alone.

---

## 2. The MiCA decision tree, in the regulation's own terms

MiCA runs a sequence of definitional gates and then four regimes. The article
numbers and short quotations below are from the OJ text read on 2026-12-11
(sources in §6). For each branch, the questions a classifier must answer about a
**UVO unit** are listed beneath it.

### Gate 0 — Is the unit within MiCA's scope at all?

- **Article 2(1):** the Regulation "applies to natural and legal persons and
  certain other undertakings that are engaged in the issuance, offer to the
  public and admission to trading of crypto-assets or that provide services
  related to crypto-assets **in the Union**."
- **Article 2(3):** it does **not** apply to crypto-assets "that are unique and
  not fungible with other crypto-assets."
- **Article 2(4):** it does **not** apply to crypto-assets that qualify as, among
  others, **financial instruments** (point (a)), **deposits** (b), **funds**,
  "except if they qualify as e-money tokens" (c), and several pension/insurance
  products (d)–(j).
- **Article 3(1)(5):** "`crypto-asset` means a digital representation of a value
  or of a right that is able to be transferred and stored electronically using
  distributed ledger technology or similar technology."

**Questions for a UVO unit:**
- Is the unit **fungible** (so Art 2(3) does not exclude it)?
- Is it a **financial instrument** under Art 2(4)(a) / MiFID II? (Art 2(5) tasks
  ESMA with guidelines on this; see §6.)
- Is it a deposit, fund, or an insurance/pension product (Art 2(4)(b)–(j)),
  which would push it outside MiCA into another regime?
- Is it "issued, offered or admitted to trading **in the Union**" (Art 2(1)) —
  i.e. what is the *place of the offer*, and the issuer's home Member State
  (Art 3(1)(33))?

### Branch A — Title II: crypto-assets other than ART or EMT (Articles 4–15)

This is the **default** regime once a unit is a crypto-asset and is neither an ART
nor an EMT. Title II is headed "CRYPTO-ASSETS OTHER THAN ASSET-REFERENCED TOKENS
OR E-MONEY TOKENS" and its first article is **Article 4** ("Offers to the public
of crypto-assets other than asset-referenced tokens or e-money tokens").

- **Article 4(1):** a person "shall not make an offer to the public" of such a
  crypto-asset in the Union unless it (inter alia) **is a legal person**, has
  **drawn up a crypto-asset white paper** (Art 6), has **notified** it (Art 8),
  has **published** it (Art 9), has drafted/published **marketing communications**
  (Art 7), and complies with the **Article 14** offeror obligations.
- **Article 3(1)(12):** "`offer to the public`" is "a communication to persons in
  any form, and by any means, presenting sufficient information on the terms of
  the offer and the crypto-assets to be offered so as to enable prospective
  holders to decide whether to purchase".
- **Article 4(2) exemptions:** e.g. an offer to **fewer than 150** persons per
  Member State; total consideration **≤ EUR 1 000 000 over 12 months**; an offer
  **solely to qualified investors**.
- **Article 4(3) exemptions:** a crypto-asset **offered for free**; one
  **automatically created as a reward** for maintaining the ledger; a **utility
  token** "providing access to a good or service that exists or is in operation";
  use only within a **limited network** of merchants.
- **Article 5:** the parallel rule for **admission to trading** on a trading
  platform.
- **Article 8(4):** the notification must be accompanied by "an explanation of why
  the crypto-asset ... should not be considered to be" an *excluded* asset, an
  **e-money token**, or an **asset-referenced token** — i.e. the offeror itself
  must justify the Title II route.
- **Article 13:** retail holders have a **14-calendar-day right of withdrawal**.
- **Article 15:** liability for information in the white paper.

**Questions for a UVO unit:**
- Is the unit **offered to the public** (Art 3(1)(12)) or **admitted to trading**
  (Art 5)? Or is it distributed in a way that is neither?
- Does an **exemption** in Art 4(2) or Art 4(3) apply (size, qualified investors,
  free, reward, live utility, limited network)? (Note: Art 4(4) removes the
  exemptions if admission to trading is sought.)
- Can a **white paper** meeting Art 6 (and the Art 8(4) negative explanation) be
  produced — and by whom (is there an identifiable **offeror**, Art 3(1)(13))?
- Does the **14-day withdrawal** (Art 13) fit the intended product?

### Branch B — Title III: asset-referenced tokens (Articles 16–47)

Title III is headed "ASSET-REFERENCED TOKENS"; its first article is **Article 16**
("Authorisation"). **Article 3(1)(6):** "`asset-referenced token` means a type of
crypto-asset that is not an electronic money token and that **purports to maintain
a stable value by referencing another value or right or a combination thereof,
including one or more official currencies**."

- **Article 16(1):** a person shall not offer/admit an ART unless it **is the
  issuer** and is (a) an authorised legal person/undertaking established in the
  Union (authorisation under Art 21), or (b) a credit institution complying with
  Art 17.
- **Article 16(2) exemptions:** average outstanding value **≤ EUR 5 000 000** over
  12 months (and not linked to a network of exempt issuers); or an offer **only to
  qualified investors** — but a white paper (Art 19) is still required and notified.
- **Article 19:** the ART **white paper** (Annex II), which must include
  information on the **reserve of assets** (Art 19(1)(g)).
- **Article 36(1):** issuers "shall constitute and at all times maintain a
  **reserve of assets**", legally and operationally segregated, sized so its value
  "shall be at least equal to the aggregate value of the claims" (Art 36(7)).
- **Article 36(8):** a documented **stabilisation mechanism** policy.
- **Article 36(9):** an **independent audit** of the reserve **every six months**.
- **Article 39(1):** holders "shall have a **right of redemption at all times**
  against the issuers".
- **Article 40:** issuers **shall not grant interest**.
- **Article 43:** criteria for a **significant** ART (e.g. "the number of holders
  ... is larger than 10 million", Art 43(1)(a)), which shifts supervision to the EBA.

**Questions for a UVO unit:**
- Does the unit **purport to maintain a stable value by referencing** another
  value/right (or a basket/official currency)? If **yes**, it is an ART and Art 16
  authorisation is required (unless an Art 16(2) exemption applies).
- **What is referenced** ("another value or right or a combination"), and is that
  reference a *promise* or merely a label? (This is the core ART question.)
- Is there a **reserve of assets** (Art 36), and can the issuer **redeem at all
  times** (Art 39) and bear six-monthly **audits** (Art 36(9))?
- Who is the **issuer** (Art 3(1)(10)), and is it an EU-established legal person
  able to obtain Art 21 authorisation?
- Will the token be **significant** (Art 43)?

### Branch C — Title IV: e-money tokens (Articles 48–58)

Title IV is headed "E-MONEY TOKENS"; its first article is **Article 48**
("Requirements for the offer to the public or admission to trading of e-money
tokens"). **Article 3(1)(7):** "`electronic money token` or `e-money token` means
a type of crypto-asset that **purports to maintain a stable value by referencing
the value of one official currency**."

- **Article 48(1):** a person shall not offer/admit an EMT unless it **is the
  issuer** and (a) **is authorised as a credit institution or as an electronic
  money institution**, and (b) has notified and published a white paper (Art 51).
- **Article 48(2):** "E-money tokens shall be **deemed to be electronic money**."
- **Article 48(3):** Titles II and III of the E-Money Directive (2009/110/EC)
  apply unless this Title states otherwise.
- **Article 49(2)–(4):** holders have a **claim** against the issuer; tokens are
  issued **at par value and on receipt of funds**; on request the issuer
  "shall **redeem it, at any time and at par value**, by paying in funds".
- **Article 49(6):** redemption is **without a fee**.
- **Article 50:** issuers and CASPs **shall not grant interest**.
- **Article 51:** the EMT **white paper** (Annex III); Art 51(11) — at least
  **20 working days** notification.
- **Article 54:** funds received "shall" be safeguarded and at least **30 %**
  deposited in separate accounts.
- **Article 56:** criteria for a **significant** EMT (uses the Art 43(1) criteria).

**Questions for a UVO unit:**
- Does the unit **purport to maintain a stable value by referencing the value of
  one official currency**? If **yes**, it is an EMT and Art 48(1)(a) requires a
  **credit-institution or e-money-institution** issuer.
- If the unit is not issued by such an institution, is the plan to partner with
  one, or does the asset fall outside EMT?
- Would the token be **redeemable at par** (Art 49(4)) and **interest-free**
  (Art 50)? (A token that pays yield cannot be an EMT.)

### Branch D — Title V: the crypto-asset service-provider (CASP) perimeter (Articles 59–…)

Title V is headed "AUTHORISATION AND OPERATING CONDITIONS FOR CRYPTO-ASSET
SERVICE PROVIDERS"; **Article 59(1):** "A person shall not provide crypto-asset
services, within the Union, unless that person is" authorised as a CASP under
Art 63, or is a listed financial entity under Art 60.

- **Article 3(1)(15):** "`crypto-asset service provider` means a legal person or
  other undertaking **whose occupation or business is the provision of one or more
  crypto-asset services** to clients on a professional basis".
- **Article 3(1)(16):** the **crypto-asset services** are defined exhaustively:
  (a) custody and administration on behalf of clients; (b) operation of a trading
  platform; (c) exchange of crypto-assets for funds; (d) exchange for other
  crypto-assets; (e) execution of orders; (f) placing of crypto-assets;
  (g) reception and transmission of orders; (h) advice; (i) portfolio management;
  (j) **transfer services** on behalf of clients.

**Questions for a UVO unit:**
- Will **any** person provide a service in the Art 3(1)(16) list — in particular
  **custody**, a **trading platform**, **exchange**, or **transfer services** — in
  the Union? If yes, that provider needs **CASP authorisation** (Art 59), and any
  **transfer service** also engages the **Transfer of Funds Regulation**
  (Regulation (EU) 2023/1113) — outside MiCA and named in GD-0002 as part of the
  required legal opinion.
- Does the design of the "offer" itself amount to **placing** (Art 3(1)(16)(f))?

---

## 3. The classification mechanism inside the EU

Two points of procedure, both read from the regulators' own pages on 2026-12-11:

- **The EBA can opine on a classification.** The EBA states that it "can be
  requested by NCAs to issue **Opinions on the regulatory classification of
  crypto-assets** under MiCA" (EBA, *Asset-referenced and e-money tokens (MiCA)*,
  §"Opinions on the classification of crypto-assets"; URL in §6). A national
  competent authority may therefore route a hard classification to the EBA.
- **Publication in the white-paper register is not an approval.** ESMA's Interim
  MiCA Register states that the white papers it lists "have **not been reviewed or
  approved** by any competent authority in any Member State of the European Union.
  The offeror and/or issuer of the crypto-asset is solely responsible for the
  content of each crypto-asset white paper." (ESMA, *Markets in Crypto-Assets
  Regulation (MiCA)*; URL in §6.)

---

## 4. What is missing to classify — questions to the lawyer

Each question is stated with **why it changes the answer**. These are the
questions counsel must resolve before any unit is described precisely enough to
classify.

1. **In which jurisdiction(s) will the unit be offered or admitted to trading?**
   *Why it changes the answer:* MiCA applies to offers/services "in the Union"
   (Art 2(1)); the **home Member State** (Art 3(1)(33)) determines which national
   competent authority is competent, and a place of offer outside the Union may
   fall outside MiCA's offer rules (though not necessarily its service rules).

2. **Is the unit intended to be redeemable, by whom, at what value and when?**
   *Why it changes the answer:* a **permanent right of redemption** (Art 39(1))
   is a defining feature of an **ART**; redemption **at par on request**
   (Art 49(4)) is a feature of an **EMT**; and neither is a requirement of a
   Title II "other" crypto-asset (Art 4–15 has no redemption duty).

3. **What, if anything, does the unit's value purport to reference — one official
   currency, several values/rights, or nothing?**
   *Why it changes the answer:* the definitions turn on this alone. One official
   currency → **EMT** (Art 3(1)(7), Title IV). Another value/right/basket and a
   stable-value purpose → **ART** (Art 3(1)(6), Title III). No reference →
   **Title II "other" crypto-asset** (Art 4–15).

4. **Who is the issuer, what is its legal form, and where is it established?**
   *Why it changes the answer:* an **EMT** issuer must be a **credit institution
   or electronic money institution** (Art 48(1)(a)); an **ART** issuer must be an
   **EU-established legal person** obtainable authorised under Art 16(1)/Art 21.
   An **issuerless** unit (which UVO permits, UVO-0011 §2.3) cannot satisfy these
   and cannot be an ART or EMT.

5. **Is the unit backed by, or does it hold, a reserve of assets — and if so,
   what and where?**
   *Why it changes the answer:* an **ART** must "at all times maintain a reserve
   of assets" (Art 36(1)), audited every six months (Art 36(9)); an **EMT** must
   safeguard funds and deposit at least 30 % separately (Art 54). No reserve → the
   unit is at most a Title II "other" crypto-asset.

6. **How will the unit be marketed, to whom, and will any admission to trading be
   sought?** *Why it changes the answer:* whether there is an **offer to the
   public** (Art 3(1)(12)) or **admission to trading** (Art 5) decides Title II
   applicability and the exemptions (Art 4(2)–(3)); seeking admission also
   **removes** the Art 4(3) exemptions (Art 4(4)).

7. **Will anyone provide custody, exchange, a trading platform, advice, portfolio
   management or transfer services for the unit?** *Why it changes the answer:*
   each is a **crypto-asset service** (Art 3(1)(16)) requiring **CASP
   authorisation** (Art 59), and any **transfer service** also engages the
   **Transfer of Funds Regulation** (Regulation (EU) 2023/1113).

8. **Is the unit unique and non-fungible, or does it qualify as a financial
   instrument, deposit, fund or pension/insurance product?** *Why it changes the
   answer:* Art 2(3) and Art 2(4) can take the unit **outside MiCA altogether**
   (into, e.g., MiFID II, where relevant).

---

## 5. Sources (URL and fetch date)

All fetched **2026-12-11** (Europe/Bucharest).

| # | Source | URL | Fetch status |
|---|---|---|---|
| 1 | **Regulation (EU) 2023/1114 (MiCA)**, OJ L 150, 9.6.2023 (CELEX `32023R1114`) — the article text and quotations in §2 | Canonical: `https://eur-lex.europa.eu/eli/reg/2023/1114/oj` | **Could not be read.** EUR-Lex returned HTTP **202** with an **AWS WAF JavaScript challenge** (`AwsWafIntegration`, host `token.awswaf.com`), which a non-browser client cannot pass. |
| 1a | **The same regulation text, retrieved from the EU Publications Office Cellar content server** | `http://publications.europa.eu/resource/celex/32023R1114`, content-negotiated with `Accept: application/xhtml+xml` and `Accept-Language: en` (HTTP 200; the document's own title is `L_2023150EN.01004001.xml`, i.e. OJ L 150, p. 40) | **Read in full** (1 681 465 bytes). All §2 quotations and article numbers come from this text. |
| 2 | ESMA, *Markets in Crypto-Assets Regulation (MiCA)* — "The Markets in Crypto Assets Regulation (MiCA) entered into force in June 2023"; the Interim MiCA Register disclaimer (white papers "have not been reviewed or approved by any competent authority") | `https://www.esma.europa.eu/esmas-activities/digital-finance-and-innovation/markets-crypto-assets-regulation-mica` | Read. |
| 3 | EBA, *Asset-referenced and e-money tokens (MiCA)* — "The EBA can be requested by NCAs to issue Opinions on the regulatory classification of crypto-assets under MiCA." | `https://www.eba.europa.eu/regulation-and-policy/asset-referenced-and-e-money-tokens-mica` | Read. |

**Honesty tag.** This brief closes the gap recorded in
`spec/economy/monetary-models.md` §2.7 and `docs/limitations.md` § *Legal and
naming*, which both note that "the MiCA EUR-Lex text could not be fetched" and
that "no article number is quoted". The regulation text **was** obtained here —
not from EUR-Lex directly (WAF-blocked) but from the Publications Office Cellar
content server. EUR-Lex itself remained unreachable on 2026-12-11.

---

## 6. What this brief does NOT say

- It makes **no classification** of any unit (it is not, and cannot be, ART, EMT
  or "other" on the strength of this document).
- It gives **no permission to mint**, issue, offer to the public, admit to trading,
  custody, transfer or otherwise move value. Nothing in the repository may do so
  on the strength of GD-0002 or of this brief (GD-0002, "What this decision does
  NOT authorise"; `D9`).
- It is **not legal advice** and does **not replace counsel**. It is a research
  brief that organises the questions, the article numbers and the facts, so that
  counsel's classification can be made against a precise description of a
  proposed unit.
- It does **not** assess the **Transfer of Funds Regulation** (Regulation (EU)
  2023/1113), market-abuse rules, or the tax/data-protection consequences of any
  issue; GD-0002 lists the TFR opinion as a separate required step.
- It does **not** state that any article number it cites applies to UVO; the
  branch that applies depends on facts (the proposed unit's reference, redemption,
  issuer and offer) that do not yet exist.
