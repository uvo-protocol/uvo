# 0018 - The private-cash programme is a separate repository, and its six axes are decided

Row: `GD-0018` in `../../governance/DECISIONS.md` (2026-12-13, accepted; owner
decision of the same day).

## The decision

The owner asked for a digital cash system that is better than Bitcoin,
post-quantum by design and private beyond the state of the art, with client
applications on every desktop and mobile platform. The decisions taken in
response, all on 2026-12-13:

1. **The programme lives in a separate repository** (`E:\gh\uvocash`) that
   consumes this specification. UVO stays a specification, and its own rule that
   this implementation issues nothing stands unchanged.
2. **The anonymity mechanism is a hybrid**: blind-signature ecash (Chaumian) for
   payments, and a shielded pool for settlement.
3. **The settlement layer is a fee-less block lattice**: per-account chains,
   per-transaction proof of work as the price of spam, representative voting for
   confirmation, and no global fee market.
4. **Privacy is recoverable**: private by default, with a voluntary,
   per-disclosure disclosure path. This was recorded as an agent recommendation
   and accepted by the owner.
5. **Identity is an optional, unlinkable credential** (Chaum-style), never an
   account.
6. **The client surfaces are built in parallel**, with the store-account
   registration started first because it has lead times; the technical critical
   path is core -> testnet -> wallet -> clients.

Each of the six carries its own numbered record in the programme's own decision
log (`E:\gh\uvocash\docs\decisions\0001`..`0006`), with the cost each one admits.

## Why it is a separate repository

A deployment living inside a standard destroys the reading that keeps the
standard auditable: a reader can no longer tell what UVO requires from what one
implementation does, and this repository's rule that it issues nothing would have
to be rewritten to make room for a coin. The separation costs one more repository
to maintain and is the cheaper of the two costs by a wide margin.

## The evidence this rests on

Commissioned here, committed here, and cited by the programme: seven research
files under `research/2026-12-13-*.md` (Monero and the privacy frontier;
post-quantum ledger cryptography; consensus and scaling; EU regulation for
privacy assets; the client surface and store policies; the pre-Bitcoin lineage
and the features worth subsuming; fee-less designs and the two local archives,
which turned out to hold nothing reusable), and the decision input
`docs/status/2026-12-13-privacy-currency-programme-decision-input.md`.

Three of those measurements are what make the decisions consequential rather than
stylistic: a post-quantum signature makes a transaction about 39 to 55 times
larger than Ed25519, which is why the settlement layer has no global block-size
race; Monero's own research lab published that the realised anonymity set at ring
size 16 is well below its nominal size and the project is replacing rings
entirely, so "superior to Monero" is a moving target; and Regulation (EU)
2023/1114 Article 76(3) together with Regulation (EU) 2024/1624 Article 79
is what turned the privacy axis into a design decision between absolute and
recoverable privacy rather than a preference.

## What this does not decide

- It does not commission anything, deploy anything, or issue anything. No coin
  exists, no network is deployed, no custody is offered and no service is
  operated.
- It does not settle the developer/issuer/operator line, which is counsel's:
  `E:\gh\uvocash\docs\legal\counsel-brief.md` asks the questions and nothing here
  answers them.
- It does not promise that any store will accept an application, and it does not
  name a production cryptographic group, a threshold-signature construction, or a
  post-quantum blind signature -- the last of which is named as an open question
  in the programme's own specification and threat model.

## References

- `../../research/2026-12-13-monero-and-privacy-frontier.md` and the six sibling
  research files under `../../research/`.
- `../status/2026-12-13-privacy-currency-programme-decision-input.md` - the six
  axes with the property each option protects and what it costs.
- `E:\gh\uvocash\` - the programme: its `README.md`, its six decision records,
  its specification series (`spec/`), its threat model and its two plans.
- `../../docs/UVO.ledger.jsonl` row `WP-11` - the tracker state of the programme.
