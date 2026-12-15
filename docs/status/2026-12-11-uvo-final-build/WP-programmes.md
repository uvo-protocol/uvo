# WP programmes — the residual work, closed as decisions (2026-12-11)

Five rows of the UVO programme (the ledger `docs/UVO.ledger.jsonl`, viewed as
`docs/UVO.md` / `docs/UVO.csv`) were carried as open work. Each is now **closed as
a decision**: a governance record names what exists, what does not, and the exact
condition a future round executes. This page is the index; the records under
`docs/decisions/` are the normative source.

| Row | Original title | Governing decision | What is now BUILT | The exact condition that would close it | Who holds it | Tracker id |
|---|---|---|---|---|---|---|
| **WP-2** | Complete UVO-0012 atomic exchange and settlement (currently build=partial) | **GD-0013** (`docs/decisions/0013-escrow-and-conditional-settlement.md`) | `crates/uvo-escrow` — escrow and conditional settlement as a protocol layer over the instruction set (SR-14..SR-20). The atomic *local* exchange half was already built (`EXCHANGE`/`SWAP`, kind 10, GD-0006). | A per-domain finality proof a counterparty can verify (SR-11), so cross-domain escrow and settlement into an external rail become expressible. | an engineering slice (needs WP-7's consensus and UVO-0015) | WP-2 |
| **WP-7** | Networked prototype: UVO-0008 network foundation + UVO-0007 finality/conflict resolution | **GD-0012** (`docs/decisions/0012-network-prototype.md`), **GD-0019** (`docs/decisions/0019-hotstuff.md`) | `crates/uvo-net` (a loopback-only prototype of one ordering round) plus a **conforming-peer foundation** `crates/uvo-transport` (peer authentication NR-1..NR-8, canonical framing NR-9..NR-12, synchronisation NR-13..NR-16, a **static** peer list, the typed refusals R-1..R-11), a deterministic in-process model of the **named** protocol's commit rule `crates/uvo-hotstuff` (**HotStuff**, GD-0019), and two bounded TLA+ models (`formal/tla/UvoHotstuff.tla`, `formal/tla/UvoPartition.tla`). A deployed network is still **nothing**. | A conforming peer on a real (non-loopback) transport: mutual authentication over a socket, discovery beyond a static list, synchronisation over a wire and partition protection beyond a model -- plus the full HotStuff protocol (pipelining, view change, responsiveness) with its proof. (UVO-0007 §4's "one named protocol and its proof" is now MET by GD-0019 plus the bounded model.) | an engineering slice | WP-7 |
| **WP-8** | Security hardening: hardware key protection and an operated key-transparency log | **GD-0014** (`docs/decisions/0014-security-programme.md`) | The **durability half** only: `uvo-storage` (atomic state replacement, commitment-verified open, exclusive single-writer claim, `break_lock`). Of the three conditions, **none**. | (1) A third-party cryptographic audit of the named scope; (2) hardware key protection; (3) an operated key-transparency log with a co-signing witness. | auditor (1), an engineering slice (2), an operator (3); the audit row is owner-gated | WP-8 |
| **WP-9** | Real domain and name: uvo.apps.codwen.com configured, trademark collision assessed | **GD-0015** (`docs/decisions/0015-name-stays-provisional-and-the-site-address.md`) | The site address `https://uvo.apps.codwen.com` is configured in the site build (`site/astro.config.mjs`) **and is live since 2026-12-11**: Cloudflare serves a proxied `CNAME uvo.apps → uvo-8v0.pages.dev`, the origin is a Cloudflare Pages project `uvo` holding the static build, and the address answers `200` over HTTPS (`301` from `http://`). The name clearance is **not** done. | A trademark attorney's clearance of "UVO" in Nice classes 9/36/42 (OWN-1), on a reading that includes the registers this search could not reach (USPTO, WIPO). | counsel (clearance), owner (coexist vs rename — the address itself is live; creating its record needed the owner's own dashboard session, because no credential on this machine carries `dns:write`, measured below) | WP-9 |
| **WP-10** | OWNER DECISION: monetary policy (UVO-0011, no policy chosen) + MiCA classification | **GD-0016** (`docs/decisions/0016-monetary-policy-deliberately-unchosen.md`) | **Nothing** — no monetary policy and no coin, deliberately (the GD-0002 precondition is not met). | A MiCA classification of a described future unit (GD-0002's precondition) **and** a monetary policy chosen with counsel. | counsel (classification), owner (the policy) | WP-10 |

## How to read this

A programme row is closed by a **recorded decision plus the work the decision
commits to** — not by the row's title being done. Each row above is closed **as a
decision**: the governing record states what is built, what is not, and why the
remainder belongs to a later programme. Columns (c)–(e) are the exact **condition**
a future round executes and **who holds it**; they are not work carried in this
round, and they are not defects. A row whose condition is held by the owner, by
counsel or by an auditor is outside this repository by design; a row whose
condition is an engineering slice waits on the programme it depends on (WP-2 on
WP-7, and WP-7 on the network itself). No row here names deferred work as a plan:
each states a fact — what exists today — and the exact event that would change it.

## State of each condition, measured 2026-12-11 (nothing here is a plan)

One line per row: what exists, what is missing, who unblocks it. Each line was
re-checked on 2026-12-11, and the blocker names the exact thing that is absent —
not a category.

| Row | Status today | The absent thing, exactly | Who unblocks it |
|---|---|---|---|
| **WP-2** | **engineering, dormant** — the built half is in `crates/uvo-escrow` and `spec/interoperability/settlement.md` §2.4 | the SR-11 per-domain finality proof a counterparty can verify; it depends on WP-7, which does not exist | an engineering slice, after WP-7 |
| **WP-7** | **engineering, advanced but not deployed** — GD-0019 names **HotStuff**, `crates/uvo-transport` is a conforming-peer foundation and `crates/uvo-hotstuff` + two TLA+ models cover the commit rule; nothing is deployed | a real (non-loopback) transport with mutual authentication over a socket, discovery beyond a static list, wire synchronisation, partition protection beyond a model, and the full HotStuff protocol (pipelining, view change, responsiveness) with its proof | an engineering programme the owner funds |
| **WP-8** | **owner / external** — only the durability half closed (`uvo-storage`) | (1) a third-party cryptographic audit, **not commissioned**; (2) hardware key protection; (3) an operated key-transparency log with a co-signing witness | the owner (commissioning the audit), an engineering slice (hardware key), an operator (the log) |
| **WP-9** | **owner / counsel** — the address is configured in `site/astro.config.mjs` **and is live**: the zone carries `CNAME uvo.apps → uvo-8v0.pages.dev` (proxied) and the host answers `200` over HTTPS (measured 2026-12-11). The DNS half is **done** | a trademark attorney's clearance of "UVO" in Nice classes 9/36/42 on a reading that includes USPTO and WIPO (OWN-1). Creating the record itself needed no credential from the machine — the Brivio OAuth session has **no `dns:read`/`dns:write`** and the `wrangler` session has only `zone:read` and expired 2026-11-11 — so it was created in the owner's own Cloudflare dashboard session | counsel (clearance), the owner (coexist vs rename) |
| **WP-10** | **counsel / owner** — deliberately nothing: no coin, no policy, no validator set | a MiCA classification of a described future unit (GD-0002's precondition) and a monetary policy chosen with counsel | counsel (classification), the owner (the policy) |
| **OWN-1** | **counsel** — open and unadvanced: a reading of the public registers found **no** Kia "UVO" mark in Nice classes 9/36/42, but classes 9 and 42 are crowded with `…UVO…` marks, and USPTO/WIPO were unreachable to a non-browser client (recorded **UNVERIFIED**) | a trademark attorney's clearance opinion on a complete register reading; the evidence gathered so far is `docs/legal/trademark-search-OWN-1.md` | counsel (the opinion); the coexist-versus-rename choice is the owner's |

## The prepared package for each external condition (2026-12-13)

Each condition that a third party acts on now has the artifact that third party
works from, so the condition is **commissionable** rather than only named. A
package is an input, not an outcome: **no clearance is held, no audit is
commissioned and no classification is made**.

| Condition | The package | Who acts on it |
|---|---|---|
| **OWN-1** — clearance of the name | `docs/legal/counsel-brief-OWN-1.md` — the ask, the scope of search required, the evidence already in hand, what a usable opinion must contain and what the repository does with it | counsel (the opinion); the owner records the outcome and closes OWN-1 |
| **WP-8 (1)** — the cryptographic audit | `docs/audit-scope.md` — the named scope with the property asked of each component, the out-of-scope list, the threat claims to falsify, the inputs handed over and what the report must contain; it also carries the **acceptance criteria** for conditions (2) and (3) | the owner commissions the audit (OWN-5); an engineering slice delivers the hardware key; an operator runs the log (OWN-6) |
| **WP-10** — the MiCA classification | `docs/legal/mica-unit-description.md` — the per-unit description a classification attaches to, each field mapped to the gate it feeds; the article text stays in `docs/legal/mica-classification-brief.md` | the issuer supplies a described unit; counsel classifies it; the owner chooses the policy |
| **OWN-5 / OWN-6** — the two engagements those conditions prepare | `docs/status/2026-12-13-own-5-and-own-6-decision-input.md` — the decision input: the **hybrid-signature constraint** that decides which platform can carry the key, the signer seam (**delivered 2026-12-13**: `DeviceSigner` in `crates/uvo-hide/src/lib.rs`, the three entry points widened to it, and the two negative tests, none of which makes a device-backed path exist), the candidate platform classes each with the one question it must answer (a cited source for one, the rest marked as open questions), what the audit engagement still needs, and what an operated log with a witness must satisfy | the owner decides the platform and commissions the audit (OWN-5); an operator takes on the log (OWN-6) |

Nothing in these documents asserts that a condition is met, and none of them
moves `governance/LEVELS.md`: level 7 (Security Ready) still requires all three
WP-8 conditions, and level 9 still requires OWN-1 and OWN-4.

The two engineering rows above (WP-2, WP-7) stay **open**: GD-0012 commits to no
programme, and a prototype (now with a **named protocol** and a bounded model,
GD-0019) is still not a commitment to build and deploy a network. The rows held by
the owner (WP-8), by
owner/counsel (WP-9, WP-10) and by counsel (OWN-1) cannot be advanced from this
repository. WP-9's one mechanical step — creating the DNS record — was taken on
2026-12-11 in the owner's own Cloudflare dashboard session, because no credential
on this machine carries `dns:write`; the address now serves the site, and what
remains on that row, and on OWN-1, is counsel's clearance.
