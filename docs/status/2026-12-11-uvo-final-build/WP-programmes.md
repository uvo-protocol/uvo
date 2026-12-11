# WP programmes — the residual work, closed as decisions (2026-12-11)

Five rows of the UVO programme (the ledger `docs/UVO.ledger.jsonl`, viewed as
`docs/UVO.md` / `docs/UVO.csv`) were carried as open work. Each is now **closed as
a decision**: a governance record names what exists, what does not, and the exact
condition a future round executes. This page is the index; the records under
`docs/decisions/` are the normative source.

| Row | Original title | Governing decision | What is now BUILT | The exact condition that would close it | Who holds it | Tracker id |
|---|---|---|---|---|---|---|
| **WP-2** | Complete UVO-0012 atomic exchange and settlement (currently build=partial) | **GD-0013** (`docs/decisions/0013-escrow-and-conditional-settlement.md`) | `crates/uvo-escrow` — escrow and conditional settlement as a protocol layer over the instruction set (SR-14..SR-20). The atomic *local* exchange half was already built (`EXCHANGE`/`SWAP`, kind 10, GD-0006). | A per-domain finality proof a counterparty can verify (SR-11), so cross-domain escrow and settlement into an external rail become expressible. | an engineering slice (needs WP-7's consensus and UVO-0015) | WP-2 |
| **WP-7** | Networked prototype: UVO-0008 network foundation + UVO-0007 finality/conflict resolution | **GD-0012** (`docs/decisions/0012-network-prototype.md`) | `crates/uvo-net` — a loopback-only, in-process prototype of one ordering round. UVO-0008's own network (transport, discovery, synchronisation, partition protection) is **nothing**. | A conforming peer: authenticated transport, discovery, synchronisation and partition protection, plus **one named protocol and its proof** (UVO-0007 §4). | an engineering slice | WP-7 |
| **WP-8** | Security hardening: hardware key protection and an operated key-transparency log | **GD-0014** (`docs/decisions/0014-security-programme.md`) | The **durability half** only: `uvo-storage` (atomic state replacement, commitment-verified open, exclusive single-writer claim, `break_lock`). Of the three conditions, **none**. | (1) A third-party cryptographic audit of the named scope; (2) hardware key protection; (3) an operated key-transparency log with a co-signing witness. | auditor (1), an engineering slice (2), an operator (3); the audit row is owner-gated | WP-8 |
| **WP-9** | Real domain and name: uvo.apps.codwen.com configured, trademark collision assessed | **GD-0015** (`docs/decisions/0015-name-stays-provisional-and-the-site-address.md`) | The site address `https://uvo.apps.codwen.com` is configured in the site build (`site/astro.config.mjs`), but its DNS record does **not** exist, so the host is not reachable. The name clearance is **not** done. | A trademark attorney's clearance of "UVO" in Nice classes 9/36/42 (OWN-1), on a reading that includes the registers this search could not reach (USPTO, WIPO). | counsel (clearance), owner (coexist vs rename; the DNS record needs a credential with `dns:write`, which no credential on this machine carries — measured, see the status table below) | WP-9 |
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
| **WP-7** | **engineering, dormant** — `crates/uvo-net` is a loopback-only prototype, never deployed | one named consensus protocol with its proof, plus authenticated transport, discovery, synchronisation and partition protection | an engineering programme the owner funds |
| **WP-8** | **owner / external** — only the durability half closed (`uvo-storage`) | (1) a third-party cryptographic audit, **not commissioned**; (2) hardware key protection; (3) an operated key-transparency log with a co-signing witness | the owner (commissioning the audit), an engineering slice (hardware key), an operator (the log) |
| **WP-9** | **owner / counsel** — the site address is configured in `site/astro.config.mjs`; the DNS record does **not** exist (`Resolve-DnsName` answers "DNS name does not exist") | a credential that can write `codwen.com` DNS: the Brivio OAuth session in `~/.brivio/config.json` carries **no `dns:read`/`dns:write`**, and the `wrangler` Cloudflare session carries only `zone:read` and expired 2026-11-11 | the owner: a Brivio session/key with `dns:write`, or a Cloudflare token with Zone → DNS → Edit, or creating the record in the console; the trademark clearance is counsel's (OWN-1) |
| **WP-10** | **counsel / owner** — deliberately nothing: no coin, no policy, no validator set | a MiCA classification of a described future unit (GD-0002's precondition) and a monetary policy chosen with counsel | counsel (classification), the owner (the policy) |

The two engineering rows above (WP-2, WP-7) are dormant by decision, not stalled:
GD-0012 records that no order of work is committed to, and a prototype is not a
commitment to build a network. The two rows held by the owner (WP-8) and by
owner/counsel (WP-9, WP-10) cannot be advanced from this repository at all — the
one mechanical step that *could* have been taken from here, creating the DNS
record, is refused for the reason named in the WP-9 cell.
