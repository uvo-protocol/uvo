# A — Original intent of the UVO project (recovered)

**Question this answers.** What was UVO supposed to become, and what did the owner
originally ask for, so a new chat can finish it?

**Method / evidence base.** Read (VERIFIED) from `E:\gh\uvo`: `AGENTS.md`, `README.md`,
`docs/00-master-plan.md`, `docs/01-research-synthesis.md`, `docs/02-parallel-build-plan.md`,
`docs/03-codwen-integration.md`, `docs/limitations.md`, `docs/glossary.md`, `governance/LEVELS.md`,
`governance/DECISIONS.md`, `spec/registry.json`, `cross-repo-docs/LANDING-BRIEF.md`,
`cross-repo-docs/LANDING-MANIFEST.md`, `research/provenance/README.md`,
`research/provenance/PROMPT-NEW-CHAT.md`, `research/provenance/chatgpt-transcript-predictia-criptomonedelor-2026-12-07.md`,
plus `git log` of the repo (76 commits, first `9f367c3` 2026-12-07 12:57, HEAD `67688af` 2026-12-11 10:20).
Session store: queried with `session_store_sql` (DuckDB) — **the originating sessions are NOT in the
store** (see §0).

Every claim below is tagged **VERIFIED** (I read it / ran it) or **EXPECTED** (inferred).

---

## 0. Where the intent actually lives (and where it does NOT)

- **VERIFIED — the cloud session store does not hold the origin.** Every query that would surface
  the kicking-off conversation returned nothing or only incidental path matches:
  - `turns.user_message LIKE '%UVO%'` → only 9 rows, all unrelated terminal dumps (vitals/brivio/codai paths).
  - `user_message LIKE '%Universal Value Object%'` → 4 rows, all dated **before** 2026-12-07 (2026-12-01, -11-18, -10-19, -08-08) → not the origin.
  - `session_files.file_path LIKE '%uvo%'` → **no rows**.
  - Conservation-proof phrase (`%660 + 300 + 40%`), `%uvo-cli%`, `%Codwen Economic Protocol%` → no rows.
  - Sessions with `cwd LIKE '%uvo%'` / `created_at` in 2026-12-06..10 → **no rows**.
- **VERIFIED — the recoverable origin is three things:**
  1. The **ChatGPT concept conversation** the project started from
     (`research/provenance/chatgpt-transcript-predictia-criptomonedelor-2026-12-07.md`;
     source URL `https://chatgpt.com/c/6b1653f2-c524-83eb-8f6b-267b501d9c16`, extracted 2026-12-07, 34 messages).
  2. The **kickoff build prompt** (`research/provenance/PROMPT-NEW-CHAT.md`), tracked in the repo and
     dated by the provenance README.
  3. **`governance/DECISIONS.md`** — all D1–D10 and OWN-1..4 are dated **2026-12-07** (the research
     synthesis + build date).
- **EXPECTED** — a VS Code chat that pasted the kickoff prompt likely launched the build, but its
  transcript is not in the store (not synced / another device). No session id can be cited for it.

---

## 1. The owner's original request, QUOTED

### 1a. From the concept conversation (owner turns; source URL + extracted 2026-12-07)

These are the owner's own words that define the project. (The transcript labels turns
`👤 Utilizator`; assistant turns are ChatGPT's proposals, not the owner's ask.)

- **Msg #1** — *"Care va fi viitorul criptomonedelor? Care e predicția ta și cu Bitcoin si cu altele?"*
- **Msg #3** — *"Bun, dar nu ar fi mai bine să creez acest nou protocol de la 0?"*
- **Msg #5** — *"Păi eu am lucrat deja la un protocol de identitate și securitate HIDE @GitHub"*
- **Msg #18** — *"https://github.com/orgs/hide-protocol/repositories"*
- **Msg #25** — *"Da, continuă. Ai spus să îl numim UVO?"*

The name and scope were fixed in the assistant reply to #25 (ChatGPT's words, accepted by the owner):
*"UVO — Universal Value Object … UVO Protocol — Universal Value Object Protocol … un standard
universal pentru reprezentarea, proprietatea, verificarea și transferul valorii"* — and *"Cred că
următorul obiectiv ar trebui să fie definirea unui nou standard universal al valorii, nu a unei noi
criptomonede."* (the last sentence is ChatGPT's closing to msg #24, the point the owner accepted at #25).

### 1b. From the kickoff build prompt (`research/provenance/PROMPT-NEW-CHAT.md`, in-repo)

Objective, verbatim (Romanian):
> **construiește complet proiectul UVO — un standard economic open-source, independent, neutru
> monetar și verificabil — pornind de la specificații până la un „UVO Genesis" funcțional, testat,
> verificat formal unde se poate și cu dovezi conformance — și aterizează documentele/deciziile
> necesare în repo-urile surori (HIDE, codai, axiom, standard).**

Its own one-fragment goal ("Obiectivul tău, într-o singură frază") and its non-negotiable
constraints are reproduced in §2/§3.

### 1c. The owner's decisions in `governance/DECISIONS.md` (all dated 2026-12-07 unless noted)

- **D1** — build at `E:\gh\uvo`; reuse HIDE; do not fork it.
- **D2** — Genesis = a local, deterministic engine only.
- **D8** — *"'UVO' stays provisional until legal clearance"* (Kia collision, Nice 9/36/42).
- **D9** — *"No token, no mainnet, no custody in the Genesis phase."*
- **GD-0002 (owner, 2026-12-07, answering the open token question)** — *"The standard **may** define a
  native-asset profile and a permissionless network … The reference implementation in this
  repository still issues nothing, runs no validator set, holds nothing for anyone and deploys no
  network."* (predecessor: *OWN-3*, answered by the owner in the same turn).
- **Still open (owner's call):** OWN-1 (trademark), OWN-2 (domains), OWN-4 (governance composition).

---

## 2. The intended END STATE ("UVO is finished" means) — 5–10 bullets

Sourced from `docs/00-master-plan.md` §0 (Goal + Done-means) and §11 (Definition of Done),
the kickoff `DONE MEANS` list, and `governance/LEVELS.md`. Where these disagree, see §4.

1. **A published, implementation-neutral specification.** Every document in `spec/registry.json`
   is at least `specified` (normative text, no drafts). **VERIFIED** `docs/00-master-plan.md:§0#4`,
   `governance/LEVELS.md` level 2.
2. **A working local deterministic engine + the Genesis experiment.** `uvo genesis` runs end-to-end
   and prints the conservation proof `Alice 660 + Bob 300 + Provider 40 = 1000`
   (**VERIFIED** `docs/limitations.md` "What is demonstrated"). Genesis scenario steps: issue 1000 →
   transfer 300 to Bob → revoked device rejected → delegate "max 50" to an AI agent → agent pays
   provider 40 → double-spend rejected → identity recovered → ownership preserved → conservation holds.
3. **The 20 invariants (INV-01…INV-20)** each with a formal definition + a positive test + a negative
   test + a written status (`docs/invariants-status.md`).
4. **Frozen acceptance AND rejection conformance vectors**, reproduced by **at least two independent
   implementations** (a non-`uvo-*` implementation) — the launch gate
   (`node conformance/harness/run.mjs --require-complete`).
5. **No reinvented crypto:** HIDE is consumed verbatim, pinned `=0.10.0`; UVO adds no primitive.
6. **AI never holds implicit authority:** every authority is a signed, scoped, revocable **mandate**
   enforced by the protocol, not the model (master plan §7; axioms UVO-A08).
7. **Honesty surface:** `docs/limitations.md` states out loud everything NOT proven (unaudited crypto,
   no transparency service, no consensus, no key↔person binding). No "stub/TODO/to-be-completed" in a
   delivered file (`AGENTS.md`).
8. **The standard exists without DEZUX/Codwen** — "UVO exists without DEZUX" is the top of the
   11-level ladder (master plan §11); Codwen is the *first adopter*, never the owner (D10).
9. **Cross-repo integration notes/decisions landed and committed** in HIDE, axiom, standard and codai
   (`cross-repo-docs/LANDING-MANIFEST.md`, declared **landed**).
10. **The product goal, in the owner's frame:** *"a standard universal pentru reprezentarea,
    proprietatea, verificarea și transferul valorii"* — a universal value standard, **not a new
    cryptocurrency** (concept msg #25 / #24).

---

## 3. The promised phases/waves and which are declared done

### Waves (`docs/02-parallel-build-plan.md`) and their declared state

| Wave | Deliverable | Declared state (source) |
|---|---|---|
| **0** Bootstrap (`git init`, licences, Codwen-Standard onboarding, skeleton) | VERIFIED done — repo exists, `codwen` CI job green (`governance/LEVELS.md`) |
| **1** Specification & research (12 writers, UVO-0000…00NN) | **done** — "Specification Ready: **Met**" (`LEVELS.md`); `node scripts/check-spec-status.mjs` → PASS 19 docs, none draft |
| **2** Rust protocol core (11 crates) | **done** — engine implemented (`spec/registry.json` `build: implemented`; `docs/limitations.md` "16 instructions") |
| **3** Genesis + conformance + fuzz + formal + benchmarks | **partial** — Genesis runs; conformance gate holds for the frozen set; `formal/tla` is a **model only** (no refinement proof); fuzz "shallow" (`limitations.md`) |
| **4** SDKs & apps (`sdk/{node,python,go,wasm}`, `apps/uvo-node`, explorer, wallet, `site/`) | **partial** — 4 SDKs exist (commits `6f6bb33`…; "the three SDK runners"); `site/` builds in CI; **`apps/uvo-node` is NOT implemented** (`limitations.md`: "No network … `apps/uvo-node` is not implemented in this phase") |
| **5** Cross-repo landing (HIDE, axiom, standard, codai) | **done** — `LANDING-MANIFEST.md` "Status: landed"; re-landed 2026-12-11 for the sixteen-kind paragraph |

### The 11 readiness levels (`governance/LEVELS.md`, state as of 2026-12-08)

- **Met:** 1 Concept Ready, 2 Specification Ready, 4 Research Ready.
- **Partial:** 3 Prototype Ready (local only), 11 Standard Ready (frozen vector set only).
- **Not met:** 5 Distributed, 6 Interoperability, 7 Security, 8 Economic, 9 Legal, 10 Production.

### The master-plan dependency-ordered stages G0…G8+ (`docs/00-master-plan.md` §5)

G0–G3 declared done/implemented; G4 Economic engine "implemented (16 instructions)"; G5 state
infrastructure implemented; G6 formal validation partial; **G7 Network and G8+ (domains, interop,
AI economy, monetary lab, public testnet, UVO 1.0) NOT built** (`README.md` §7, `limitations.md`).

> **Bottom line (VERIFIED):** the seven `docs/00-master-plan.md` §0 Done-means read as essentially
> satisfied, but the 11-level ladder is only 3/11 met. "Finished" depends entirely on which of those
> two targets the owner means (§4).

---

## 4. Ambiguities and statements that disagree (both sides quoted)

1. **What "finished" means — the master-plan Done-means vs the LEVELS ladder.**
   - `docs/00-master-plan.md` §0 lists **7 Done-means** that are largely satisfied (spec + engine +
     invariants + vectors + Genesis + limitations + cross-repo landing).
   - `governance/LEVELS.md` says **only levels 1, 2, 4 are Met**; 5–10 "Not met"; "a level is met only
     if a command shows it."
   These are different finish lines; nothing reconciles which one the owner wants.

2. **Token / native asset — D9 vs GD-0002 (the loudest one).**
   - `README.md` §7: *"No speculative token, no presale, no public financial mainnet, no real-asset
     custody… This is a statement about this repository."*
   - `governance/DECISIONS.md` GD-0002 (owner, 2026-12-07): *"The standard **may** define a
     native-asset profile and a permissionless network, so a deployment may issue a coin under it."*
   - The doc tries to reconcile: *"GD-0002 does not supersede D9, and the two must be read together…
     D9 governs the artifact … GD-0002 governs the standard."* A fresh reader still sees "no token"
     next to "the standard may define a coin." Still required before any coin: a MiCA classification
     and a legal opinion — **"none of it is engineering work."**

3. **Name "UVO" — provisional vs used as final.**
   - `README.md` §6 / D8: *"The name 'UVO' is **provisional** — it collides with Kia's automotive mark;
     legal clearance in Nice classes 9/36/42 is required."* (OWN-1 open.)
   - Everything else (package names, `uvoprotocol.org`, the standard's title) uses "UVO" as if final.

4. **Formal verification — "verified formal where possible" vs "No machine-checked proof."**
   - Kickoff: *"verificat formal unde se poate"*; `docs/00-master-plan.md` §9 promises **Kani** (byte
     parser), **TLA+/TLC (or Apalache)**, **Lean 4** for a few core invariants.
   - `docs/limitations.md`: *"No machine-checked proof. `formal/tla/` models the transition function…
     it does not prove the Rust refines the model. No invariant is marked *proven*."*

5. **Scope of the vision — Genesis-only vs the 21-stage / CEP end state.**
   - The concept conversation's build order (§8 in the transcript) ends at *"Native Currency — opțional"*
     and includes *"Codwen Compute Economy — Prima economie funcțională"* and a **public testnet**.
   - `docs/00-master-plan.md` G8+ and `README.md` §7 put all of that **out of the Genesis phase**.
   Is the next chat finishing **Genesis** or pursuing the **full vision** (compute market, monetary lab,
   testnet, 1.0)? Not settled.

6. **codai ADR number — "0008" vs the landed "0016".**
   - Kickoff `DONE MEANS` #8 / `02-parallel-build-plan.md` S5.4: land
     **`docs/decisions/0008-uvo-adoption.md`**.
   - `LANDING-MANIFEST.md` "Deviations": *"codai ADR is **`0016`**, not `0008`. `0008` is already
     `0008-agent-pay-v0-financial-mandates.md`."* → the kickoff's filename is wrong; the landed file is
     `docs/decisions/0016-uvo-adoption.md` (`docs/03-codwen-integration.md` agrees: "ADR `0016`").

7. **"Owned vs shared" decision.** `docs/00-master-plan.md` §2 and D5 say it "**MUST** be decided, not
   implied" and "must be written before coding." `spec/value/objects.md` (UVO-0006) is marked
   `implemented` — but I did not read it here, so whether the per-object-class owned/shared rule is
   actually written is **EXPECTED-not-confirmed** (a question for the next chat, §5).

8. **Two instruction-name lists to reconcile.** `docs/00-master-plan.md` §6 gives two
   non-normative op-name lists and says *"Reconcile the two lists into one registry … before coding."*
   `spec/registry.json` UVO-0005 is `implemented`, and GD-0004…0011 built `BURN/CONSUME/REDEEM/EXCHANGE/
   LEASE/PLEDGE/LEND/ATTEST/PROVE`; **`SETTLE` remains specified-not-built** (GD-0006, `limitations.md`).
   So reconciliation happened for the built set; `SETTLE` is deliberately excluded (it is a
   finality-layer predicate, not an engine transition).

9. **Codwen↔UVO build — planned vs not started.** `docs/03-codwen-integration.md` proposes
   `packages/uvo-*`, a Drizzle `uvo.ts` schema, gateway routes and a 3-ledger reconciliation — but is
   explicitly *"a feasibility study, not an approval"*, and *"No `packages/uvo-*` code exists in
   `E:\gh\codai`"*. Whether this is in scope for "finishing UVO" is the owner's call.

---

## 5. Questions the new chat must answer before building

1. **Which finish line?** The 7 `00-master-plan` Done-means, or the 11 `LEVELS` (only 1/2/4 met)?
   Which specific level/promise is the target of "finish it"?
2. **Token/native asset:** implement a native-asset *profile* + permissionless network under the
   standard (GD-0002) while keeping the reference impl issuing nothing — or leave the standard's
   permission as-is and build nothing monetary? (MiCA + legal opinion are prerequisites, not engineering.)
3. **Name:** keep "UVO" provisionally, or rename pending Kia clearance (OWN-1)?
4. **Formal verification:** is a Kani/Lean/TLA-refinement proof **required** for "done", or is the
   tested-not-proven state acceptable (as `limitations.md` currently declares)?
5. **Scope:** finish **Genesis/local only**, or push into G7 (network/consensus, UVO-0007/0008/0015)
   and G8+ (compute market, monetary lab, public testnet, UVO 1.0)?
6. **Owned-vs-shared:** confirm `spec/value/objects.md` states, per object class, whether transitions
   need ordering (D5) — and if not, decide it.
7. **`apps/uvo-node`, explorer, wallet:** are the Wave-4 apps in scope, or is SDK-only enough?
8. **Codwen adoption programme** (`docs/03-codwen-integration.md`): approved to build the
   `packages/uvo-*` + ledger reconciliation, or still a study?
9. **Open owner decisions:** OWN-1 (trademark), OWN-2 (domains), OWN-4 (governance council) — decide,
   defer, or drop?
10. **Cross-repo landing upkeep:** the 2026-12-11 re-land paragraph — are the sibling notes to be kept
    byte-identical going forward, and does HIDE/axiom need a `landGate` wired?

---

## 6. One-paragraph summary of the intent

UVO ("Universal Value Object", `E:\gh\uvo`, genesis commit 2026-12-07) began as an owner question
about the future of crypto (concept transcript, msg #1/#3) that, once the owner pointed at the
already-built HIDE identity/security protocol (msg #5/#18), became a decision: build an independent,
monetary-neutral **standard for representing, owning, authorising, transferring and settling value**
— *not a cryptocurrency* (msg #24/#25). The build home, the HIDE-reuse boundary, the deterministic
local "Genesis" scope, the CBOR encoding, the mandate model, the cross-domain safety rule, the
two-implementations launch gate, the provisional name and the no-token-in-this-repo rule were all
fixed in one decision block dated **2026-12-07** (`governance/DECISIONS.md` D1–D10), and 76 commits
later the local engine, spec, invariant suite and conformance corpus exist and are green — but the
network, consensus, cross-domain finality, monetary policy, economic simulation, legal clearance and
governance are explicitly **not** done.
