# Codwen Standard (`@codwen/standard`) — inventory & UVO onboarding recipe

Research artifact. Scope: understand EXACTLY how a brand-new repository onboards to the Codwen
Standard, so a new project **UVO** (Rust reference implementation + TS/Python SDKs, Apache-2.0,
own GitHub org `uvo-protocol`) can adopt the same quality framework HIDE and axiom use.

- **Source repo:** `E:\gh\standard`
- **Read-only discipline:** nothing in `E:\gh\standard` was modified; this is the only file written.
- **Standard version:** package `1.8.1` (`package.json`); catalog `catalogVersion 1.9.0`
  (`catalog/catalog.json`) — they are versioned INDEPENDENTLY by design (see §10).
- **Evidence tags:** `VERIFIED` = read from a real file / ran the command. `EXPECTED` = inferred.

Files read (all under `E:\gh\standard` unless noted): `AGENTS.md`, `README.md`, `package.json`,
`SECURITY.md`, `CHANGELOG.md`, `codwen.standard.json`, `codwen.platform.json`, `catalog/catalog.json`,
`catalog/schema/{standard,facet,platform,ledger}.schema.json`, `catalog/profiles/core.json`,
`catalog/facets/{repo.hygiene,agent.knowledge,docs.truth,docs.freshness,config.env,security.baseline,
versioning.policy,legal.licensing,legal.baseline,product.model,test.strategy,release.ripple,
release.provenance,ci.performance,observability.health,observability.telemetry,tracker.ledger}.json`,
`src/{cli,scaffold,manifest,publish,track}.mjs`, `docs/{README,adopting,architecture,ledger}.md`,
`templates/**`, `store/README.md`, `sdk/`, and `E:\gh\HIDE\{codwen.standard,codwen.platform}.json`,
`E:\gh\axiom\{codwen.standard,codwen.platform}.json`.

---

## 1. What IS the Codwen Standard

`VERIFIED`. The Codwen Standard is a **small, dependency-free Node package that ships a DATA catalog
plus the code that executes it**, and answers one question for any repository — *"what is this project
missing?"* — in milliseconds, **without running the project's build and without blocking anything**
(`README.md` §intro; `AGENTS.md` §intro). It is a list of capabilities (*facets* such as `repo.hygiene`,
`observability.health`, `test.strategy`), a set of *profiles* that choose which facets a project should
have, and an optional per-project document (`codwen.standard.json`). The runner walks the repository
once and reports **every missing capability as an advisory finding**; nothing fails a build unless the
project itself escalates a facet to `enforce: "error"` or opts into `--strict`. So adoption is always
safe and gradual (`README.md` §intro; `docs/adopting.md`).

**Mental model (the six-stage pipeline, `docs/architecture.md` §The six stages):**

```
catalog  ->  profile  ->  project manifest  ->  plan  ->  checks  ->  report
 (data)      (data)          (optional)       (run.mjs) (checks.mjs) (report.mjs)
```

1. **Catalog** (`src/catalog.mjs`, data under `catalog/`): loads `catalog.json`, globs
   `catalog/facets/*.json` and `catalog/profiles/*.json`, sorts by id; each facet gets `__category`
   (the prefix before the dot). `validateCatalog` is the structural check.
2. **Profile** (`resolveProfile` + `deriveProfiles`): a profile says which facets apply and at what
   level; profiles `extend` others, and `resolveProfile` flattens the chain keeping the higher level.
3. **Manifest** (`src/manifest.mjs` `loadProject`): reads optional `codwen.project.json` (the
   pre-existing projects-health contract, read-only), `codwen.standard.json` and `codwen.platform.json`.
   With **no** standard document it still works: it derives a profile from the project `kind` and reports
   everything as `warn`. `core` is always added.
4. **Plan** (`src/run.mjs` `runStandard`): decides, per facet, whether it applies (kind/surface),
   whether `--level`/`--changed` filters it, whether it is `off`, whether a check is waived, and the
   effective enforcement (baseline + exceptions).
5. **Checks** (`src/checks.mjs` `runCheck`): answers one declarative question per check using the
   repository file list and a shared bounded reader. Fast types never spawn a process or hit the network;
   deep types run only with `--deep`.
6. **Report** (`src/report.mjs`): renders the SAME report object as human text (`renderHuman`),
   markdown (`renderMarkdown`), json (`renderJson`) or a one-line verdict (`renderVerdict`).

The report object's `apiVersion` is `standard.codwen.com/v1` (`docs/architecture.md`; `catalog.json`).

**Offline checks:** every check is a declarative question about files, text, JSON or a declared
dependency. The only types that spawn a process (`custom-script`) or touch the network (`http-probe`)
are gated behind `--deep` and return `skip` (not `fail`) without it (`README.md` §What it deliberately
does NOT do; `docs/architecture.md` §The check-type registry). So a normal run is fully offline.

---

## 2. The schema: `codwen.standard.json` and `codwen.platform.json`

### 2a. `codwen.standard.json` — the per-project standard document

`VERIFIED` from `catalog/schema/standard.schema.json`. **The schema declares NO `required` array — every
top-level field is optional.** `additionalProperties: false` at the root.

| field | type | meaning |
|---|---|---|
| `$schema` | string | schema URL (`https://standard.codwen.com/schema/codwen.standard.json`) |
| `$comment` | string | free comment |
| `standard` | string | **catalog range this project targets**, e.g. `^1.5.0` (a *range*, not the package version) |
| `profiles` | string[] | profile names from the catalog (e.g. `core`, `web`, `service`); `core` always implied |
| `surfaces` | string[] | overrides the surfaces derived from the project kind |
| `off` | string[] | facets deliberately not applied — recorded as `disabled`, **never as `pass`** |
| `suppress` | object[] | reasoned suppressions of finding CODES (`CX-…`); each requires `code`; `reason`,`by`,`until` optional. A suppression with no reason is itself a finding (`CX-SUP-001`) |
| `facets` | object | per-facet overrides keyed by facet id: `level` (`core\|recommended\|advanced`), `enforce` (`off\|warn\|new\|error`), `off` (check ids), `waivers[]` (each `{check, reason, by?, until?}`) |
| `perf` | object | timing surface for `codwen perf`: `baseline` (gate→seconds), `tolerancePct` (default 25), `evidence[]` |
| `attestations` | object | human-confirmed facts (key → `{by, at, note}`); satisfies `manual-attest` checks |
| `baseline` | object | ratchet: facet id → check ids FAILING at adoption; with `enforce:"new"` these are tolerated |
| `reporters` | object | `issues` reporter: `{enabled, repo, labels[], minSeverity}` |

Real example — the standard's own document (`codwen.standard.json`):
```json
{ "$schema": "...", "standard": "^1.5.0", "profiles": ["library"], "surfaces": ["library","cli"],
  "facets": {}, "off": [], "attestations": {}, "reporters": { "issues": { "enabled": false } } }
```
HIDE (`E:\gh\HIDE\codwen.standard.json`) and axiom (`E:\gh\axiom\codwen.standard.json`) both use
`standard: "^1.2.0"`, `profiles: ["core"]`, `surfaces: ["*"]`, empty `facets`/`off`, and a populated
`attestations` map (5–6 entries) — see §4.

### 2b. `codwen.platform.json` — the product surface as structured facts

`VERIFIED` from `catalog/schema/platform.schema.json`. **Every field is optional** (root
`additionalProperties:false`, no `required`). It exists so questions a prose document answers
differently each time — "what is public", "who can see this screen", "which store", "which host serves
the API" — have ONE machine-checkable answer. Sections (each reports only the parts absent):

- **`surface`** — `public[]`, `private[]`, `individual[]`, `shared[]`, `classification[]`
  (data classes: `public, internal, confidential, personal, special-category`).
- **`identity`** — `methods[]` (enum: password, passkey, oidc, oauth, magic-link, saml, otp, device,
  anonymous, apikey, mtls, none), `providers[]`, `mfa[]` (totp, webauthn, sms, email, recovery-codes),
  `session`, `recovery`, `issuer`.
- **`roles[]`** — each requires `key`; optional `label`, `screens[]` (glob list of routes a role may
  reach), `permissions[]`, `enforcedBy` (server, db-rls, client, none).
- **`tenancy`** — `model` (single-tenant, shared-schema, schema-per-tenant, database-per-tenant,
  hybrid, none), `isolateBy` (e.g. `organization_id`), `enforcedBy[]` (app-query-helper, db-rls,
  schema, database, middleware, none), `leakTest` (path to the cross-tenant test).
- **`domains[]`** — each requires `host`; `purpose` (api, console, marketing, docs, auth, cdn, status,
  webhook, email, realtime, download, legacy), `env`, `canonical` (bool), `redirectFrom[]`.
- **`stores[]`** — each requires `surface` + `store`; `surface` enum includes `crates`, `npm`, `pypi`,
  `docker`, `vscode`, `android`, `ios`, `windows`, `linux`, `web`, …; plus `listing`, `status`
  (live/in-review/draft/planned/delisted), `id`, `privacyManifest`.
- **`routes`** — `manifest`, `convention`, `protectedGlob[]`, `deepLinks[]`.

Real examples: axiom declares `surface.public = [site routes]`, `domains` (GitHub Pages docs host +
`registry.npmjs.org`) and `stores` (`npm` + VS Code marketplace), with `identity/roles/tenancy`
deliberately ABSENT (it has no signed-in surface). HIDE declares only `surface` (a local encryption
tool with no hosted service). `codwen.platform.json` template = `templates/codwen.platform.json`.

### 2c. Facet schema (the check vocabulary)

`VERIFIED` from `catalog/schema/facet.schema.json`. A facet **requires** `["id","title","summary",
"appliesTo","checks"]`. `id` pattern `^[a-z][a-z0-9-]*\.[a-z][a-z0-9-]*$` (dotted; prefix = category).
Optional: `version`, `why`, `severity` (`critical|high|medium|low`), `level` (`core|recommended|advanced`,
default recommended), `suppressible` (bool), `paths[]` (for `--changed`), `docs[]`, `agent`
(`{skill, instruction, recipe}`), `scaffold[]`. `appliesTo` = `{kinds[], surfaces[], excludeKinds[],
whenFiles[]}`; `whenFiles` is a **repository-shape gate** (facet applies only when at least one path
exists; otherwise reported `skipped`, never passing).

---

## 3. The catalog: facets, categories and check types

`VERIFIED`. Facets live one-per-file in `catalog/facets/` and are discovered by globbing; **adding a
capability is a new JSON file, never a change to `src/`** (`AGENTS.md` §The rules). `README.md`
§"The 60 facets, by category" lists the full set (the standard's own README says "60"; the directory
holds ~78 files today). Categories (the id prefix):

`a11y, agent, analytics, api, app, audit, authz, brand, ci, cli, collab, config, compute, cost, data,
distribution, docs, domains, eval, features, feedback, i18n, identity, infra, integrations, jobs, legal,
libs, library, model, notifications, observability, ops, payments, perf, platform, privacy, product,
realtime, release, repo, research, security, seo, stack, suite, support, tenancy, test, tracker,
training, ui, versioning, web`.

### The check types (the 14-value enum in `facet.schema.json`; `docs/architecture.md` documents the
core 10)

`VERIFIED`. `fast` = answers from the file list + bounded reader (no process/network); `deep` = runs
only with `--deep`:

| type | reads | fast/deep | answers |
|---|---|---|---|
| `file-exists` | `anyOf`, `allOf`, `path` | fast | does ≥1 (`anyOf`) / every (`allOf`) glob match a file? |
| `file-absent` | `anyOf`, `path` | fast | is the glob matched by NO file? |
| `json-pointer` | `file`, `pointer`, `exists`, `equals`, `matches`, `oneOf` | fast | does the JSON have this value at this RFC-6901 pointer? |
| `text-match` | `globs`, `pattern`, `mode` (`any`/`all`/`none`), `minMatches`, `flags` | fast (bounded) | does the text match, per mode? caps + truncation apply |
| `dep-present` | `manifest`, `deps` | fast | is any of these deps declared (deps/devDeps/peer/optional)? |
| `script-present` | `manifest`, `script` | fast | is this npm script declared? |
| `manifest-field` | `file`, `field`, `exists`, … | fast | does this manifest field have the expected value? |
| `manual-attest` | `key` (default `<facetId>.<checkId>`) | fast | has a human recorded an attestation with this key? |
| `hook-scoped` | `what: staged\|parallel` | fast | does the resolved hook surface have this property? |
| `hook-timing` | `globs`, `pattern` | fast | is a per-gate timing recorded? |
| `cache-configured` | (none) | fast | is a remote build cache configured? |
| `json-rules` | `files`, `rules[]` | fast | validate a JSON declaration against rules (`required, arrayMin, monotonic, lastEquals, eachHas, anyPresent, eachInSet`) |
| `custom-script` | `cmd`, `expectExit`, `timeoutMs` | deep | does this command exit with the expected code? |
| `http-probe` | `url`, `method`, `status` | deep | does this endpoint answer the expected status? |

**How a check is expressed** — a real one from `catalog/facets/repo.hygiene.json` (`VERIFIED`):
```json
{ "id": "readme", "type": "file-exists",
  "anyOf": ["README.md","README.mdx","README.rst","README.txt","README"],
  "message": "no README at the repository root",
  "fix": "add README.md: what this is, how to install, how to run, how to test",
  "level": "core" }
```
Each check requires `["id","type","message"]`. `code` (`^CX-[A-Z0-9]{2,6}-\d{2,6}$`) is optional —
when omitted the runner derives a stable code from `<facetId>#<checkId>`. `level`, `docs`, `paths` are
per-check overrides. A check that throws is caught and reported as a failed check with the message, never
a crash (`AGENTS.md` §The rules).

---

## 4. Profiles & attestations

### Profiles

`VERIFIED` from `catalog/profiles/*.json` and `README.md` §Profiles. There are **11 profile files**
(`ai-compute, ai-model, ai-training, cli, core, desktop, lab, library, mobile, service, web`). A profile
is `{id, title, extends[], surfaces[], facets: {facetId: level}}`; `extends` chains are flattened and the
higher level wins. **`core` is implied for every project** (`catalog/profiles/core.json` declares
`facets` = `repo.hygiene`(core), `agent.knowledge`(core), `docs.truth`(core), `docs.freshness`(core),
`product.model`(core), `test.strategy`(core), `security.baseline`(core), `release.ripple`(core),
`config.env`(recommended), `stack.declared`(recommended), `versioning.policy`(recommended),
`ci.performance`(recommended), `observability.health`(recommended), `observability.telemetry`(recommended),
`legal.licensing`(recommended), `legal.baseline`(advanced), `tracker.ledger`(recommended)).

**Which profile is derived from the project kind** (`src/manifest.mjs` `deriveProfiles` `VERIFIED`):

| `codwen.project.json` `kind` | derived profiles | derived surfaces (`deriveSurfaces`) |
|---|---|---|
| `product` | `core, web, service` | `web, service` |
| `site` | `core, web` | `web` |
| `app` | `core, web, desktop, mobile` | `web, desktop, android, ios` |
| `service` | `core, service` | `service` |
| `library` | `core, library` | `library` |
| `tool` | `core, cli` | `cli` |
| `research` | `core, lab` | `lab` |
| anything else / none | `core` | `*` |

> **For UVO:** a Rust reference implementation published to crates.io + TS/Python SDKs published to
> npm/PyPI is closest to kind `library` (→ `core, library`) with surfaces `library`. If you also ship a
> CLI or a service, declare multiple profiles explicitly in `codwen.standard.json`.

### Attestations

`VERIFIED`. An **attestation** is a human-confirmed fact a machine cannot check (a `manual-attest`
check), recorded under `attestations` in `codwen.standard.json`:
```json
"attestations": { "config.env-docs": { "by": "<name>", "at": "YYYY-MM-DD", "note": "<why / where>" } }
```
The key defaults to `<facetId>.<checkId>` unless the check sets `key`. Example keys seen in the wild:
`config.env-docs` (config.env §3), `product.model-reviewed` (product.model), `test.coverage`
(test.strategy), `legal.cookie-consent` / `legal.open-source-posture` (legal facets), `release.surfaces`
(release.ripple), `ci.slowest-gate-budget` (ci.performance). HIDE and axiom both carry these exact keys
(`E:\gh\HIDE\codwen.standard.json`, `E:\gh\axiom\codwen.standard.json`).
**How to add one:** run `codwen check --verbose` (or `codwen explain <facet>`) to read the check's
`message`/`fix`, then add the keyed record to `attestations`; re-run `codwen check` and the check flips
from `fail` to `pass`. No command writes attestations — it is a hand edit (by design).

---

## 5. The CLI: exact commands for onboarding and maintenance

`VERIFIED` from `src/cli.mjs` (HELP block + dispatch) and `README.md` §CLI. Entry point
`bin/codwen.mjs` → `src/cli.mjs` (`bin/codwen.mjs` is a one-liner launcher). Package `bin.codwen`
(`package.json`). Run as `node bin/codwen.mjs <cmd>` from a checkout, `npx @codwen/standard <cmd>`, or
`codwen <cmd>` when installed. **Onboarding/maintenance commands:**

| command | exact invocation | produces / exit code |
|---|---|---|
| **look** | `codwen check --root <dir>` | human report of missing facets; exit `0` unless a blocking finding exists. Flags: `--json --md --quiet --deep --changed [--base REF] --facet --level --all --strict --report <f> --verbose --timing` |
| **facets** | `codwen facets [--json]` | lists every facet grouped by category |
| **explain** | `codwen explain <facet.id>` | one facet in full: checks, why, fix, docs, scaffold |
| **validate** | `codwen validate` | validates the catalog + this project's document; exit `1` on problems, `0` OK |
| **init** | `codwen init [--write]` | prints (or writes) `codwen.standard.json`; **refuses to overwrite** an existing one (exit `1`) |
| **apply** | `codwen apply [--facet id] [--write]` | scaffolds the files a missing check needs (dry-run by default; never overwrites) |
| **issues** | `codwen issues [--dry-run] [--sync] [--duplicates]` | one GitHub issue per missing facet, idempotent via a body marker line |
| **perf** | `codwen perf [--json] [--update] [--strict]` | gate/hook timings vs baseline; `--update` records, `--strict` fails on regression |
| **mcp** | `codwen mcp` | MCP server on stdio (agents get the catalog + verdict as tools) |
| **dead-probes** | `codwen dead-probes --repos <dir>... [--min-roots N] [--json] [--deep] [--history <f>] [--record]` | audits the CATALOG: `DEAD`/`DEAD-TEXT` checks no repo can satisfy; exit `1` if a class in `--fail-on` (default `dead,dead-text`) has entries, `2` if refused (<`--min-roots`, default 2) or bad input, `0` clean |
| **fleet** | `codwen fleet --repos <dir> [--json\|--md\|--html] [--catalog-health] [--push [url]]` | one verdict per repository in one document; `--push` POSTs to the fleet panel (key from `--token` or `CODAI_API_KEY`) |
| **track/handoff/memory** | `codwen track <cmd> …` | the append-only ledger (see §7) |
| **publish** | `codwen publish [--yes] [--access public] [--skip-tests] [--repo owner/name] [--via-ci]` | release driver (see §9); dry run by default, exit `1` if blocked |
| **version / help** | `codwen version` / `codwen help` | package version / usage text |

Extra ledger-toolkit verbs (`docs/ledger.md` §"The rest of the toolkit (1.7.0)"): `compact`, `task
claim|next|release|block|done|list`, `doctor`, `sign keygen|sign|verify`, `sync`, `decision add`,
`rename <census|plan|apply|gate|lint|regen>`, `import`.

**Check exit code** (`src/cli.mjs`, end of `check` case, `VERIFIED`):
`process.exitCode = report.summary.blocking > 0 ? 1 : 0` — a warn-only run ALWAYS exits 0.

---

## 6. How to onboard a NEW repo end-to-end

`VERIFIED` from `docs/adopting.md` (three steps) + `src/cli.mjs` (init/apply) + `src/scaffold.mjs` +
the HIDE/axiom examples. The Standard's own "adopting" doc describes adopting in an EXISTING repo; for a
brand-new one the same three steps apply, plus the scaffold run fills the day-one gaps.

**The mechanism (`src/scaffold.mjs`, `VERIFIED`):** `codwen apply` walks the report, and for every facet
with a `scaffold[]` entry whose check is currently FAILING (or whose `when` is `"always"`), it copies the
template from `templates/` to the destination. It **never overwrites an existing file**; two facets
claiming the same path are planned once; a `.gitignore`-style append template is topped up with only the
missing lines; a destination escaping the repo root is refused. `dryRun` is the default — `--write`
actually writes.

### Ordered onboarding (existing repo, `docs/adopting.md`)

1. **Look** — `npx @codwen/standard check --root .` (or `node bin/codwen.mjs check --root E:\gh\my-project`).
   Nothing is written; exit 0 even if everything is missing.
2. **Record the profile** — `codwen init --write` writes `codwen.standard.json` with the derived
   `profiles`/`surfaces` and empty `facets`. It refuses to overwrite (safe to run twice). Edit out
   profiles you do not want; `core` is always applied.
3. **Escalate, one facet at a time** — read the report, then for each facet you have fully satisfied set
   `"enforce": "error"`; for a facet with old debt run `codwen check --update-baseline --write` and set
   `"enforce": "new"`. Everything untouched stays `warn`.

**Day-one expectation** (`docs/adopting.md` §What the first report will look like): several
`Missing (N facets)` blocks, some `note` (info/inconclusive) lines, and a summary ending in
`[ok] no blocking findings` — because nothing is enforcing yet.

**HIDE / axiom as the template** (`VERIFIED`): both are `standard: "^1.2.0"`, `profiles: ["core"]`,
`surfaces: ["*"]`, empty `facets`/`off`, `reporters.issues.enabled: false`, and a hand-written
`attestations` map. axiom additionally ships `codwen.platform.json` with only the sections it has
(surface/domains/stores/routes). So the minimal conformant shape is: **`codwen.standard.json` +
`codwen.platform.json` + the core files** (AGENTS.md, README.md, docs/README.md, LICENSE, .gitignore,
.gitattributes, .editorconfig, dependabot, SECURITY.md, CHANGELOG.md, a runtime pin, the CI workflow,
and a ledger).

---

## 7. The ledger / tracker system

`VERIFIED` from `docs/ledger.md`, `catalog/facets/tracker.ledger.json`, `catalog/schema/ledger.schema.json`,
`src/track.mjs`.

- **`*.ledger.jsonl`** is the SOURCE OF TRUTH: an append-only log, one JSON record per line, never edited
  in place. Git merges two appends with the built-in `union` merge driver (declared in `.gitattributes`),
  so two writers never conflict. The fold (state derivation) is a pure function: read lines → dedupe by
  `id` → sort by `id` (ULID sorts by creation time) → apply ops in order (last writer wins per field) →
  emit items sorted by `group` then `key`. A repeated command carries the same `hash` and is a no-op.
- **Record shape** (`catalog/schema/ledger.schema.json` `VERIFIED`): **requires** `["v","id","ts","by",
  "op","key"]`; `additionalProperties:false`. `v`=1, `id`=ULID (`^[0-7][0-9A-HJKMNP-TV-Z]{25}$`), `ts`
  date-time, `by` writer, `op` ∈ `add|set|note|close|reopen|drop|claim|release|delete`, `key` = item id;
  optional `set{}`, `note`, `why`, `paths[]`, `hash`.
- **Views are GENERATED, never edited:** the CSV/Markdown people read are folded from the log. The gate
  `tracker.ledger` fails when a view no longer equals a fresh fold (a hand-edited view); the fix is
  always `codwen track view`.
- **`track.mjs` / `codwen track`** are the SAME engine exposed two ways: `codwen track <cmd>` (the CLI
  verb) and `scripts/track.mjs` (a dependency-free shim that `codwen track init` writes into the repo, so
  `node scripts/track.mjs list` works in any clone without installing anything). The shim resolves
  `@codwen/standard` from local `node_modules`, the global npm root, `COD WEN_STANDARD`, or
  `E:/gh/standard/bin/codwen.mjs` (`templates/scripts/track.mjs` `VERIFIED`).
- **Init a NEW repo** (`src/track.mjs` `cmdInit` + `docs/ledger.md` `VERIFIED`):
  `codwen track init` writes **three things** — `.agentq/ledgers.json` (the registry: ledger id, kind,
  path, views, columns), the `.gitattributes` `*.ledger.jsonl merge=union` rule, and
  `scripts/track.mjs` (+ `scripts/codwen.mjs` full shim and `scripts/check-ledger.mjs` gate shim, plus a
  `.prettierignore` entry so the generated view is not reformatted). It is idempotent (re-running
  refreshes the shims). `tracker.ledger`'s `appliesTo.whenFiles` is `.agentq/ledgers.json`, so the facet
  only applies once init has run.
- **Commands** (`docs/ledger.md` `VERIFIED`): `init`, `add`, `set`, `note`, `close|reopen|drop`,
  `claim|release`, `list`, `show`, `view`, `check`. A write appends ONE record, regenerates the CSV/MD
  views and commits exactly those paths (`chore(<kind>): <op> <key> (<ledger id>)`); `--no-commit` /
  `--no-push` change that. **An unknown flag is an error, never a silent no-op** (`--notes` does not
  exist; prose goes in `--evidence` or `--note`). `handoff`/`memory` are the same format with `kind`
  `handoff`/`memory`.
- **The shim commit vehicle**: on this machine the shared clone refuses direct commits, so a one-file
  ledger commit goes through a scratch worktree slot (per the machine rules), but that is a fleet
  convention, not a Standard requirement.

---

## 8. Docs / markdown conventions the standard enforces

`VERIFIED` from the `docs.*` and related facets. There is no prose-linting; the conventions ARE checks:

- **`docs.truth`** (core): needs a docs entry point (`docs/README.md`, `docs/index.md`,
  `docs/**/index.md` or `documentation/**/*.md`); ADRs (`docs/adr/*.md` — recommended); runbooks
  (`docs/runbooks/*.md` — advanced); a single tracker (advanced). Scaffold writes `docs/README.md`.
- **`docs.freshness`** (core): a `Last reviewed:`/`reviewed:`/`as of YYYY-MM-DD` line on living
  documents; `GENERATED`/`DO NOT EDIT` markers on tool-written files; a regenerate-and-diff check
  (`check-*sync*`/`verify-generated*`); supersession markers on ADRs; `docs/README.md` as the index.
- **`rg`:** README at root (repo.hygiene); **CHANGELOG with `## <version>` headings** (repo.hygiene
  is silent on it; `release.ripple` and `release.provenance` check it); a **`SECURITY.md`** with a
  private reporting channel (security.baseline, advanced); **`legal.licensing`/`legal.baseline`**:
  LICENSE, SPDX `license` in `package.json`, `docs/legal/license-policy.md`, third-party notices, SBOM
  (advanced), `manual-attest` open-source posture; **subprocessors / privacy-terms** live in
  `legal.baseline` (`privacy-and-terms` text-match) and the product.model attestation.
- **Provenance (docs/legal):** `release.provenance` requires `scripts/verify-provenance.mjs`, a
  versioned CHANGELOG, and (deep) a script proving version == tag == published tarball.
  **`release.ripple`** (core): CHANGELOG exists, a version is declared, conventional-commits config
  (recommended), release automation (recommended), the `release.surfaces` attestation (advanced).
- **ASCII-only rule** for human-facing output (`AGENTS.md` §The rules) applies to the standard's OWN
  output/messages, not to consumer repo docs.

---

## 9. Release / publish via the standard

`VERIFIED` from `src/publish.mjs`, `src/cli.mjs` (`publish` case), `catalog/facets/release.provenance.json`,
`templates/scripts/verify-provenance.mjs`, `SECURITY.md`.

`codwen publish [--yes] [--access public] [--skip-tests] [--repo owner/name] [--via-ci]` is the release
driver. It turns a **committed, pushed HEAD** into FOUR artefacts from **ONE export of the commit** — the
npm tarball, the tag, the GitHub release, and the CHANGELOG section. Hard invariants (`VERIFIED`):

- It **refuses to pack the working tree** (uncommitted work — a sibling's in a shared clone — would ride
  into the tarball): every gate runs against a clean EXPORT of HEAD. `dirty` is REPORTED, never fatal.
- The **pre-flight** (`preflightProblems`) blocks when: no HEAD; the branch has no upstream; HEAD is not
  pushed; **the version is already published** (immutable → bump); tests failed in the export; the
  catalog did not validate; `verify-pack.mjs` problems; or the secret scan finds a secret
  (`SECRET_PATTERNS`: OpenAI `sk-…`, GitHub `gh[pousr]_…`, AWS `AKIA…`, Slack `xox…`, a private-key
  block, an `npm_…` token) or a credentials file (`.npmrc`, `.netrc`, id_rsa, `.env*` — `.env.example`
  is allowed).
- **Order is publish → verify → tag → release**: the tag/release are the claim "this version exists", so
  creating them before reading the registry back let a killed `npm` tag a never-uploaded version
  (measured 2026-11-29, v1.5.0). Every later step is idempotent.
- **`--via-ci`** stops after pushing the tag: the repo's own Publish workflow owns the npm publish
  (through **trusted publishing**), the registry check and the GitHub release. Use it on a machine with
  no npm identity; the tag is the trigger and the run is not finished until that workflow is green.
- `scripts/verify-provenance.mjs` (`templates/scripts/verify-provenance.mjs`) SKIPS (exit 0, with a note)
  when a tool is missing or the network is down; it fails only on a real contradiction (version vs tag vs
  registry shasum).
- The Standard's OWN CI (`templates/.github/workflows/standard.yml`) is warn-only by default and uploads
  `standard-report.json`; `--strict` is commented out and must be paired with `enforce:error`.
- **Provenance docs:** the facet links npm's "generating provenance statements"; publish + trusted
  publishing is the sanctioned path. (No `npm token` in the repo.)

---

## 10. Version — drift

`VERIFIED`.
- `package.json` → `"version": "1.8.1"`.
- `CHANGELOG.md` top heading → `## 1.8.1 - 2026-12-01` (matches the package).
- `catalog/catalog.json` → `"catalogVersion": "1.9.0"`.
- A project pins the **catalog range** in `codwen.standard.json` `standard` (e.g. `^1.5.0`), which is
  versioned independently of the package: *"the catalog is versioned independently of the runner: a
  project pins `standard` and the runner reports a drift when its own catalog is older"*
  (`catalog/catalog.json` `$comment`; `docs/architecture.md`). So the **intentional** drift is
  package `1.8.1` vs catalog `1.9.0`; there is no drift between `package.json` and the CHANGELOG.
  `codwen version` prints `@codwen/standard 1.8.1`.

---

## UVO onboarding recipe

Target: brand-new `uvo-protocol` repo — Rust reference implementation + TS/Python SDKs, Apache-2.0, own
GitHub org. Closest kind = `library` (profiles `core, library`); add `cli`/`service` if UVO ships them.
Every path below is repo-relative. Commands assume the checkout `E:\gh\standard` is available; replace
`node E:\gh\standard\bin\codwen.mjs` with `npx @codwen/standard` (or a local `codwen` on PATH) once it is
installed.

### A. Files to create (ordered; most are scaffolded by `codwen apply --write`)

| # | path | source | notes |
|---|---|---|---|
| 1 | `codwen.standard.json` | `codwen init --write` | profiles/surfaces derived; edit afterwards |
| 2 | `codwen.platform.json` | `codwen apply --facet product.model --write` (template `templates/codwen.platform.json`) | keep ONLY the sections UVO has; delete the rest |
| 3 | `AGENTS.md` | `codwen apply --facet agent.knowledge --write` (template `templates/AGENTS.md`) | fill the TODOs; state Rust + pnpm/uv commands, versions, allowed/forbidden deps |
| 4 | `README.md` | hand-write (repo.hygiene only checks it exists) | what it is, install, run, test |
| 5 | `docs/README.md` | `codwen apply --facet docs.truth --write` | the docs index |
| 6 | `LICENSE` (Apache-2.0) | `codwen apply --facet legal.licensing --write` (template `templates/LICENSE`) | match `license` in `package.json` / `Cargo.toml` |
| 7 | `docs/legal/license-policy.md` | scaffolded by `legal.licensing` | which dep licences are allowed |
| 8 | `.gitignore` (+ `.env*` / `!.env.example`) | `codwen apply --facet repo.hygiene` | appended, never overwritten |
| 9 | `.gitattributes` (`* text=auto eol=lf`, `*.ps1 text eol=crlf`, `*.ledger.jsonl merge=union`) | `codwen apply --facet repo.hygiene --write` **and** `codwen track init` | the union rule is added by track init |
| 10 | `.editorconfig` | `codwen apply --facet repo.hygiene --write` | |
| 11 | `.env.example` | hand-write (names only, never values) | `config.env` |
| 12 | `.github/dependabot.yml` | `codwen apply --facet security.baseline --write` | weekly, grouped per ecosystem |
| 13 | `SECURITY.md` | copy `templates/…` or hand-write | private reporting channel + response window |
| 14 | `CHANGELOG.md` | hand-write, `## <version> - <date>` per release | `release.ripple`, `release.provenance` |
| 15 | `.github/workflows/standard.yml` | copy `templates/.github/workflows/standard.yml`, fix the `bin` path | warn-only CI check |
| 16 | `.github/workflows/ci.yml` | hand-write | runs install + lint + typecheck + test (`test.strategy`) |
| 17 | `rust-toolchain.toml` (+ `.nvmrc` or `.python-version`) | hand-write | `stack.declared` runtime pin |
| 18 | `scripts/verify-provenance.mjs` | `codwen apply --facet release.provenance --write` | deep release gate |
| 19 | `docs/adr/0001-<topic>.md` | hand-write | `docs.truth` (recommended) |
| 20 | `.agentq/ledgers.json` + `docs/UVO-TRACKER.ledger.jsonl` + `scripts/{track,codwen,check-ledger}.mjs` | `codwen track init --ledger uvo` | writes the union rule + shims too |
| 21 | `docs/runbooks/*.md`, `store/npm|pypi|crates/…` | optional | advanced (`docs.truth`, `distribution.stores`) |

Also honour: `package.json` `license: "Apache-2.0"`, `packageManager`, `engines` (`stack.declared`);
`commitlint` config (release.ripple recommended); `docs/legal/third-party.md` + an SBOM (legal.licensing
advanced); a structured logger dep or `tracing::` usage (observability.telemetry — recommended, for
non-web libraries it may be waived/attested).

### B. Commands to run (exact syntax, in order)

```powershell
# 0. point at the standard (skip if `codwen` is on PATH / installed)
$CW = 'node','E:\gh\standard\bin\codwen.mjs'

# 1. LOOK (writes nothing; exit 0 even if everything is missing)
& $CW check --root . --verbose

# 2. validate the catalog itself first (exit 0 = OK, 1 = problem)
& $CW validate

# 3. record the profile  (refuses to overwrite; run once)
& $CW init --write

# 4. scaffold every missing file the catalog can create (dry run first, then --write)
& $CW apply                       # preview: "N file(s) (dry-run), M skipped"
& $CW apply --write               # writes the templates into the repo

# 5. scaffold one facet at a time when you want control
& $CW apply --facet product.model --write
& $CW apply --facet agent.knowledge --write
& $CW apply --facet release.provenance --write

# 6. initialize the ledger (writes .agentq/ledgers.json, the union rule, the shims)
& $CW track init --ledger uvo

# 7. confirm conformance
& $CW check --root .              # expect: "Missing (N facets)" then "[ok] no blocking findings"
& $CW check --root . --json       # machine report (agents)

# 8. escalate (optional, per facet, only once satisfied)
& $CW check --root . --update-baseline --write     # freeze current debt, then set enforce:"new"
# then edit codwen.standard.json: "facets": { "<id>": { "enforce": "new" } } or "error"

# 9. maintenance / fleet
& $CW fleet --repos E:\gh\uvo --md
& $CW dead-probes --repos E:\gh\uvo --repos E:\gh\HIDE --min-roots 2
& $CW doctor E:\gh\uvo
```

### C. Expected exit codes / output

| command | expected |
|---|---|
| `check` | exit `0` (warn-only) unless a facet is `enforce:error/new` with a new failure, or `--strict`; prints `... [ok] no blocking findings` |
| `validate` | `OK: catalog ok (N facets, M profiles); project document ok` + exit `0` |
| `init --write` | `wrote <root>\codwen.standard.json` + exit `0`; **exit `1`** + "refusing to overwrite" if it exists |
| `apply` | `N file(s) (dry-run), M skipped` then `N file(s) written, M skipped` with `+ path` lines; never overwrites |
| `track init` | prints the shim/registry/union paths; idempotent; exit `0` |
| `dead-probes` | exit `0` clean, `1` if a `--fail-on` class has entries, `2` if `< --min-roots` repos |
| `publish` (later) | `publish: ready` exit `0`, or `publish: blocked` exit `1` with the failing step |

### D. Loose ends / notes for the agent doing this

- The Standard's own CI template hard-codes `node /path/to/standard/bin/codwen.mjs` — replace it with the
  real checkout path until `@codwen/standard` is published and `npx` works.
- UVO is Apache-2.0: mirror the licence in `LICENSE`, `Cargo.toml` (`license = "Apache-2.0"`),
  `package.json` (`"license": "Apache-2.0"`) and the `legal.open-source-posture` attestation.
- Because UVO is multi-ecosystem (Rust + TS + Python), the version lives in several manifests — record
  where with the `release.surfaces` attestation and move them together (release.ripple).
- `tracker.ledger` only applies once `.agentq/ledgers.json` exists; `docs.truth`'s tracker check is a
  different (CSV) legacy shape.
- Nothing here is enforced until you say so — every un-escalated facet stays `warn` and exits 0.
