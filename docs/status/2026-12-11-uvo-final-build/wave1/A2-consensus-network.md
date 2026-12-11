# A2 — Consensus / network honesty & consistency audit (Wave 1, read-only)

**Repo:** `E:\gh\uvo` · **Branch:** `main` · **HEAD:** `86d3929` (`86d39297a16e`) · `git status --porcelain` = **0 lines (clean)** — VERIFIED.
**Scope:** the consensus/network layer as it relates to the chosen finish line
(*Genesis-complete + Standard-Ready for the frozen vector set*). Consensus
(UVO-0007) and the network layer (UVO-0008) are specified-not-built and are OUT
of the Genesis finish line — but the repo must say so precisely and consistently.

**Bottom line.** There is **no consensus / network / P2P / discovery / sync code
anywhere** (VERIFIED by grep, §1). The registry **build** axis (`not built` for
UVO-0007/UVO-0008) is **correct** (§4). But the repo has a **drift problem in the
opposite direction from the usual one**: four places *under-claim* by saying
`apps/uvo-node` "does not exist"/"is not implemented", when it **does** exist as a
local, loopback-only wrapper. That is a contradiction with `apps/uvo-node/README.md`,
`governance/LEVELS.md` §5 and `docs/00-master-plan.md`, all of which say the node
is a *local* service, not a network node. Nothing over-claims a live network or
consensus. The required edits are in §3 (copy-paste ready).

---

## 1. VERIFIED — no consensus / network / P2P / discovery / sync code

Commands run from `E:\gh\uvo` (ripgrep):

```
=== A: network APIs in Rust crates + apps/uvo-cli ===
rg -n -g '*.rs' 'TcpListener|TcpStream|UdpSocket|std::net|tokio|async-std|reqwest|hyper|axum|SocketAddr|libp2p|quinn|rustls|\btonic\b' crates apps/uvo-cli
(no matches - exit 1)

=== B: network crates in Cargo.lock ===
rg -n '^name = "(tokio|hyper|reqwest|axum|libp2p|quinn|rustls|tonic|async-std|ureq|socket2)"' Cargo.lock
(no matches - exit 1)

=== C: socket / HTTP use in uvo-node ===
rg -n 'listen|createServer|http|net|socket|connect|bind' apps/uvo-node/src/server.mjs
10:// docs/limitations.md). This process is single-writer, binds to loopback by
22:import { createServer } from 'node:http';
40:  'Local experimental service. Not a UVO network node: the Genesis phase has no '
165:  const url = new URL(req.url ?? '/', `http://${req.headers.host ?? 'localhost'}`);
179:      network: false,
241:const server = createServer((req, res) => {
255:server.listen(PORT, HOST, () => {
```

**Reading (VERIFIED).**
- **A** → zero network APIs in any Rust crate or in `apps/uvo-cli`. No `std::net`,
  no async runtime, no HTTP client/server crate.
- **B** → `Cargo.lock` contains **no** network dependency (no tokio/hyper/reqwest/
  axum/libp2p/quinn/rustls/socket2). The workspace (`Cargo.toml` members =
  `crates/*`, `apps/uvo-cli`) has no transport crate. VERIFIED.
- **C** → the only socket in the whole tree is `apps/uvo-node/src/server.mjs`:
  `node:http` `createServer(...).listen(PORT, HOST)` with `HOST` default
  `127.0.0.1` (server.mjs:18,30). It is a **loopback HTTP wrapper** that shells
  out to the `uvo` CLI.
- The broad grep for `consensus|p2p|peer|discovery|libp2p|TcpListener|...`
  (301 matches / 57 files) was examined: **every match is prose** (spec text,
  docs, READMEs, comments, research notes, `site/pnpm-lock.yaml` `peerDependencies`,
  a `quick-error` crate name). No consensus/P2P implementation exists. VERIFIED.

**`apps/uvo-node` is a local, non-network wrapper — VERIFIED** by reading
`apps/uvo-node/README.md` (`> **This is not a UVO network node.** … no consensus,
no peer-to-peer transport, no discovery and no synchronisation … single-writer
… no authentication and no TLS. Do not expose it beyond localhost.`) and
`apps/uvo-node/src/server.mjs` (`// IT IS NOT A UVO NETWORK NODE.`, `KIND =
'experimental-local-service'`, `/health` returns `network:false, consensus:false,
p2p:false`).

---

## 2. Registry title says "research note" — and the doc is actually normative

- `spec/registry.json:90-94` (UVO-0008): `"title": "Network foundation (research
  note; not built)"`, `"status": "specified"`, `"build": "not built"`.
- The document's own front-matter (`spec/consensus/network.md:4-5`) says:
  *"specified, not built — this document is a complete normative specification of
  the network layer"* and *"Normative: yes — normative for any peer that claims
  UVO network conformance."*

**Verdict — VERIFIED.** The status is **`specified`** (correct, not `draft`; there
is no `draft` anywhere in the registry — every entry is `specified` or
`implemented`). But the word **"research note" is a mischaracterisation**: a
document that states its own status as *specified* and is *normative* (RFC 2119
MUST/MUST NOT rules) is a specification, not a research note. It also **conflicts
with `spec/README.md:20`**, which calls the same doc *"Network foundation
(specified; not built)"*. → recommend dropping "research note" (§3, Edit 7–9).

---

## 3. EXACT text edits (current → proposed)

> These are the edits that make the repo honest and internally consistent with
> `apps/uvo-node/README.md`, `governance/LEVELS.md` §5 and the master plan. The
> **direction of the error is under-claiming `apps/uvo-node`'s existence**, not
> over-claiming a network. Nothing here adds a network.

### Edit 1 — `docs/limitations.md:41-42` (the root stale claim)

**Current:**
```
- **No network.** No P2P transport, no discovery, no synchronisation, no
  partition protection. `apps/uvo-node` is not implemented in this phase.
```
**Proposed:**
```
- **No network.** No P2P transport, no discovery, no synchronisation, no
  partition protection. `apps/uvo-node` is a local, unauthenticated wrapper over
  the CLI — a service that binds loopback HTTP, **not** a network node (see
  `apps/uvo-node/README.md`).
```

### Edit 2 — `spec/consensus/network.md:4`

**Current (sentence 2):**
```
... There is no transport, no discovery, no synchronisation and no partition
protection. `apps/uvo-node` does not exist; the only application is `apps/uvo-cli`.
```
**Proposed:**
```
... There is no transport, no discovery, no synchronisation and no partition
protection. The only application is `apps/uvo-cli`; `apps/uvo-node` exists but is
a local, loopback-only wrapper over the CLI, **not a network node**.
```

### Edit 3 — `spec/consensus/network.md:240-241` (the "no `apps/uvo-node`" bullet)

**Current:**
```
- the only application is a CLI (`apps/uvo-cli`);
- there is no `apps/uvo-node`.
```
**Proposed:**
```
- the only application is a CLI (`apps/uvo-cli`);
- `apps/uvo-node` exists, but only as a local loopback HTTP wrapper over the CLI —
  it is **not** a network node (it opens no transport, discovers no peer and runs
  no consensus).
```

### Edit 4 — `spec/consensus/network.md:245-246` (the quoted limitations block — keep it verbatim with Edit 1)

**Current:**
```
> *No network. No P2P transport, no discovery, no synchronisation, no partition
> protection. `apps/uvo-node` is not implemented in this phase.*
```
**Proposed:**
```
> *No network. No P2P transport, no discovery, no synchronisation, no partition
> protection. `apps/uvo-node` is a local, unauthenticated wrapper over the CLI —
> a service that binds loopback HTTP, not a network node.*
```

### Edit 5 — `spec/consensus/network.md:400-401` (the §15 code map)

**Current:**
```
| The only application | `apps/uvo-cli` | built |
| Node application | `apps/uvo-node` | **not built** |
```
**Proposed:**
```
| The CLI application | `apps/uvo-cli` | built |
| `apps/uvo-node` | local loopback HTTP wrapper (not a network node) | built |
| Network node application | (none) | **not built** |
```

### Edit 6 — `spec/interoperability/cross-domain-finality.md:4`

**Current (clause):**
```
... No per-domain finality proof, no finality bulletin, no cross-domain
duplication guard and no cross-domain move instruction exist in the reference
implementation. `apps/uvo-node` is not implemented, there is no network and no
consensus, ...
```
**Proposed (clause):**
```
... No per-domain finality proof, no finality bulletin, no cross-domain
duplication guard and no cross-domain move instruction exist in the reference
implementation. `apps/uvo-node` is a local wrapper, not a network node, and there
is no network and no consensus, ...
```

### Edit 7 — `spec/registry.json:91` (drop "research note", align with spec/README.md)

**Current:**
```json
      "title": "Network foundation (research note; not built)",
```
**Proposed:**
```json
      "title": "Network foundation (specified; not built)",
```
> This makes the registry title byte-identical to `spec/README.md:20`. Do **not**
> change `"status": "specified"` or `"build": "not built"` — both are correct.

### Edit 8 — `docs/02-parallel-build-plan.md:48`

**Current (cell):**
```
UVO-0008 network (research note for now; not built in Genesis)
```
**Proposed (cell):**
```
UVO-0008 network (specified; not built in Genesis)
```

### Edit 9 — `site/src/content/docs/specifications.mdx:23` (stale site table)

**Current row:**
```
| UVO-0008 | `consensus/network.md` | Network foundation (research note; not built) | not built |
```
**Proposed row (same column semantics as the rest of the hand-written table, i.e. status):**
```
| UVO-0008 | `consensus/network.md` | Network foundation (specified; not built) | specified |
```
> **Broader drift (flag, not a consensus issue):** this hand-written table is
> **stale** — it shows `UVO-0000/0001/0001b/0011/0018b` as `draft` (the registry
> says `specified`), and its "State" column mixes the *status* axis (rows 1–10)
> with the *build* axis (UVO-0008/0012/0015/0018). It is **not** generated:
> `site/scripts/gen-status.mjs` only emits `invariants-status.mdx` and
> `conformance-results.mdx`. Recommend regenerating/fixing the whole table from
> `spec/registry.json`, but that is a site-drift task, out of this audit's scope.

### Edit 10 — `site/src/content/docs/limitations.mdx:44-45` (mirror of Edit 1)

**Current:**
```
- **No network.** No P2P transport, no discovery, no synchronisation, no partition
  protection. `apps/uvo-node` is not implemented in this phase.
```
**Proposed:**
```
- **No network.** No P2P transport, no discovery, no synchronisation, no partition
  protection. `apps/uvo-node` is a local, unauthenticated wrapper over the CLI — a
  service that binds loopback HTTP, not a network node.
```

---

## 4. Registry build axis — is `not built` correct?

**YES — VERIFIED, no change needed.**

| Spec | registry build | VERDICT |
|---|---|---|
| UVO-0007 (finality/conflict resolution) — `spec/registry.json:76-80` | `not built` | **correct** — no consensus/conflict-resolution code exists (grep A/B clean) |
| UVO-0008 (network foundation) — `spec/registry.json:90-94` | `not built` | **correct** — no transport/discovery/sync/partition-protection code exists (grep A/B clean); `apps/uvo-node` is a local wrapper, not a network node |

`"status": "specified"` for both is also correct (normative text complete, code
absent). The only registry change is the **title** (Edit 7). The two-axis model
(`docs/decisions/0003-registry-status-axes.md`) is applied correctly here.

---

## 5. B-gaps verdicts — OUT of the Genesis finish line, with the one-line reason

**Genesis finish line = Genesis-complete + Standard-Ready for the frozen vector
set.** None of the four rows below is required by that line. Each is OUT, with the
exact one-liner to record:

- **G-S1 — UVO-0008 network layer (transport, discovery, sync, partition
  protection).**
  `OUT of the Genesis finish line — the network layer is G7 (`docs/00-master-plan.md`
  §5), deliberately sequenced after G1–G6; Genesis is a single-writer local engine
  and the frozen vector set exercises no network. Registry `build: not built` is correct.`

- **G-S2 — UVO-0007 finality / conflict resolution (no consensus).**
  `OUT of the Genesis finish line — conflict resolution needs >1 writer and a
  network; Genesis has exactly one writer, so there is no conflict to resolve
  (`spec/consensus/finality.md` §5). Registry `build: not built` is correct.`

- **G-I1 — `apps/uvo-node` as a real network node.**
  `OUT of the Genesis finish line — a real peer requires G-S1 (transport) and G-S2
  (consensus); today `apps/uvo-node` is a local, loopback-only CLI wrapper, not a
  network node (`apps/uvo-node/README.md`), which is exactly what Genesis needs.`

- **G-D6 / G-D7 — trust-model profiles (bank/federated/public) and threat-model
  bridge-class mitigations.**
  `OUT of the Genesis finish line — the bank/federated/public trust profiles and
  every bridge-class threat mitigation are specified-not-built, layered on the
  network/consensus (G-S1/G-S2) and cross-domain finality (UVO-0015); Genesis
  builds only the local single-writer profile (`docs/trust-model.md`,
  `docs/threat-model.md`).`

---

## 6. Consistency checklist (what the four accurate files already say)

These are **already correct** and are the anchor the stale files must be aligned to:

- `apps/uvo-node/README.md` — "This is not a UVO network node … no consensus …
  no peer-to-peer transport, no discovery and no synchronisation."
- `governance/LEVELS.md` §5 (Distributed Ready = **Not met**) and §6
  (Interoperability Ready = **Not met**) — correct, unchanged.
- `docs/00-master-plan.md` §2 — "UVO Consensus | NO (local only)", "UVO Network |
  NO"; §5 G7 "(Bring in consensus only AFTER G1–G6 are solid)".
- `docs/limitations.md` §"Consensus, network, settlement" — "No consensus… No
  network…" (only the `apps/uvo-node` sentence is stale → Edit 1).

`docs/limitations.md`, `governance/LEVELS.md` (levels 5/6) and `spec/registry.json`
(build axis) are otherwise **already honest and internally consistent**; only the
`apps/uvo-node` phrasing and the "research note" label deviate.

---

## 7. Fix plan (Wave-N handoff — apply §3, then re-gate)

1. Apply Edits **1–10** in §3 (five files + two mirrors: `docs/limitations.md`,
   `spec/consensus/network.md`, `spec/interoperability/cross-domain-finality.md`,
   `spec/registry.json`, `docs/02-parallel-build-plan.md`,
   `site/src/content/docs/specifications.mdx`, `site/src/content/docs/limitations.mdx`).
2. Re-gate (unchanged by these doc edits, but required by "done"):
   `node scripts/check-spec-status.mjs` (expect `PASS — 19 document(s), none draft`),
   `node E:\gh\standard\bin\codwen.mjs check --root .`,
   `node scripts/check-ledger.mjs`.
3. Optional follow-up (out of scope here): regenerate the hand-written
   `site/src/content/docs/specifications.mdx` table from `spec/registry.json` so
   the site cannot drift on either axis.

**Still open (named):** the tracker `docs/UVO.md` WP-9 note says the site DNS
record `uvo.apps.codwen.com` does not exist (owner/access item) — unrelated to
this audit; and the site specifications-table drift (§3 Edit 9 note).
