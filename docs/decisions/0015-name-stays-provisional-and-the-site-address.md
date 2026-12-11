# GD-0015 — The name stays provisional; the site address is `uvo.apps.codwen.com`

- **ID:** GD-0015 (see `../../governance/DECISIONS.md`)
- **Date:** 2026-12-11
- **Status:** accepted
- **Decided by:** owner (2026-12-11), recorded by the agent
- **Affects:** `../../governance/DECISIONS.md` (D8, OWN-1),
  `../../docs/legal/trademark-search-OWN-1.md`, `../../docs/limitations.md`,
  `../../README.md`, `../../site/astro.config.mjs` and `../../site/README.md`

## Decision

**The name "UVO" stays provisional.** Decision **D8** stands: "UVO" is a working
name until legal clearance, and the documentation site uses a Codwen-managed
address rather than a canonical domain.

**The site address is `https://uvo.apps.codwen.com`.** It is configured in
`site/astro.config.mjs`, but its DNS record does **not** exist — the host is not
reachable and nothing is published there: `Resolve-DnsName uvo.apps.codwen.com`
answers "DNS name does not exist". The `codwen.com` zone is served by Cloudflare
(`bonnie.ns.cloudflare.com`, `joaquin.ns.cloudflare.com`).

**Why the agent cannot create it — measured on 2026-12-11, not assumed.** Two
credentials exist on the machine and neither can write this record:

1. `~/.brivio/config.json` holds an OAuth session (issuer `https://brivio.ro`).
  Its granted scopes are `openid profile offline_access contacts:read/…:write
  invoices:… expenses:… modules:read efactura:read efactura:submit
  accounting:read payments:… documents:… assistant:… account:…` — **no
  `dns:read` and no `dns:write`**, so `brivio dns zones` cannot answer and
  `POST /dns/zones/{id}/records` would be refused (`403 SCOPE_REQUIRED`).
2. The `wrangler` Cloudflare session (`…\xdg.config\.wrangler\config\
  default.toml`) carries only `zone:read` — no `dns_records:write` — and
  expired on 2026-11-11.

Creating the record therefore needs one of: a Brivio session or key that
**carries `dns:write`** (a `brivio login --device` whose grant includes the DNS
module, or `brivio api-keys create --scopes dns:write` from such a session), a
Cloudflare API token with **Zone → DNS → Edit** for `codwen.com`, or the owner
creating it in the console.

**The premise of OWN-1 could NOT be verified.** A search of the public registers
on 2026-12-11 found **no** Kia "UVO" mark in Nice classes 9/36/42:

- the only **exact** "UVO" mark EUIPO returned is **W01808367** (trade mark
  1808367), an international registration, in **class 34** — and it is **removed
  from the register** (owner VERANO IP, LLC);
- classes **9 and 42** are crowded with `...UVO...` marks — **MuVo**, **NUVOLO**,
  **RUVOLUM** and **KUVO** among them — and class **36** showed none;
- the **USPTO** and **WIPO** registers were unreachable to a non-browser client
  and are recorded **UNVERIFIED**.

Because a register reading is what a clearance decision needs, and the reading
above neither confirmed nor refuted the collision, **OWN-1 stays OPEN**. It is
re-stated here with this evidence rather than closed.

## Why this shape

**The alternative considered and rejected was recording the collision as
established.** The Kia collision was a **2026-12-07 research note**, not a
register reading — and it is repeated as fact in `README.md` and in the D8 row of
`governance/DECISIONS.md`. Re-stating it as settled would be exactly the mistake
this record must not make: a brand decision would rest on an unverified premise.
The honest state is that the name is provisional, the address is set, and the
clearance question is open on the evidence.

## What this decision does NOT change

- It does **not** clear, register or abandon the name; that is a trademark
  attorney's call and the owner's decision (OWN-1).
- It does **not** make the site address canonical; it is a Codwen-managed
  subdomain to be replaced when a domain is chosen.
- It does **not** reach the registers it could not query (USPTO, WIPO, TMview).

## Evidence

- `docs/legal/trademark-search-OWN-1.md` — the register readings and the
  UNVERIFIED tags, dated 2026-12-11.
- `site/astro.config.mjs` (`site: 'https://uvo.apps.codwen.com'`) and
  `site/README.md`.
- `governance/DECISIONS.md` — D8 (provisional) and OWN-1 (open — owner).
