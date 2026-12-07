# UVO and money: the three monetary scopes, and what each one costs legally

**Status: decision support for a decision that has since been taken.** `docs/01-research-synthesis.md`
section 7 listed "Token: any native asset at all, and under which EU regulatory perimeter?" as an open
owner decision. This document lays out the three real options with their consequences so that decision
can be taken with the trade-off visible. It is **not legal advice**, and it does not change any code.

## Decision taken, 2026-12-07: option C

The owner chose **option C - the standard permits a native-asset profile and a permissionless
network**. It is recorded as **GD-0002** in `../../governance/DECISIONS.md` with the full record at
`../decisions/0002-native-asset-profile.md`, and it closed the open question `OWN-3`.

Read it together with `D9`, which is unchanged: the **reference implementation in this repository
still issues nothing** and deploys no network, while the **specification** must not forbid an asset.
Publishing a specification is not issuing an asset.

What that decision still requires before any coin exists - and none of it is engineering:

1. A **MiCA classification** (Regulation (EU) 2023/1114) of the intended asset, by counsel.
2. A **legal opinion** on the perimeter, including the TFR (Regulation (EU) 2023/1113) for any
   transfer service and on who the obliged entities are.
3. A **decision recorded in `governance/DECISIONS.md`** naming the perimeter and the issuer.

The analysis below is left as it was written, so that the reasoning behind the other two options
stays available; only the recommendation at the end of it is superseded by the decision above.

## What is already decided

`docs/01-research-synthesis.md` records **D9: no token, no mainnet, no custody in Genesis**. That
decision is already reflected in the implementation: the Genesis scenario issues nothing, runs no
validator set, holds nothing for anyone, and `docs/limitations.md` states the absence as a gap rather
than a feature. The question below is therefore not "what does the code do today" but **"what may
UVO ever be, and what must the specification say so that the answer is honest"**.

## The three options

### A. Settlement-only: UVO issues no asset at all  *(recommended)*

UVO is a protocol for representing and moving value objects that **already exist and are already
someone else's** - a bank balance, a security, an internal credit, a deposit, a physical asset
claim. The protocol defines canonical encoding, ownership, mandates, deterministic execution and
cross-domain finality. It defines no native unit of account, mints nothing, and is not a counterparty.

- **What it buys:** UVO itself stays outside the crypto-asset perimeter, because it issues no
  crypto-asset. The regulated party is the **issuer** of the underlying value (a credit institution,
  a broker, a payments firm) which is supervised in its own right - exactly as SWIFT, ISO 20022,
  FIX or an accounting standard is not itself a regulated instrument. This is also the only option
  consistent with UVO's stated purpose of being monetarily neutral: a standard that also sells a
  token is not neutral.
- **What it costs:** UVO cannot pay validators or liquidity providers in its own asset, so any future
  network is funded by its participants, not by a token sale. Fee models must be denominated in the
  settlement asset, which is a protocol design constraint, not a legal one.
- **What must be written:** the specification must say plainly that UVO issues nothing, and that
  using UVO does not make the user a UVO participant in any regulated sense. `spec/economy/monetary-models.md`
  already describes monetary models as a *documented choice left to a domain*; that wording should be
  tightened into an explicit "UVO issues no asset" statement, plus a governance decision record.

### B. A permissioned consortium ledger with a utility/access token

A closed validator set runs the ledger and a token pays for access or fees.

- **What it buys:** a way to fund operation and to gate participation.
- **What it costs:** this is where the legal surface opens up. An access token that is transferable
  and tradable is very likely a crypto-asset under **MiCA (Regulation (EU) 2023/1114)**, which brings
  whitepaper and notification duties, market-abuse rules and, if the entity also offers custody or
  exchange, **CASP** authorisation. Whether it is an "other crypto-asset", an asset-referenced token
  or an e-money token depends on what it is redeemable for and what backs it - a classification
  decision that needs a lawyer, not an agent. **Transfer of funds** duties under the **TFR
  (Regulation (EU) 2023/1113)** follow any transfer service.
- **What must be written:** a MiCA classification memorandum and a supervisory conversation *before*
  any token exists, plus a legal opinion on the token's classification.

### C. A public permissionless layer-1 with a native coin

- **What it buys:** the largest design space.
- **What it costs:** everything in B, plus validator/market-integrity questions and a much larger
  disclosure surface. This is a different product from "an open economic standard".

## The regimes this repository's own tooling covers, and the one it does not

The `legal-ai-tech-regulation` review skill used in this workspace covers the AI Act, the DSA, the
EAA, the Data Act and NIS2 - **not MiCA**. Its applicability to UVO today is worth stating precisely:

| Regime | Applies to UVO as a specification + local reference implementation? |
|---|---|
| AI Act | Not as a product: UVO places no AI system on the market. It only defines a mandate primitive that an AI *may* hold. If a UVO-based agent ever acts for end users, the deployer of that agent owns art. 50 disclosure, not UVO. |
| DSA | No: no hosting of third-party content, no online platform. |
| EAA | Only if a hosted consumer-facing service is offered or sold in the EU. |
| Data Act Ch. VI (switching) | **Not yet**, but this is the nearest trigger: the day `apps/uvo-node` (or any successor) is offered as a hosted cloud/data-processing service, the switching-terms duties apply. Worth a line in the operator runbook. |
| NIS2 | Only above the size/sector threshold (medium+ in an Annex I/II sector). A reference repository is not one. |
| **MiCA + TFR** | **Applies the moment any transferable asset is issued (options B and C). Not covered by the skill above: classify with a human lawyer.** |

## Recommendation, as written before the decision (superseded)

**This section is kept for the record and is no longer the project's position.** It recommended
option A; the owner chose option C on 2026-12-07 (see the section at the top of this document). It is the only option consistent with the constraints the
project already accepted (independence, monetary neutrality, no token in Genesis), it keeps the
specification citable by regulated institutions rather than competing with them, and it defers the
MiCA question until there is a concrete product that needs a token - at which point option B can be
re-opened with a lawyer and a classification memorandum rather than with a code change.

If option A is chosen, the concrete follow-up is small and mechanical:

1. Add an explicit "UVO issues no asset" statement to `spec/economy/monetary-models.md`.
2. Record it as a numbered decision in `governance/DECISIONS.md` (the repo's decision log).
3. Add the one-line Data Act note to the operator runbook in `docs/limitations.md` or the node README.

All three are documentation edits inside this repository; none changes the protocol.
