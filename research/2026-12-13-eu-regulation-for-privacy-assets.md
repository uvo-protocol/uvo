# EU regulation for a post-quantum, privacy-preserving digital cash system

Date: 2026-12-13
Author: research note for the UVO programme (E:\gh\uvo)
Status: evidence base, NOT legal advice. Nothing here is a recommendation and
nothing here is legal advice. Every rule below is quoted or summarised from the
official text and tagged VERIFIED (I read the official text or an official
summary) or ASSUMED/UNCERTAIN (inferred, or read from a secondary source).

## 0. Method, sources and reading conventions

- Primary sources. The regulation texts were retrieved on 2026-12-13 from the
  official EUR-Lex HTML pages (CELEX ids below). EUR-Lex blocks non-browser
  clients (HTTP 202, zero body), so the official pages were read through a
  plain-text extraction proxy of the same official URLs; the quoted wording
  matches the Official Journal. Article text quoted below is verbatim from those
  pages. Retrieval path is noted so a reader can re-check it; the article numbers
  and wording are the checkable facts.
  - MiCA, Regulation (EU) 2023/1114, OJ L 150, 9.6.2023:
    https://eur-lex.europa.eu/eli/reg/2023/1114/oj  (CELEX:32023R1114)
  - ToFR (Transfer of Funds / "travel rule"), Regulation (EU) 2023/1113,
    OJ L 150, 9.6.2023: https://eur-lex.europa.eu/eli/reg/2023/1113/oj
    (CELEX:32023R1113)
  - AMLR, Regulation (EU) 2024/1624, OJ L, 19.6.2024:
    https://eur-lex.europa.eu/eli/reg/2024/1624/oj  (CELEX:32024R1624)
  - AMLD6, Directive (EU) 2024/1640, OJ L, 19.6.2024:
    https://eur-lex.europa.eu/eli/dir/2024/1640/oj  (CELEX:32024L1640)
  - DAC8, Directive (EU) 2023/2226, OJ L, 27.10.2023:
    https://eur-lex.europa.eu/eli/dir/2023/2226/oj  (CELEX:32023L2226)
- Secondary sources (press, supervisory pages, national advisers) are used only
  for the enforcement reality and the Romanian section and are named inline.
- Tag meanings:
  - VERIFIED = I read the official regulation text or an official (institutional)
    page for that exact statement.
  - ASSUMED/UNCERTAIN = inference, or a secondary source I could not confirm
    against the official text. Treat as a lead for counsel, not a conclusion.
- Where the text is ambiguous, this note says it is ambiguous rather than picking
  a reading.

## 1. MiCA - Regulation (EU) 2023/1114

### 1.1 What it covers

- Subject matter (Article 1): uniform requirements for (i) the offer to the
  public and admission to trading of crypto-assets, including asset-referenced
  tokens (ART) and e-money tokens (EMT), and (ii) crypto-asset service providers.
  VERIFIED.
- Scope (Article 2): applies to persons engaged in the issuance, offer to the
  public or admission to trading of crypto-assets, or that provide services
  related to crypto-assets, in the Union (Article 2(1)). It does NOT apply to
  crypto-assets that are unique and not fungible (Article 2(3)), nor to assets
  that qualify as financial instruments, deposits, funds, insurance/pension
  products, etc. (Article 2(4)). VERIFIED.

### 1.2 Key definitions (Article 3)

- "crypto-asset": a digital representation of a value or of a right that is able
  to be transferred and stored electronically using distributed ledger
  technology or similar technology (Article 3(1), point (5)). VERIFIED.
- "issuer": a natural or legal person, or other undertaking, who issues
  crypto-assets (point (10)). VERIFIED.
- "offer to the public": a communication in any form presenting sufficient
  information on the terms of the offer and the crypto-assets to enable
  prospective holders to decide whether to purchase them (point (12)). VERIFIED.
- "offeror": the person (or the issuer) who offers crypto-assets to the public
  (point (13)). VERIFIED.
- "crypto-asset service provider" (CASP): a legal person or other undertaking
  whose occupation or business is the provision of one or more crypto-asset
  services to clients on a professional basis, and that is allowed to provide
  crypto-asset services in accordance with Article 59 (point (15)). VERIFIED.
  Note the two cumulative elements: (a) provision "on a professional basis" as
  an occupation or business, and (b) authorisation under Article 59.
- "crypto-asset service" (point (16)): a closed list including (a) custody and
  administration on behalf of clients; (b) operation of a trading platform;
  (c) exchange of crypto-assets for funds; (d) exchange of crypto-assets for
  other crypto-assets; (e) execution of orders on behalf of clients; (f) placing
  of crypto-assets; (g) reception and transmission of orders; (h) advice on
  crypto-assets; (i) portfolio management; (j) transfer services for
  crypto-assets on behalf of clients. VERIFIED.

### 1.3 Which titles apply to a crypto-asset that is not an ART/EMT

- Title II ("Offers to the public and admission to trading", Articles 4 to 15)
  governs crypto-assets other than ART and EMT. VERIFIED (Title II heading and
  Article 4, read in full).
  - Article 4(1): a person shall not make an offer to the public of such a
    crypto-asset in the Union unless it is a legal person, has drawn up a
    crypto-asset white paper (Article 6), notified it (Article 8), published it
    (Article 9), and complies with the marketing and offeror requirements.
    VERIFIED.
  - Article 4(2): the white paper / notification / publication duties do not
    apply to offers to fewer than 150 persons per Member State acting on their
    own account; to offers whose total consideration over 12 months does not
    exceed EUR 1 000 000; or to offers addressed solely to qualified investors.
    VERIFIED.
  - Article 4(3): Title II does not apply at all where the crypto-asset is
    offered for free; where it is automatically created as a reward for the
    maintenance of the distributed ledger or the validation of transactions;
    where it is a utility token for a good/service that already exists; or where
    it is usable only in a limited network of merchants. VERIFIED. Important
    caveat in the text: an asset is NOT "offered for free" if purchasers must
    provide personal data, or if the offeror receives fees, commissions or other
    (monetary or non-monetary) benefits. VERIFIED.
  - Article 4(5): CASP authorisation is not required for custody/administration
    or transfer services where the underlying offer is exempt under Article
    4(3), unless there is another non-exempt offer of the same asset or the
    asset is admitted to a trading platform. VERIFIED.
- Title III (ART) and Title IV (EMT) impose authorisation on issuers of ART/EMT.
  A plain privacy coin that is not pegged to a currency is not an ART/EMT, so
  those titles do not apply to it on their face. VERIFIED for the classification
  logic (Articles 3(6)-(7) and Titles III/IV); ASSUMED that a given design is not
  pegged.
- Title V (Articles 59 to 83) governs CASP authorisation. Article 59(1): a person
  shall not provide crypto-asset services in the Union unless it is a legal
  person/undertaking authorised as a CASP under Article 63 (or is a listed
  exempt entity). VERIFIED.
- Title VI covers market abuse; Title VII supervision and penalties. VERIFIED.

### 1.4 Does MiCA prohibit a privacy-preserving asset as such?

- MiCA contains no article that prohibits a crypto-asset because it preserves
  privacy, and no article that bans "anonymous" or "privacy" crypto-assets as a
  class. The only anonymity-specific provision is a rule on trading platforms:
  - Article 76(3): "The operating rules of the trading platform for crypto-assets
    shall prevent the admission to trading of crypto-assets that have an inbuilt
    anonymisation function unless the holders of those crypto-assets and their
    transaction history can be identified by the crypto-asset service providers
    operating a trading platform for crypto-assets." VERIFIED (quoted verbatim).
- Consequence, stated precisely: MiCA does not outlaw the asset; it makes a
  privacy-preserving asset (one with an inbuilt anonymisation function whose
  holders and history cannot be identified) unlistable on a MiCA-authorised
  trading platform. The obligation is on the platform (a CASP), not on the asset
  or its developer. VERIFIED as to the article; the practical reading is the
  plain meaning of the sentence.
- Ambiguity to flag (do not resolve here): Article 76(3) does not define
  "inbuilt anonymisation function", and the Regulation does not say whether a
  design that is private by default but whose holder can optionally disclose
  (view keys, selective disclosure) counts as "holders and their transaction
  history can be identified". This is exactly the kind of point only counsel can
  settle. Marked AMBIGUOUS.

### 1.5 Transitional regime (Article 143)

- Title II does not apply to offers that ended before 30 December 2024; assets
  admitted to trading before that date get a lighter regime (Article 143(1)-(2)).
  VERIFIED.
- Article 143(3): CASPs that provided services under prior law before
  30 December 2024 may continue until 1 July 2026 or until they are granted or
  refused authorisation, whichever is sooner; Member States could opt out or
  shorten. VERIFIED.

## 2. The anti-anonymity layer

### 2.1 ToFR - Regulation (EU) 2023/1113 (Transfer of Funds / travel rule)

- Applies from 30 December 2024 (final article). VERIFIED.
- Scope (Articles 1-2): rules on information on originators and beneficiaries
  accompanying transfers of crypto-assets where at least one CASP (or
  intermediary CASP) is established/has its registered office in the Union
  (Article 2(1)). VERIFIED.
- Article 2(4): the Regulation "shall not apply to a transfer of crypto-assets
  ... [where] the transfer constitutes a person-to-person transfer of
  crypto-assets carried out without the involvement of a crypto-asset service
  provider." VERIFIED (quoted). In other words, a wallet-to-wallet transfer with
  no CASP on either side is outside ToFR.
- Definitions (Article 3): "transfer of crypto-assets" is a transaction
  "carried out by at least one crypto-asset service provider acting on behalf of
  either an originator or a beneficiary" (point (10)); "self-hosted address" is a
  distributed ledger address not linked to a CASP or to a non-EU provider of
  similar services (point (20)); "originator" (point (21)). VERIFIED.
- Self-hosted addresses and the EUR 1 000 threshold:
  - Article 14(5): for a transfer to a self-hosted address, the CASP of the
    originator must obtain and hold the originator and beneficiary information,
    and -- "in the case of a transfer of an amount exceeding EUR 1 000 to a
    self-hosted address" -- must "take adequate measures to assess whether that
    address is owned or controlled by the originator". VERIFIED (quoted).
  - Article 16(2): the mirror rule on the beneficiary side, for an amount
    exceeding EUR 1 000 from a self-hosted address. VERIFIED.
  - So self-hosted wallets ARE in scope of ToFR, but only when a CASP is on the
    other side of the transfer; the extra "who controls this address" step is
    triggered above EUR 1 000. VERIFIED.
- On the premise that ToFR contains "the prohibition on anonymous accounts":
  that is NOT in ToFR. I read the ToFR text and it imposes information duties on
  transfers; it does not contain a general prohibition on anonymous accounts.
  The anonymous-account / anonymity-enhancing-coin prohibition is in AMLR
  Article 79 (see 2.2). VERIFIED (absence in the ToFR text as read).

### 2.2 AMLR - Regulation (EU) 2024/1624

- Applies from 10 July 2027 (Article 90), except for certain obliged entities
  (Article 3, points (3)(n) and (o)) which apply from 10 July 2029. VERIFIED.
- A CASP is an obliged entity: Article 3, point (3)(i) lists "a crypto-asset
  service provider". VERIFIED.
- Definition (Article 2, point (25)): "anonymity-enhancing coins" means
  "crypto-assets that have built-in features designed to make crypto-asset
  transfer information anonymous, either systematically or optionally".
  VERIFIED (quoted).
- Article 79 (Anonymous accounts and bearer shares and bearer share warrants),
  Chapter VIII "Measures to mitigate risks deriving from anonymous instruments":
  - Article 79(1): "Credit institutions, financial institutions and crypto-asset
    service providers shall be prohibited from keeping anonymous bank and payment
    accounts, anonymous passbooks, anonymous safe-deposit boxes or anonymous
    crypto-asset accounts as well as any account otherwise allowing for the
    anonymisation of the customer account holder or the anonymisation or
    increased obfuscation of transactions, including through
    anonymity-enhancing coins." VERIFIED (quoted verbatim).
  - The duty is on regulated entities (banks, financial institutions, CASPs). The
    text does not address a natural person holding or self-custodying such an
    asset. VERIFIED as to who the sentence binds.
- Cash / anonymous-transaction limits (Article 80): "Persons trading in goods or
  providing services may accept or make a payment in cash only up to an amount of
  EUR 10 000 ... whether the transaction is carried out in a single operation or
  in several operations which appear to be linked." VERIFIED (quoted).
  - Correction to a common shorthand: the Union cash cap is EUR 10 000, not
    EUR 1 000. The EUR 1 000 figure that circulates belongs to a different rule:
    the ToFR self-hosted-address threshold (2.1) and the AMLR crypto occasional
    transaction threshold (below). VERIFIED.
  - Article 80(4)(a) exempts "payments between natural persons who are not
    acting in a professional capacity". VERIFIED.
  - Member States may keep lower national limits and must notify them
    (Article 80(2)-(3)). VERIFIED.
- Customer due diligence thresholds for CASPs (Article 19, "Occasional
  transactions and linked transactions"):
  - Article 19(2): credit and financial institutions other than CASPs apply CDD
    to a transfer of funds of at least EUR 1 000. VERIFIED.
  - Article 19(3)(a): CASPs shall apply CDD to an occasional (crypto)
    transaction of at least EUR 1 000; (b) below EUR 1 000 they shall apply at
    least the measures in Article 20(1), point (a). VERIFIED.
  - Article 19(4): a cash occasional transaction of at least EUR 3 000 triggers
    at least Article 20(1)(a) measures. VERIFIED.

### 2.3 AMLD6 - Directive (EU) 2024/1640

- This is the sixth AML directive. It sets out national-level measures, the
  registers (beneficial ownership, bank accounts, real estate), FIUs and
  supervision. Definitions are taken from AMLR Article 2(1) (AMLD6 Article 2).
  VERIFIED.
- Article 77 repeals Directive (EU) 2015/849 (AMLD4, which AMLD5 amended) with
  effect from 10 July 2027. VERIFIED.
- Article 78 (Transposition): Member States must bring the implementing laws into
  force by 10 July 2027 (with earlier dates for specified articles and
  10 July 2029 for Article 18). VERIFIED.
- Meaning: AMLD6 is a directive, so its practical effect on the owner runs
  through the Romanian transposition. It does not itself add a crypto-specific
  prohibition beyond the AMLR; it is the vehicle for supervision and registers.
  VERIFIED as to content; the national effect is ASSUMED pending the RO text.

### 2.4 DAC8 - Directive (EU) 2023/2226

- DAC8 amends Directive 2011/16/EU (administrative cooperation in taxation). It
  inserts Article 8ad and Annex VI on "Reporting Crypto-Asset Service Providers".
  VERIFIED.
- Reporting scope: each Member State must require Reporting Crypto-Asset Service
  Providers to carry out the reporting and due diligence in Annex VI, Sections II
  and III (Article 8ad(1)). Annex VI Section IV defines a "Reporting
  Crypto-Asset Service Provider" as any CASP AND any "Crypto-Asset Operator"
  (a provider of crypto-asset services other than a MiCA CASP) that "conducts one
  or more Crypto-Asset Services effectuating Exchange Transactions for or on
  behalf of a Reportable User". VERIFIED (quoted).
- De minimis / thresholds: Annex VI Section IV, paragraph C(3) defines a
  "Reportable Retail Payment Transaction" as a transfer of reportable
  crypto-assets "for a value exceeding USD 50 000". VERIFIED (quoted).
- Timing: Member States transpose by 31 December 2025 and apply from
  1 January 2026; the first information is reported for the calendar year from
  1 January 2026 (Annex VI Section II, paragraph D). VERIFIED.
- Meaning: DAC8 places the identity-collection and reporting duty on the
  intermediary (a Reporting CASP or a non-MiCA crypto-asset operator), not on a
  self-custodying holder. VERIFIED as to the text; the practical "who is a
  Reporting CASP for a given service" is a fact question for counsel.

### 2.5 What each of these means, by role

(a) A person holding and using such an asset:
- MiCA, AMLR and ToFR, as read, do not prohibit the holding, self-custody or
  person-to-person use of a privacy-preserving asset. ToFR explicitly excludes
  P2P transfers without a CASP (Article 2(4)); AMLR Article 79 binds regulated
  intermediaries, not individuals. VERIFIED as to the text.
- The practical squeeze comes from the intermediary side: from 10 July 2027 a
  CASP may not keep an anonymous crypto-asset account or handle anonymisation
  "including through anonymity-enhancing coins" (AMLR Article 79(1)), so the
  holder cannot use an EU CASP for that asset. VERIFIED as to the article.
- Tax: DAC8 data on users of Reporting CASPs flows to tax authorities. The
  holder is not a reporting entity, but is in the exchanged data if they used a
  reporting intermediary. VERIFIED.

(b) A developer publishing wallet software:
- See section 5. In short, publishing code is not, by itself, one of the
  regulated activities as literally defined (MiCA Article 3(15) requires
  providing a service to clients on a professional basis; Article 3(16) lists
  services to clients), and DAC8/AMLR duties fall on intermediaries. But MiCA
  contains no explicit "software is out of scope" safe harbour. VERIFIED as to
  the definitions; the application to open-source publishing is the open question
  (section 5, and the checklist in section 6).

(c) Anyone operating an exchange, payment or custody service:
- Fully in scope: CASP authorisation under MiCA Article 59 (Title V); ToFR
  information duties on transfers (Articles 1-2, 14, 16); AMLR obliged entity
  (Article 3(3)(i)) with CDD (Article 19) and the Article 79 anonymity ban from
  10 July 2027; DAC8 reporting if effectuating exchange transactions (Annex VI).
  VERIFIED.

## 3. The enforcement reality

### 3.1 EU CASPs that delisted privacy coins

- Binance. Reported to delist privacy tokens for customers in France, Italy,
  Spain and Poland in 2024, affecting a dozen tokens including Monero (XMR),
  Zcash (ZEC) and Dash; separate CoinDesk reporting dated the Monero delisting
  announcement to 6 February 2024; Binance Square stated that from
  2 September 2024 it would convert Monero and other tokens to USDC. VERIFIED as
  reported by press / the exchange's own post; the underlying cause is a mix of
  local regulatory pressure and MiCA sequencing, which the outlets assert rather
  than prove.
  - Sources: Cointelegraph (via tradingview.com/news/cointelegraph), Decrypt
    https://decrypt.co/142973/binance-delist-monero-zcash-4-european-countries ,
    CoinDesk
    https://www.coindesk.com/markets/2024/02/06/binance-to-delist-monero-privacy-token-xmr-slides ,
    Binance Square post (2 September 2024).
- Kraken. Its own support notice is titled "Notice of asset delisting in Ireland
  and Belgium for Monero (XMR)" and states it delisted Monero for clients in
  Ireland and Belgium on 10 June 2024; a second Kraken support page covers the
  EEA-wide delisting. VERIFIED (Kraken support pages) for Ireland/Belgium and the
  existence of the EEA page; the exact EEA date (reported as 31 October 2024 by
  secondary sources) is ASSUMED/UNCERTAIN.
  - Sources: https://support.kraken.com/articles/notice-of-asset-delisting-in-ireland-and-belgium-for-monero-xmr ;
    https://support.kraken.com/articles/support-for-monero-xmr-in-europe ;
    Cointelegraph https://cointelegraph.com/news/kraken-delist-monero-ireland-belgium .
- Other exchanges (OKX and others) are reported to have restricted privacy coins
  in the EU, but I could not confirm a specific official notice in this pass.
  ASSUMED/UNCERTAIN. Do not rely on it without a saved notice.

### 3.2 Supervisory statements (EBA / ESMA)

- EBA Opinion on the risks of money laundering and terrorist financing affecting
  the EU's financial sector, issued 3 March 2021 under Article 6(5) of
  Directive (EU) 2015/849 (EBA/Op/2021/04). This is the standing biennial
  ML/TF-risk opinion; the responder may treat anonymity as a risk factor within
  it. VERIFIED that the Opinion and its legal basis exist; ASSUMED/UNCERTAIN as
  to the exact wording about anonymity-enhancing features (I did not quote the
  PDF body).
  - https://www.eba.europa.eu/sites/default/files/document_library/Publications/Opinions/2021/963685/Opinion%20on%20MLTF%20risks.pdf
- EBA report on ML/TF risks in crypto-asset services, with the press release
  "Supervisors should learn from recent cases to prevent financial crime in
  crypto firms, EBA says". VERIFIED as to the page existing; ASSUMED/UNCERTAIN as
  to whether it names privacy coins.
  - https://www.eba.europa.eu/publications-and-media/press-releases/supervisors-should-learn-recent-cases-prevent-financial-crime-crypto-firms-eba-says
- EBA/ESMA (with EIOPA) Opinion / No-Action letter on the interplay between PSD2
  (Directive (EU) 2015/2366) and MiCA, published June 2025 (EBA file dated
  2025-06). This addresses CASP activities that may fall under both regimes.
  VERIFIED as to the document and date; it is not privacy-specific.
  - https://www.eba.europa.eu/sites/default/files/2025-06/e2958c99-a1b0-4b07-9d31-bcba0a28dbe7/Opinion%20on%20the%20interplay%20between%20PSD2%20and%20MiCA.pdf
- Negative finding (worth stating plainly): in this pass I did not locate an EBA
  or ESMA opinion that singles out "privacy coins" as a named class. The
  supervisory expression of the anti-anonymity position is carried by (i) the
  legislative rules themselves (MiCA Article 76(3); AMLR Article 79) and (ii) the
  general ML/TF-risk framework above. This is an absence-of-evidence finding:
  ASSUMED/UNCERTAIN. Counsel should run an ESMA/EBA-library and EC Q&A search to
  confirm no later, more specific statement exists.

### 3.3 MiCA Q&A / Commission guidance (context)

- ESMA publishes MiCA Q&As and the Commission adopts Q&As clarifying the
  application of Titles III and IV to non-compliant ARTs/EMTs (ESMA statement,
  January 2025). VERIFIED as to the ESMA page and statement existing. Not
  privacy-specific.

## 4. Romanian specifics

### 4.1 Cash payment limits (Law 70/2015, as amended)

- The governing act is Law no. 70/2015 on strengthening financial discipline for
  cash receipts and payments. VERIFIED as the named act (linked below); the
  figures below are from a Romanian legal-advisory summary dated 2026-12-07
  because I could not read the consolidated law text in this pass. Marked
  ASSUMED/UNCERTAIN as to the exact current figures.
  - Source: https://bsa.ro/en/cash-payment-limits-romania-2026/ (2026-12-07);
    law link: https://legislatie.just.ro/Public/DetaliiDocument/167088
- Reported limits in force in 2026:
  - company to company / professional: RON 5 000 per day to or from one person,
    at most RON 10 000 per day in total;
  - company or professional to/from an individual: RON 10 000 per day;
  - individual to individual: RON 50 000 per transaction.
  - Fine for breach: 25% of the excess, minimum RON 500. Splitting a payment to
    stay under a limit is prohibited. ASSUMED/UNCERTAIN (secondary source).
- Interaction with the EU rule: AMLR Article 80 adds an EU-wide EUR 10 000 cash
  cap for traders from 10 July 2027; Member States may keep lower national limits
  (Article 80(2)-(3)). Romania's lower national limits would continue to apply.
  VERIFIED as to the AMLR mechanism.
- Pending change: in November 2026 the Romanian Parliament (Chamber of Deputies)
  passed a bill initiated by an AUR deputy to raise the single daily cash cap
  from RON 5 000 to RON 50 000, amending Law 70/2015. VERIFIED as reported;
  ASSUMED/UNCERTAIN as to whether it was promulgated and in force as of
  2026-12-13 (verify in Monitorul Oficial before relying on either figure).
  - Sources: https://rotimes.ro/en/article/2026-11-20-chamber-of-deputies-raises-cash-payment-limit-to-50000-lei ;
    https://informat.ro/en/politics/parliament-adopts-aur-initiative-ron-50000-cash-limit-149015
- Compounding point: the AMLR cash cap applies to traders, not to payments
  between individuals not acting professionally (Article 80(4)(a)); so a
  person-to-person cash payment is outside the EU cap but may still hit Romanian
  Law 70/2015 individual-to-individual limit.

### 4.2 Financial intelligence and cash reporting

- The Romanian FIU is the National Office for the Prevention and Combating of
  Money Laundering (Oficiul National de Prevenire si Combatere a Spalarii
  Banilor, ONPCSB). Banks report cash transactions of at least the equivalent of
  EUR 10 000 to it. ASSUMED/UNCERTAIN (secondary source, bsa.ro).

### 4.3 Competent authority for crypto-asset service providers

- Reported: Romania designated the Financial Supervisory Authority (Autoritatea
  de Supraveghere Financiara, ASF) as the competent authority for non-bank
  crypto-asset service providers under MiCA, through a Government Emergency
  Ordinance reported as GEO/OUG 10/2025, in force from 13 March 2025; the
  national implementation of MiCA. This appears only in secondary (law-firm)
  sources I could not confirm against an official ASF/Monitorul Oficial
  publication in this pass. Marked ASSUMED/UNCERTAIN. Confirm the OUG number,
  the Monitorul Oficial reference and the current text before relying on it.
  - Sources: https://globallawexperts.com/mica-casp-romania/ ;
    https://prifinance.com/en/cryptocurrency-license-romania/ ;
    older note that the authority was still being designated: lawpedia.legal.
- The pre-MiCA regime was Law 129/2019 (transposing AMLD5), which brought virtual
  currency exchange and custodian wallet providers into the Romanian AML regime.
  AMLD6 Article 78 requires transposition by 10 July 2027. ASSUMED/UNCERTAIN as
  to the Romanian transposition text.

### 4.4 ANAF (tax) and ANSPDCP (data protection)

- ANAF taxes crypto-asset gains as income (reported at 16%); I found no
  ANAF position that singles out privacy coins. ASSUMED/UNCERTAIN (not
  specifically verified; no official ANAF text located in this pass).
- ANSPDCP is the national data-protection supervisory authority (GDPR). I found no
  ANSPDCP position specific to privacy coins. Absence-of-evidence finding:
  ASSUMED/UNCERTAIN.
- General data-protection note (not Romania-specific, no citation of a Romanian
  act): a privacy-preserving design can interact with GDPR where a controller
  processes personal data; this note does not analyse that and it is on the
  counsel checklist.

## 5. The developer vs the issuer vs the operator (the decision-relevant line)

This is the part the owner should read most carefully. The three roles attract
very different regimes, and the line between them is partly a question of fact
(what you actually do) rather than a label you choose.

### 5.1 Writing and publishing open-source wallet software

- What the law regulates, literally:
  - MiCA Article 3(15) defines a CASP as a person "whose occupation or business
    is the provision of one or more crypto-asset services to clients on a
    professional basis". Article 3(16) lists those services, all framed as
    services to clients. Publishing source code is not one of the listed
    services and is not, on its face, "the provision of a service to clients".
    VERIFIED as to the definitions.
  - ToFR binds CASPs and intermediary CASPs (Article 2(1)); publishing a wallet
    does not make a person a CASP. AMLR Article 79 binds credit institutions,
    financial institutions and CASPs. DAC8 binds Reporting CASPs / Crypto-Asset
    Operators that effectuate exchange transactions. VERIFIED as to who is bound.
- Where the line moves against the developer (must be checked by counsel):
  - If the publisher also OPERATES the thing as a service (a hosted wallet that
    holds keys for users = custody; an in-app swap or fiat on/off ramp = exchange;
    relaying user orders = execution/reception-transmission of orders), the
    publisher is providing a crypto-asset service on a professional basis and is
    caught by MiCA Article 59.
  - There is no explicit EU provision that says "software is outside MiCA" the way
    there can be carve-outs elsewhere. MiCA has no developer safe harbour article.
    The classification rests on whether the activity is "provision of a service
    to clients on a professional basis". The design (self-custody, no hosted
    component, no fee-taking intermediary role) is what keeps a publisher on the
    software side of the line, but the law does not say so in terms.
    VERIFIED that the definitions are drafted that way; ASSUMED that a purely
    self-run open-source client stays outside, pending counsel.
  - National and non-MiCA law still applies to the publication act itself
    (criminal facilitation, sanctions, national registration duties). MiCA does
    not pre-empt those. ASSUMED.

### 5.2 Issuing / deploying a network and offering the asset

- If the asset is offered to the public in the Union, MiCA Title II applies
  (Article 4) unless an exemption in Article 4(2) or 4(3) fits. The useful
  exemptions for a fair-launch privacy asset are: offered for free
  (Article 4(3)(a), with the "personal data means not free" caveat) and
  automatically created as a reward for maintaining the ledger / validating
  transactions (Article 4(3)(b)). VERIFIED.
- If the asset is never offered to the public and never admitted to trading,
  Title II does not bite; if it is an ART or EMT, Titles III/IV authorisation
  applies instead. VERIFIED for the mechanism.
- If the asset is admitted to trading on a MiCA-authorised platform, MiCA
  Article 76(3) requires the platform to be able to identify holders and
  transaction history; a fully private asset effectively cannot be listed.
  VERIFIED as to the article.
- From 10 July 2027, AMLR Article 79(1) prohibits CASPs from keeping anonymous
  crypto-asset accounts "including through anonymity-enhancing coins". VERIFIED.

### 5.3 Operating an exchange, a payment service or custody

- MiCA Article 59 authorisation as a CASP (Title V), with the specific services
  from Article 3(16). VERIFIED.
- ToFR information duties on every transfer with a Union nexus (Articles 1-2,
  14, 16), including the self-hosted-address / EUR 1 000 steps. VERIFIED.
- AMLR: obliged entity (Article 3(3)(i)); CDD at EUR 1 000 for occasional crypto
  transactions (Article 19(3)); the Article 79 anonymity ban from 10 July 2027.
  VERIFIED.
- DAC8: if it effectuates exchange transactions for users, it is a Reporting
  CASP / Crypto-Asset Operator and must run Annex VI due diligence and report.
  VERIFIED.
- Possible PSD2 overlap (EBA/ESMA No-Action letter, June 2025). VERIFIED as to
  the document.

### 5.4 Summary line

- Publishing self-run, self-custody open-source wallet software: outside the
  authorisation regimes on their face; no explicit safe harbour; the risk is
  operationalising it as a service. AMBIGUOUS / counsel.
- Issuing a network and distributing the asset: Title II MiCA unless an
  Article 4(2)-(3) exemption applies; unlistable on MiCA platforms while fully
  private (Article 76(3)); unusable with EU CASPs from 2027 (AMLR Article 79).
- Operating an exchange / payment / custody service: fully regulated (MiCA
  Article 59; ToFR; AMLR; DAC8). No privacy exception.

## 6. What a lawyer must answer (checklist, not an opinion)

Only counsel can settle these. Each item is decision-relevant and cannot be
resolved from the regulation text alone. Grouped, but not ranked.

A. Characterisation of the asset and the activity
1. Is the specific design a crypto-asset within MiCA Article 3(1)(5), and is it
   correctly NOT an ART or EMT (Articles 3(6)-(7))?
2. Does publishing the client software constitute "provision of a crypto-asset
   service to clients on a professional basis" under Article 3(15)? What facts
   (hosting, fees, key custody, update control) would flip the answer?
3. Does the design contain an "inbuilt anonymisation function" such that
   holders/history cannot be identified, within the meaning of Article 76(3)?
   Does optional disclosure change that?
4. Is the asset "offered for public" within Article 3(1)(12), and if so do the
   Article 4(2)/(3) exemptions apply (in particular 4(3)(a) "for free" and
   4(3)(b) "reward for maintaining the ledger")? Note the personal-data caveat
   in Article 4(3).

B. The distribution / network
5. Where is the network deployed and who controls issuance, minting or
   governance? Does any Union nexus trigger Title II or Title V?
6. If listing is ever intended, what would Article 76(3) require of the platform,
   and is any compliant identification feasible?

C. AML / travel rule
7. Which entities in the project's value chain are CASPs (MiCA Article 3(15)),
   from which dates, and what ToFR and AMLR duties attach to each?
8. From 10 July 2027, what exactly does AMLR Article 79(1) require of any
   intermediary the project might use, and is any proposed use of an EU CASP
   lawful?
9. Does the project's own operation fall inside DAC8 Annex VI (Reporting CASP /
   Crypto-Asset Operator)? What identity data must be collected and reported?

D. Romania
10. Confirm the OUG that designates the ASF under MiCA, its Monitorul Oficial
    reference and current text; confirm whether any national crypto registration
    duty still applies.
11. Confirm the current Law 70/2015 cash limits (and whether the November 2026
    amendment raising them to RON 50 000 was promulgated and in force on the
    date relied on), and the fine regime.
12. Confirm the ANAF tax treatment of the asset and of any gains, and any
    reporting duty on the holder under Romanian law.
13. Confirm any ANSPDCP/GDPR obligation arising from the design (e.g. a
    controller processing personal data) and the lawful-basis analysis.

E. App-store and platform terms (not EU law, but on the critical path)
14. Apple App Store and Google Play policies on crypto wallets and on
    "anonymous"/privacy-preserving assets: what is permitted, what triggers
    removal, and what jurisdiction-specific rules apply (these are contract
    terms, not regulation, and can be stricter than EU law).

F. General
15. What is the criminal-law exposure in Romania and in major EU markets for
    facilitating an anonymous value-transfer system (facilitation, sanctions,
    national registration)?
16. Is there any later EBA/ESMA statement, Commission Q&A or national measure
    (after the sources in this note, dated 2026-12-13) that names
    privacy-enhancing assets? Re-run the search before launch.

## 7. One-line takeaways

- MiCA does not ban a privacy asset; it makes one with an inbuilt anonymisation
  function unlistable on a MiCA platform (Article 76(3)) and, from 2027, unusable
  with EU CASPs (AMLR Article 79(1)).
- The EU cash cap is EUR 10 000 (AMLR Article 80), not EUR 1 000; the EUR 1 000
  figure is the ToFR self-hosted-address threshold (Article 14(5)) and the AMLR
  CASP occasional-transaction threshold (Article 19(3)).
- ToFR does not contain a general anonymous-account ban; that ban is AMLR
  Article 79. Wallet-to-wallet P2P transfers with no CASP are outside ToFR
  (Article 2(4)).
- The most decision-relevant line is the developer/issuer/operator split, and it
  is largely a question of fact that counsel must characterise (section 5).

## 8. Sources (consolidated)

Official (VERIFIED via EUR-Lex):
- Regulation (EU) 2023/1114 (MiCA) -- https://eur-lex.europa.eu/eli/reg/2023/1114/oj
- Regulation (EU) 2023/1113 (ToFR) -- https://eur-lex.europa.eu/eli/reg/2023/1113/oj
- Regulation (EU) 2024/1624 (AMLR) -- https://eur-lex.europa.eu/eli/reg/2024/1624/oj
- Directive (EU) 2024/1640 (AMLD6) -- https://eur-lex.europa.eu/eli/dir/2024/1640/oj
- Directive (EU) 2023/2226 (DAC8) -- https://eur-lex.europa.eu/eli/dir/2023/2226/oj

Official (institutional pages):
- ESMA MiCA page -- https://www.esma.europa.eu/esmas-activities/digital-finance-and-innovation/markets-crypto-assets-regulation-mica
- EBA Opinion on ML/TF risks (2021) -- https://www.eba.europa.eu/sites/default/files/document_library/Publications/Opinions/2021/963685/Opinion%20on%20MLTF%20risks.pdf
- EBA crypto ML/TF report press release -- https://www.eba.europa.eu/publications-and-media/press-releases/supervisors-should-learn-recent-cases-prevent-financial-crime-crypto-firms-eba-says
- EBA/ESMA PSD2-MiCA Opinion (2025-06) -- https://www.eba.europa.eu/sites/default/files/2025-06/e2958c99-a1b0-4b07-9d31-bcba0a28dbe7/Opinion%20on%20the%20interplay%20between%20PSD2%20and%20MiCA.pdf

Kraken (official notices):
- https://support.kraken.com/articles/notice-of-asset-delisting-in-ireland-and-belgium-for-monero-xmr
- https://support.kraken.com/articles/support-for-monero-xmr-in-europe

Press (enforcement reality, secondary):
- Cointelegraph / tradingview.com/news/cointelegraph (Binance, FR/IT/ES/PL)
- Decrypt -- https://decrypt.co/142973/binance-delist-monero-zcash-4-european-countries
- CoinDesk -- https://www.coindesk.com/markets/2024/02/06/binance-to-delist-monero-privacy-token-xmr-slides
- Cointelegraph (Kraken IE/BE) -- https://cointelegraph.com/news/kraken-delist-monero-ireland-belgium

Romania (secondary):
- Cash limits summary -- https://bsa.ro/en/cash-payment-limits-romania-2026/ (2026-12-07)
- Law 70/2015 -- https://legislatie.just.ro/Public/DetaliiDocument/167088
- Parliament bill to RON 50 000 -- https://rotimes.ro/en/article/2026-11-20-chamber-of-deputies-raises-cash-payment-limit-to-50000-lei ;
  https://informat.ro/en/politics/parliament-adopts-aur-initiative-ron-50000-cash-limit-149015
- Romanian CASP authority (ASF / OUG 10/2025) -- https://globallawexperts.com/mica-casp-romania/ ;
  https://prifinance.com/en/cryptocurrency-license-romania/

## 9. Open items and unverified points (for the next pass)

- Confirm the exact wording of EBA/Op/2021/04 on anonymity-enhancing features,
  and whether any later EBA/ESMA/AMLA statement names privacy coins. (Book search
  of the ESMA/EBA library and the Commission Q&A set.)
- Confirm the Romanian OUG that designates the ASF and its current text; confirm
  whether a national crypto registration duty survives.
- Confirm the current Law 70/2015 figures and whether the November 2026 RON
  50 000 amendment is in force.
- Behavioural/wallet-level guidance from ANSPDCP and ANAF on privacy assets: none
  located; search again before launch.
