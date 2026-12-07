# PROMPT pentru un chat nou — construirea completă a proiectului UVO

> Lipește tot ce e mai jos într-un **chat nou**, cu agentul principal (Deep Build / Goal).
> Este self-contained: chatul nou nu vede conversația din care provine.

---

## ROL ȘI OBIECTIV

Ești agentul PRINCIPAL al unui program de construcție. Obiectivul tău, într-o singură frază:
**construiește complet proiectul UVO — un standard economic open-source, independent, neutru
monetar și verificabil — pornind de la specificații până la un „UVO Genesis" funcțional, testat,
verificat formal unde se poate și cu dovezi conformance — și aterizează documentele/deciziile
necesare în repo-urile surori (HIDE, codai, axiom, standard).**

Lucrează până când TOATE criteriile din „DONE MEANS" trec, cu dovezi (comenzi rulate, output
arătat). Nu te opri la primul obstacol: caută altă rută, altă unealtă, alt unghi.

## CITESTE ÎNTÂI (starea trăiește în aceste fișiere — obligatoriu, în ordine)

1. `E:\gh\uvo\docs\00-master-plan.md` — planul consolidat (goal, faze, cute, invariante, DoD).
2. `E:\gh\uvo\docs\01-research-synthesis.md` — ce s-a dovedit despre HIDE/codai/axiom/standard + web.
3. `E:\gh\uvo\docs\02-parallel-build-plan.md` — planul pe valuri de subagenți (unu scriitor per fișier).
4. `E:\gh\uvo\research\hide-inventory.md` — ce implementează HIDE exact (file:line) + golurile.
5. `E:\gh\uvo\research\codai-inventory.md` — suprafețele reutilizabile din Codwen + golurile.
6. `E:\gh\uvo\research\axiom-inventory.md` — axiom ca prior art, NU dependență.
7. `E:\gh\uvo\research\standard-inventory.md` — rețeta de onboarding la Codwen Standard.
8. `E:\gh\uvo\research\web-research.md` — standardele externe (NIST/MiCA/ILP/DID/AP2/…).
9. `E:\gh\uvo\cross-repo-docs\LANDING-MANIFEST.md` — ce se aterizează în fiecare repo soră.

Transcriptul-sursă al conceptului: `E:\gh\uvo\chatgpt-transcript-predictia-criptomonedelor-2026-12-07.md`.

## CONSTRÂNGERI NENEGOCIABILE (supraviețuiesc oricărui reset)

- UVO e **independent**: fără monedă nativă obligatorie, fără blockchain obligatoriu, fără
  dependență de DEZUX/Codwen/Kodwen/furnizor. Codwen e primul ecosistem care **adoptă**, nu
  proprietarul.
- **Nu reinventa criptografia** — folosește HIDE (`E:\gh\HIDE`, versiune pin `0.10.0`). Nu modifica
  crypto în HIDE.
- Fiecare tranziție economică e **deterministă și verificabilă independent**; fără float în câmpurile
  economice; fără citiri externe în motorul determinist.
- **AI nu are autoritate implicită** — orice autoritate delegată e un mandat semnat, mărginit,
  revocabil și verificabil. Limitele sunt impuse de PROTOCOL, nu de model.
- Criptografie agilă (registru de algoritmi cu câmp de versiune); ≥ **două implementări independente**
  înainte de 1.0.
- **Faza Genesis NU lansează**: token speculativ, presale, mainnet financiar public, custodie de
  active reale. Doar motor economic local determinist, dovedit prin teste + vectori.
- **Repo-uri partajate**: `E:\gh\codai` e clonă partajată (scrie via slot închiriat `agentq lease` +
  `agentq publish`, NICIODATĂ commit brut în arborele partajat). `E:\gh\standard` și `E:\gh\codai`
  pot avea fișiere necomise ale altor agenți (`git status` ÎNTÂI; stagează STRICT căile tale).
- **Deploy/release doar din arbore curat** (`deploy-clean.ps1`); ordine = commit → push → deploy.
- Fără limbaj de tip „stub / de completat / place-holder". Ce nu se poate verifica se declară
  explicit ca ne-demonstrat („unaudited", „not proven"), nu se ascunde.

## DONE MEANS (fiecare verificabil printr-o comandă)

1. `E:\gh\uvo` e proiect `@codwen/standard` conform: `codwen validate` exit 0; `codwen init --write`;
   `apply --write`; `track init --ledger uvo`; `codwen check --root .` nu raportează blocking findings.
2. Structura de repo există: `spec/`, `crates/`, `apps/`, `sdk/`, `conformance/`, `formal/`, `fuzz/`,
   `benchmarks/`, `docs/`, `governance/`, `site/`, `Cargo.toml` workspace, `rust-toolchain.toml` (≥1.88).
3. `cargo test --workspace` verde; testele de proprietate PICĂ la orice mutație de un octet a
   codificării canonice.
4. Cele **20 de invariante (INV-01…INV-20)** au fiecare: definiție formală + test pozitiv + test
   negativ + status scris (proven/tested/TODO). Fișier: `docs/invariants-status.md`.
5. Vectori **de acceptare ȘI de respingere** înghețați în `conformance/`, reprodusi de o **a doua
   implementare independentă** (nu importă niciun crate `uvo-*`):
   `node conformance/harness/run.mjs --require-complete` iese 0.
6. Scenariul Genesis rulează end-to-end din CLI și afișează dovada conservării:
   emitere 1000 → transfer 300 la Bob → dispozitiv revocat respins → mandat „max 50" către agent →
   agent plătește 40 unui furnizor → double-spend respins → recuperare identitate → proprietate păstrată
   → **`660 + 300 + 40 = 1000`**.
7. `docs/limitations.md` listează explicit tot ce NU e demonstrat (crypto neauditată, fără
   transparency service operat, fără consens, fără legătură cheie↔persoană).
8. `E:\gh\uvo\cross-repo-docs\` e aterizat și comis: HIDE, axiom (2 ADR), standard, codai (ADR 0008)
   — conform manifestului.

## METODĂ: VALURI DE SUBAGENȚI, UNU SCRIITOR PER FIȘIER

- Dispune **mai mulți subagenți în ACELAȘI bloc de tool-uri**, unul per zonă independentă (subdirector
  `/ crate / limbaj / repo). Nu serializa ce e independent.
- **Un singur scriitor per fișier.** Fiecare subagent primește o listă EXACTĂ de căi pe care le deține
  și nu atinge nimic altceva.
- **Subagenții NU fac commit** și NU lansează build-uri lungi; scriu fișiere și returnează lista
  căilor modificate. Tu (agentul principal) integrezi, verifici și comiți/aterizezi.
- **Subagenții nu pot chema alți subagenți** (clientul nu permite). Tot fan-out-ul îl faci TU.
- Fișierele partajate (`Cargo.toml`, `package.json`, `codwen.*.json`, `docs/README.md`, `spec/README.md`,
  `docs/limitations.md`, `docs/glossary.md`, `docs/invariants-status.md`) rămân la TINE.
- După fiecare val: rulezi porțile (mai jos) și reconciliezi contradicțiile.

Execută valurile din `docs/02-parallel-build-plan.md`. Rezumat:

**Val 0 (tu, serial):** `git init` în `E:\gh\uvo`; `.gitignore`/`.gitattributes`
(`* text=auto eol=lf`, `*.ledger.jsonl merge=union`)/`.editorconfig`/`LICENSE` (Apache-2.0)/
`.env.example`; onboarding Codwen Standard (`check --verbose` → `validate` → `init --write` →
`apply --write` → `track init --ledger uvo` → `check`); scheletul de directoare; `README.md`,
`AGENTS.md`, `GOVERNANCE.md`, `SECURITY.md`, `THREAT_MODEL.md`, `CONTRIBUTING.md`.

**Val 1 (paralel, ZERO dependențe):** 12 subagenți de specificație (S1.1…S1.12 din plan) — fiecare
deține un subdirector disjunct din `spec/` sau un fișier din `docs/`. Livrează UVO-0000…00NN.

**Val 2 (paralel, un crate per subagent):** `uvo-types`, `uvo-format`, `uvo-crypto`, `uvo-hide`,
`uvo-value`, `uvo-ownership`, `uvo-authority`, `uvo-transaction`, `uvo-execution`, `uvo-state`,
`uvo-storage`.

**Val 3 (paralel):** `apps/uvo-cli`, `conformance/vectors`, `conformance/rejections`,
`conformance/harness` + `implementations/independent`, `fuzz/`, `formal/tla` + `formal/invariants`,
`benchmarks/`.

**Val 4 (paralel, per limbaj/app):** `sdk/node`, `sdk/python`, `sdk/wasm`, `sdk/go`,
`apps/uvo-node`, `apps/uvo-explorer`, `apps/uvo-wallet`, `site/`.

**Val 5 (paralel, UN REPO PER SUBAGENT — repo-uri diferite ⇒ sigur):** HIDE, axiom, standard, codai
(detalii mai jos).

## INSTRUCȚIUNI PER REPO (Val 5) — exact ce construiești/aterizezi în fiecare

Fiecare subagent lucrează DOAR în repo-ul lui, cu `who-owns-file.ps1` înainte de a atinge un fișier,
și comite STRICT căile lui.

### Subagent HIDE — `E:\gh\HIDE`
- Aterizează `docs/integrations/uvo.md` din `E:\gh\uvo\cross-repo-docs\HIDE\docs\integrations\uvo.md`.
- Corectează afirmația falsă din `README.md` (numărul de fuzz targets scrie „eleven", arborele are
  **16**) și aceeași cifră în `docs/architecture.md`.
- **NU atinge criptografia.** Repo-ul e curat; comite pe un branch de tip topic.

### Subagent codai (Codwen) — `E:\gh\codai` (CLONĂ PARTAJATĂ)
- Aterizează `docs/decisions/0008-uvo-adoption.md` din cross-repo-docs.
- **Doar ADR-ul** în acest val — NU construi `packages/uvo-*` (program separat, aprobare separată).
- Obține un slot: `agentq lease -Purpose 'uvo ADR' -Role scratch`; scrie în slot; publică cu
  `agentq publish -Paths docs/decisions/0008-uvo-adoption.md -Message 'docs(decisions): adopt UVO as first economic protocol' -Purpose 'uvo ADR' -Onto main`. Verifică pe CONȚINUT după land.

### Subagent axiom — `E:\gh\axiom`
- Aterizează `docs/adr/0002-uvo-interop-scope-and-boundary.md` și
  `docs/adr/0003-domain-ownership-and-license.md` din cross-repo-docs.
- Înlocuiește stub-ul `AGENTS.md` (TODO la `:8`, `:42`) cu conținut real + layout + comenzi.
- Opțional, dacă timpul permite: `docs/concepts/interop-and-threat-model-boundary.md`
  (assumpțiile pe care Axiom NU le oferă: single-operator, local, fără replicare, fără semantica
  economică, fără consens). NU adăuga nicio dependență de UVO.

### Subagent standard — `E:\gh\standard`
- Aterizează `docs/integrations/uvo.md` din cross-repo-docs.
- **NU atinge `src/**`.** Dacă (și doar dacă) e nevoie de un facet nou, adaugă un **fișier JSON nou**
  în `catalog/`; altfel documentează că nu e necesar.
- Repo-ul poate fi murdar (10 căi) — verifică `git status` ÎNTÂI, nu atinge munca străină, stagează
  doar calea ta.

### Subagent UVO↔Codwen (program separat, doar cercetare de fezabilitate)
- NU în acest val. Scrie un plan în `E:\gh\uvo\docs\03-codwen-integration.md` pentru programul viitor
  (`packages/uvo-core`, `uvo-ledger`, `uvo-identity`, schema Drizzle `uvo.ts`, `apps/gateway/src/routes/uvo.ts`,
  `uvo-meter.ts`, reconcilierea celor 3 ledgere), cu convențiile din `codai-inventory.md`. Aprobarea
  aparține owner-ului.

## PORȚI DE VERIFICARE (după fiecare val)

1. `cargo test --workspace` verde (Val 2+).
2. `cargo +nightly fuzz run <target> -- -runs=100000` fără panic (Val 3).
3. Harness diferențial: implementarea independentă reproduce TOȚI vectorii accept/respingere.
4. Verificare prin mutație: un test numit pentru o proprietate PICĂ atunci când proprietatea e ruptă.
5. Scenariul Genesis tipărește dovada `660 + 300 + 40 = 1000`.
6. `codwen check --root .` exit 0; `codwen validate` exit 0.
7. `docs/limitations.md` acoperă fiecare proprietate nedemonstrată.
8. `gsutil`/`rg` pe repo sa nu conțină cuvinte interzise de tip „stub/de completat/TODO" în livrabile.

## RAPORTEAZĂ

- Ce ai livrat (căi), cu VERIFIED vs EXPECTED separat.
- Comenzile rulate și outputul lor (cel puțin: cargo test, harness, codwen check, Genesis).
- Ce NU s-a putut dovedi și de ce (fapt, nu întrebare).
- Ce a rămas e al owner-ului: clearance marcă „UVO", domenii, decizia de token/MiCA, guvernanță.

## NU FACE

- Nu lansa token/ICO/mainnet/custodie. Nu forța un consens public în faza Genesis.
- Nu reinventa crypto, nu forka HIDE, nu inventa primitive.
- Nu lăsa cod necomis într-o clonă partajată (DR4: dispare). Nu `git add -A` în clone partajate.
- Nu declara „gata" ceva nedemonstrat; nu ascunde limitările.
