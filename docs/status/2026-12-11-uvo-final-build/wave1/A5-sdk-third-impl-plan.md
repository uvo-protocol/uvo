# A5 — Third independent implementation + SDK registration + mandatory bodies (plan)

**Repo** `E:\gh\uvo` · branch `main` · HEAD `86d39297a16e` (clean) · author: research subagent A5 · 2026-12-11.
**Deliverable of this file:** a plan a later agent executes. **No repo file was changed** except this one.

**Scope question.** For the frozen-vector finish line (**Genesis-complete + Standard-Ready**), whose
launch gate is `docs/00-master-plan.md:233` — *"≥ two independent implementations that accept the same
valid vectors, reject the same invalid vectors, and produce identical results for the same transitions"* —
what exactly must be built so that (a) a **third** independent implementation exists, (b) the SDKs are
registered as differential impls (or a justified subset), and (c) the three SDK body-runners stop treating
`encoding-bodies.json` as optional? And what are the verdicts for G-C1..G-K3?

Every claim below is tagged **VERIFIED** (ran or read it, with `file:line`) or **EXPECTED** (inferred).

---

## 0. Headline findings (decisive)

1. **VERIFIED — the harness has NO `run`/`verify` mode split.** `run.mjs` invokes each implementation
   **once per vector file**, with the file path as the final argv, and grades on the last stdout line.
   The task's premise of "`run` and `verify` modes" does not match the code; the only "verbs" are the
   Rust CLI's own `conformance run` subcommand (`implementations.json` command). The third impl therefore
   needs exactly **one** entry point, dispatching internally on the file's `kind`.
2. **VERIFIED — the SDK runners do not satisfy the harness output contract at all.** They print
   human-readable `PASS …` / `FAIL …` lines, not the JSON verdict line the harness parses
   (`run.mjs:59-64`). Registering them raw would fail every vector with `no JSON verdict`.
3. **VERIFIED — the harness feeds *every* vector to *every* impl, including `scenario` kind.** A
   codec-only SDK would be handed `conformance/scenarios/*.json`, whose `kind` is `scenario`, and would
   error. So **any subset registration requires a `kinds` filter in the harness** (new `impl.kinds`
   field + a 2-line skip). This is the load-bearing edit for G-C3.
4. **VERIFIED — the third impl must implement the economic engine**, not just the codec, because the
   harness will feed it the 10 scenario files too. This is the real cost (~the size of
   `independent-go/main.go`, ~2 700 lines).
5. **VERIFIED — all three SDK body-runners skip `encoding-bodies.json` when absent** (G-K3), by explicit
   code in node, python and go.

---

## 1. The harness contract — pasted, exact (VERIFIED)

From `conformance/harness/run.mjs` (read end-to-end). The machine contract:

- **Invocation** (`run.mjs:50-67`, `runImplementation`):
  - `command = impl.command[0]`, `args = impl.command.slice(1) ++ [file]`
    (or, when `env[impl.binEnv]` is set, `command = env[binEnv]`, `args = impl.binArgs ++ [file]`).
  - `file` = the vector path **relative to the repo root, forward-slashed** (e.g.
    `conformance/vectors/encoding.json`). `cwd = repoRoot`. `spawnSync(..., { encoding: 'utf8', maxBuffer: 64 MiB })`.
- **Vector discovery** (`run.mjs:35-48`, `collectVectors`): walks the whole `conformance/` tree, skipping
  `implementations/` and `harness/`; every `*.json` whose parsed JSON has a truthy **`kind`** is a vector.
- **Grading** (`run.mjs:59-64, 87-100`):
  - `parsed = JSON.parse(stdout.trim().split('\n').pop())` — **the LAST non-empty line of stdout MUST be
    one JSON object**.
  - `ok = parsed?.passed === true`.
  - failures come from `parsed.results.filter(r => !r.ok).map(r => \`${r.id}: ${r.detail}\`)`
    ⇒ each `results[]` entry is `{ id: string, ok: boolean, detail: string }`.
  - **Exit code is NOT used for grading** (only `parsed.passed`); still return `0` on pass, `1` on fail.
- **`--require-complete`** (`run.mjs:135-149`): needs **≥ 2 registered implementations** and that the set
  of vector **kinds present among the vectors** contains `encoding`, `rejections` and `scenario`. (It is a
  check on the *vectors*, not on any impl's capability — a codec-only impl does not break it.)
- **Authoritative verdict line shape** (from the Rust reference `apps/uvo-cli/src/conformance.rs:62-73`
  and both independent impls):
  ```json
  {"impl":"…","file":"conformance/vectors/encoding.json","kind":"encoding","passed":true,
   "results":[{"id":"uint-0","ok":true,"detail":null}]}
  ```
- **Consumer note** (`run.mjs:88-90`): the one-line JSON is the frozen contract, also read by
  `apps/uvo-node` (last line). Do not add a human-readable line after it on stdout.
- **Log hygiene** (`conformance.rs:120-124`): human-readable progress goes to **stderr**; stdout carries
  the JSON verdict only.

**Corrected premise:** there is **no** `run`/`verify` verb contract to satisfy; a single "given a vector
file, print a JSON verdict" entry point is the whole contract. The list of kinds an impl handles is
*not* in the contract today — it must be added (§4).

---

## 2. Vector inventory (VERIFIED)

`collectVectors` sorts by path; all files below are fed to every impl.

| File | `kind` | cases | covers |
|---|---|---|---|
| `conformance/vectors/encoding.json` | `encoding` | 21 | canonical CBOR values (uint/quantity/bool/null/text/bytes/hash32/array/map) |
| `conformance/vectors/encoding-bodies.json` | `encoding` | 9 | canonical TxBody maps, instruction kinds 7..15 (BURN, CONSUME, REDEEM, EXCHANGE, LEASE, PLEDGE, LEND, ATTEST, PROVE) |
| `conformance/vectors/rejections.json` | `rejections` | 20 | bytes a canonical decoder MUST refuse |
| `conformance/scenarios/attest.json` | `scenario` | — | attest / prove |
| `conformance/scenarios/burn-consume.json` | `scenario` | — | burn / consume / lock |
| `conformance/scenarios/exchange.json` | `scenario` | — | exchange / lock |
| `conformance/scenarios/genesis.json` | `scenario` | — | identity / issue / transfer / delegate / identity_update / recovery |
| `conformance/scenarios/invariants.json` | `scenario` | — | conservation, lock, mandate, issuance |
| `conformance/scenarios/lease.json` | `scenario` | — | lease |
| `conformance/scenarios/lend.json` | `scenario` | — | lend |
| `conformance/scenarios/pledge.json` | `scenario` | — | pledge |
| `conformance/scenarios/prove.json` | `scenario` | — | attest / prove |
| `conformance/scenarios/redeem.json` | `scenario` | — | redeem / lock |

**Total: 13 vector files** (3 codec + 10 scenario).

**Scenario op verbs the engine must reproduce (VERIFIED, `rg` over `scenarios/`):**
`identity`, `identity_update`, `issue`, `transfer`, `delegate`, `lock`, `burn`, `consume`, `redeem`,
`exchange`, `lease`, `pledge`, `lend`, `attest`, `prove` (15 verbs).

**Rejection codes expected by the scenarios (VERIFIED, `rg` over `scenarios/`):**
`AttestationExists`, `AttestationNotFound`, `AssetClassMismatch`, `BorrowerInDefault`,
`ConservationViolation`, `DoubleSpend`, `EmptyTransfer`, `LeaseExpired`, `LeaseToOwner`, `LendToOwner`,
`LoanDue`, `MandateDenied`, `NoAuthority`, `ObjectLocked`, `ObjectNotFound`, `ObjectOnLoan`,
`PledgeToOwner`, `SignatureMissing`, `UnauthorizedBurn`, `UnauthorizedIssuance`,
`UnauthorizedRedemption`, `UnknownIdentity`, `UntrustedDevice` (23 codes).

**The derivations an independent impl reproduces (VERIFIED `conformance/README.md`):**
`entity_of`/`device_of`/`root_of`, `tagged_hash(domain, parts)`,
`asset_class_id`, `object_id`, `lock_id`, `tx_id = sha256(canonical(tx))`,
`mandate_id = sha256(canonical(mandate_body))`, plus the TxBody canonical maps of kinds 7..15
(`conformance/vectors/encoding-bodies.json` header note). Signature validity is **modelled**: a declared
signer is "verified" unless its device is in that op's `signature_invalid` list — so **no HIDE /
ML-DSA-65 is re-implemented** (`docs/limitations.md:93-95`, README *"what the vectors do NOT cover"*).

---

## 3. Third independent implementation — the plan

### 3.1 Language and location

**Recommendation: Python 3.12+ (the machine has `python` = 3.14.5, VERIFIED).**
Genuinely independent of the three existing impls (Rust reference, `independent-js`, `independent-go`),
no compile step on the harness path, deterministic, and the toolchain is already present.

**Location:** `conformance/implementations/independent-python/` — a **single self-contained file**
`run.py`, mirroring `independent-js/run.mjs` (one file, no third-party imports beyond the stdlib:
`hashlib`, `json`, `sys`). No `run.mjs` launcher is needed (unlike Go, Python has no
spawn-through-compiler pipe problem).

> **Independence rule (state it in the file header).** `run.py` imports **no `uvo-*` crate** and,
> equally, **MUST NOT import the published Python SDK `codwen_uvo`** (`sdk/python/src/codwen_uvo`).
> Registering the SDK as an impl (§4) is a *separate* act; the third *independent* impl must not share a
> lineage with any SDK either. Write it fresh from `conformance/README.md` + the UVO-0005 note +
> `docs/limitations.md`.

**Alternatives considered (with trade-offs):** **C# / .NET** — genuinely independent, but needs the .NET
SDK installed (not confirmed present) and adds a build step; **Dart** — independent, but needs the Dart
SDK and a build. Python is chosen because it is present and needs no build. If a reviewer objects that
Python shares a *language* with no existing impl (it does not — Rust/JS/Go/Python are four languages),
that objection does not apply. The only residual concern is the *SDK* lineage, handled by the rule above.

### 3.2 The exact harness contract `run.py` must satisfy

```
python conformance/implementations/independent-python/run.py <vector-file>
```
- `argv[1]` = a repo-root-relative vector path (cwd = repo root), e.g. `conformance/vectors/encoding.json`.
- Read the file; dispatch on `kind`:
  - `kind == "encoding"` → each case `{id, value, canonical_hex}`: encode `value` to canonical CBOR,
    compare to `canonical_hex`, then decode those bytes and require equality; also validate the TxBody
    maps in `encoding-bodies.json` with the same two assertions.
  - `kind == "rejections"` → each case `{id, canonical_hex}`: the strict decoder MUST raise.
  - `kind == "scenario"` → replay the ops over symbolic identities and check every `expect`
    (`{ok}` / `{ok:false, code}`) plus `expect.final` balances and `expect.total` supply.
- **stdout: exactly one JSON line, the last line:**
  ```json
  {"impl":"independent-python","file":"<path>","kind":"<kind>","passed":true,
   "results":[{"id":"<case-id>","ok":true,"detail":null}]}
  ```
  `results` one entry per asserted case (encoding case, rejection case, scenario op, balance assertion).
  `detail` is `null` on pass, a string on fail. Human-readable progress, if any, goes to **stderr**.
- **Exit 0** when `passed` is true, **1** otherwise, **2** on bad usage / unreadable file.

### 3.3 Vectors it must reproduce (all 13)

All of §2: `encoding.json` + `encoding-bodies.json` (kind `encoding`), `rejections.json` (kind
`rejections`), and the 10 `scenarios/*.json` (kind `scenario`). The 15 op verbs and 23 rejection codes of
§2 are the acceptance surface; `docs/limitations.md:93-95` fixes the signature model (modelled, not
cryptographic). The Rust `independent-js/run.mjs` and `independent-go/main.go` are the byte-level
cross-check for any ambiguity (they already agree with the Rust reference and must not be edited).

### 3.4 Registration (edit `conformance/harness/implementations.json`) — copy-paste ready

Append the third impl and (see §4) the SDK impls. Full new `implementations` array:

```json
{
  "apiVersion": "uvo.conformance/v1",
  "note": "Implementations the differential harness runs against every frozen vector. At least two must be listed for the standard to claim independent agreement. An entry may declare `kinds` (default [\"*\"]); the harness only feeds it vectors of those kinds.",
  "implementations": [
    {
      "id": "rust-reference",
      "language": "rust",
      "command": ["cargo", "run", "--quiet", "-p", "uvo-cli", "--", "conformance", "run", "--file"],
      "binEnv": "UVO_CLI_BIN",
      "binArgs": ["conformance", "run", "--file"],
      "kinds": ["*"]
    },
    {
      "id": "independent-js",
      "language": "javascript",
      "command": ["node", "conformance/implementations/independent-js/run.mjs"],
      "kinds": ["*"]
    },
    {
      "id": "independent-go",
      "language": "go",
      "command": ["node", "conformance/implementations/independent-go/run.mjs"],
      "kinds": ["*"]
    },
    {
      "id": "independent-python",
      "language": "python",
      "command": ["python", "conformance/implementations/independent-python/run.py"],
      "kinds": ["*"]
    },
    {
      "id": "sdk-node",
      "language": "javascript",
      "command": ["node", "--experimental-strip-types", "sdk/node/src/harness.ts"],
      "kinds": ["encoding", "rejections"]
    },
    {
      "id": "sdk-python",
      "language": "python",
      "command": ["python", "-m", "codwen_uvo.harness"],
      "kinds": ["encoding", "rejections"]
    },
    {
      "id": "sdk-go",
      "language": "go",
      "command": ["node", "sdk/go/run.mjs"],
      "kinds": ["encoding", "rejections"]
    }
  ]
}
```

> `sdk-python` runs with `-m codwen_uvo.harness`; the harness sets `cwd = repoRoot`, so the module must be
> importable from the repo root — either add a `PYTHONPATH` shim inside a thin `sdk/python/run.mjs`
> launcher (mirror the go launcher) or point the command at a small script path. **Recommendation:** use a
> `sdk/python/run.mjs` launcher (spawnSync `python` with `PYTHONPATH=sdk/python/src`) for symmetry with
> `sdk-go`, and register `["node","sdk/python/run.mjs"]` instead. See §4.2.

### 3.5 The exact command that must exit 0

```
node conformance/harness/run.mjs --require-complete
```
Expected transition: `4` full impls (`rust-reference`, `independent-js`, `independent-go`,
`independent-python`) + 3 codec impls → `CONFORMANCE OK`, exit `0`, every impl `13/13` **EXPECTED**
(scenario files are only dispatched to `kinds:["*"]` impls by the §4.1 filter). Standalone smoke of the
third impl alone:
```
python conformance/implementations/independent-python/run.py conformance/scenarios/genesis.json
```
must print one JSON line with `"passed":true` and exit `0`.

---

## 4. Registering the SDKs (G-C3) — exact edits

### 4.0 Why a subset + a `kinds` filter (justification)

The SDKs are codec bindings: node/python/go cover **only** encoding + rejections (G-K1). They cannot
handle `scenario`. The harness feeds every vector to every impl, so a codec-only impl would be handed
`conformance/scenarios/*.json` and fail. **There are two honest routes:**

- **Route A (recommended):** add an `impl.kinds` field + a filter, register the three SDKs for
  `["encoding","rejections"]`, and give each a thin JSON-verdict adapter. Cheap (S), real (the codec is
  genuinely re-checked through the *published bindings*), and it changes no launch-gate semantics
  (`--require-complete` checks kinds among vectors, not among impls — §1).
- **Route B (rejected):** make each SDK run the economic engine. That is G-K1 tripled — the same
  ~2 700-line engine copied into three more languages for no *independence* gain (they are the same
  implementations as `independent-js`/`independent-go`). The engine-complete independent coverage is
  delivered **once** by `independent-python` (§3). Do not do B.

**Subset chosen:** `sdk-node`, `sdk-python`, `sdk-go`. **`sdk/wasm` is deliberately excluded**: it is the
Rust engine compiled to wasm (VERIFIED `sdk/wasm/src/lib.rs:1-8` — exposes `canonical_encode`,
`decode_transaction`, `apply_transactions`), so it adds **no** language independence, and wiring a wasm
host into the Node-driven harness is out of proportion. It may be added later as a *shipped-artifact*
check (it *could* cover `scenario` through `apply_transactions`), but it is **not** part of this finish line.

### 4.1 `conformance/harness/run.mjs` — add the `kinds` filter (copy-paste ready)

Read `impl.kinds` (default `["*"]`) and skip files of a kind the impl does not declare. Insert in
`main()` after `const vectors = [...]`/sort and before the per-impl loop; change the inner loop guard:

```js
// run.mjs — inside main(), in the `for (const impl of implementations)` block:
for (const impl of implementations) {
  const kinds = impl.kinds ?? ['*'];
  let passedFiles = 0;
  for (const vector of vectors) {
    if (!kinds.includes('*') && !kinds.includes(vector.kind)) continue;   // <-- add this line
    const outcome = runImplementation(impl, vector.path);
    ...
```

Also change the printed denominator so a codec-only impl is not shown as `N/13`:

```js
const total = kinds.includes('*') ? vectors.length : vectors.filter((v) => kinds.includes(v.kind)).length;
// use `total` where `vectors.length` is printed for that impl (run.mjs ~line 103)
```

(Leave the `--require-complete` block unchanged: it counts implementations and *vector* kinds, not
per-impl capability — a codec-only impl does not affect it.)

### 4.2 The per-SDK adapters (each prints the §1 verdict for one file)

Each SDK must expose a **per-file** JSON verdict (the existing runners are *directory*-oriented and
return `{passed, failures, counts, skipped}`, not `results:[{id,ok,detail}]`). Minimal addition per SDK:

- **Add a `verifyFile(path)`** that reads one file, switches on `kind`
  (`encoding` → the existing per-case encoder+roundtrip checker, incl. `encoding-bodies.json`;
  `rejections` → the existing per-case refusal check; anything else → raise), and returns
  `{ passed: bool, results: [{id, ok, detail}] }`. This reuses the existing helpers verbatim; it is a thin
  dispatcher, not a rewrite.
- **node** → new file `sdk/node/src/harness.ts`:
  ```ts
  import { verifyFile } from './index.ts';
  const file = process.argv[2];
  const { passed, results } = verifyFile(file);
  process.stdout.write(JSON.stringify({ impl: 'sdk-node', file, kind: kindOf(file), passed, results }) + '\n');
  process.exitCode = passed ? 0 : 1;
  ```
  (run via `node --experimental-strip-types`, as the SDK already does — VERIFIED `sdk/node/package.json`
  script `vectors`.)
- **python** → new file `sdk/python/src/codwen_uvo/harness.py` (`python -m codwen_uvo.harness <file>`),
  plus a **`sdk/python/run.mjs`** launcher (spawnSync `python`, `env.PYTHONPATH = <repo>/sdk/python/src`)
  so `python -m codwen_uvo.harness` resolves from the repo root; register the launcher.
- **go** → new `sdk/go/cmd/uvoharness/main.go` (calls `uvo.VerifyFile` and prints the JSON line) + a
  **`sdk/go/run.mjs`** launcher that `go build`s to a temp dir with `stdio:'ignore'` and runs the binary
  — **copy the pattern** of `conformance/implementations/independent-go/run.mjs` (its header comment,
  `independent-go/run.mjs:3-12`, documents why: `go build` under `spawnSync` hangs on Windows because the
  compiler grandchild holds the stdout pipe). Register `["node","sdk/go/run.mjs"]`.

**Exact `implementations.json` entries** are in §3.4; if the `sdk-python` module-path approach is used
instead of the launcher, replace the `sdk-python` command with the launcher form
`["node","sdk/python/run.mjs"]` and add `["node","sdk/go/run.mjs"]` for `sdk-go`.

### 4.3 Make `encoding-bodies.json` mandatory (G-K3) — exact edits

Today each runner treats the bodies file as optional and prints `SKIP` when absent (VERIFIED, exact
lines below). Required-file semantics: the run must **fail loudly** if the bodies file is missing (it is
part of the frozen set; a checkout without it must not silently pass).

**node — `sdk/node/src/index.ts`:**
- Delete `loadOptionalCases` (`:105-114`).
- Replace the optional block (`:164-168`):
  ```ts
  const bodies = loadCases(join(directory, 'encoding-bodies.json'));
  checkEncodingCases(bodies, failures);
  ```
- Remove the `skipped` field from `VectorReport` (`:42-43`) and its plumbing (`:159,186,193,195`), and
  delete the `SKIP …` line (`:195`). Update the doc comment (`:146-155`) to say `encoding.json`,
  `encoding-bodies.json` and `rejections.json` are **all required**.

**python — `sdk/python/src/codwen_uvo/vectors.py`:**
- Replace `bodies = _load_cases_or_none(base / "encoding-bodies.json")` (`:130`) + the `if bodies is not
  None` guard with a mandatory `bodies = _load_cases(base / "encoding-bodies.json")`.
- Delete the SKIP branch (`:171-174`); keep `_load_cases_or_none` only if still used by `_count_cases`
  (`:143-145`) — otherwise replace those too or drop the helper.
- Update the module docstring (`:16`) and `verify_vectors` docstring (`:117-119`).

**go — `sdk/go/uvo/vectors.go`:**
- Replace the `os.Stat` optional branch (`:77-96`) with a required read:
  ```go
  bodyRaw, err := os.ReadFile(bodyPath)
  if err != nil {
      return false, append(messages, fmt.Sprintf("FAIL read encoding-bodies.json: %v", err))
  }
  var bodiesFile encodingFile
  if err := json.Unmarshal(bodyRaw, &bodiesFile); err != nil {
      return false, append(messages, fmt.Sprintf("FAIL parse encoding-bodies.json: %v", err))
  }
  bodyOK, bodyMessages := verifyEncodingCases(bodiesFile.Cases, "encoding-body")
  messages = append(messages, bodyMessages...)
  ok = ok && bodyOK
  bodies = len(bodiesFile.Cases)
  ```
- Update the doc comment (`:52-54`).

**Ripple (do not skip):** update each SDK README that says the bodies file is optional/`SKIP` —
`sdk/node/README.md`, `sdk/python/README.md`, `sdk/go/README.md` (grep for `optional`/`SKIP`). If any CI
job runs an SDK runner against a directory lacking `encoding-bodies.json`, it will now fail — audit
`.github/workflows/**` and any `scripts/` invocation (EXPECTED: none, since `conformance/vectors/` always
contains the file).

---

## 5. B-gaps verdicts (this wave)

| id | gap | verdict | why |
|---|---|---|---|
| **G-C1** | only two independent impls (+Rust) | **IN** | §3 builds `independent-python` (4th impl total, 3rd *independent*) and registers it in `implementations.json`. |
| **G-C2** | vectors don't cover crypto/network/consensus/cross-domain | **OUT** | By design for the frozen set: signature validity is **modelled** (`docs/limitations.md:93-95`); network/consensus/cross-domain need G-S1/G-S3 which are unbuilt. Nothing here changes the conformance surface. |
| **G-C3** | SDKs not registered as differential impls | **IN** | §4.0-4.2: `kinds` filter + three adapters + three registrations (`encoding`/`rejections`). Justified subset (`sdk/wasm` excluded). |
| **G-K1** | node/python/go SDKs run no scenario/engine | **OUT** (deliberate) | Making each SDK an engine host is G-K1 ×3 for zero independence gain (Route B, §4.0). Engine-complete coverage is delivered **once** by `independent-python` (§3). The SDKs stay bindings and are re-checked for the codec via G-C3. |
| **G-K2** | only 4 SDK languages (HIDE ships 9) | **OUT** | Adding Java/Ruby/PHP/.NET bindings is a demand-driven roadmap item; it is not required by the frozen-set finish line and none is needed for the current consumers. |
| **G-K3** | node/python/go runners treat `encoding-bodies.json` as optional (SKIP) | **IN** | §4.3 makes it mandatory in all three runners and updates the doc comments + READMEs. |

---

## 6. Fix plan (ordered; each step has a verifying command)

1. **Write `conformance/implementations/independent-python/run.py`** (§3.1-3.3). Verify:
   `python conformance/implementations/independent-python/run.py conformance/vectors/encoding.json`
   → one JSON line, `passed:true`, exit 0; then the same for `rejections.json` and each `scenarios/*.json`.
2. **Add the `kinds` filter to `conformance/harness/run.mjs`** (§4.1). Verify: `node conformance/harness/run.mjs`
   still runs the three existing impls unchanged for `kinds:["*"]` (no regression).
3. **Register `independent-python`** in `implementations.json` (§3.4). Verify:
   `node conformance/harness/run.mjs --require-complete` → `CONFORMANCE OK`, exit 0, 4 impls.
4. **Add SDK adapters** (`sdk/node/src/harness.ts`, `sdk/python/src/codwen_uvo/harness.py` (+ `sdk/python/run.mjs`),
   `sdk/go/cmd/uvoharness/main.go` (+ `sdk/go/run.mjs`)) and the per-file `verifyFile`/`VerifyFile` entry
   points (§4.2). Verify each adapter standalone against `encoding.json` and `rejections.json`.
5. **Register the three SDKs** in `implementations.json` with `kinds:["encoding","rejections"]` (§4.2).
   Verify: `node conformance/harness/run.mjs --require-complete` → `CONFORMANCE OK`, exit 0, 7 impls
   (SDKs show `3/13` fed, not `13/13`).
6. **Make bodies mandatory** in the three runners (§4.3) + README/doc updates. Verify: temporarily rename
   `conformance/vectors/encoding-bodies.json` and confirm each SDK runner now **fails** (mutation-check of
   the new property), then restore it.
7. **Commit** the whole set once (this repo is not a shared clone; `git add` the explicit paths, run the
   full gate: `node conformance/harness/run.mjs --require-complete` `&&` the Rust test suite
   `cargo test --workspace`).
8. **Ripple:** update `conformance/README.md` (list `independent-python`; note the `kinds` field) and
   any tracker row for G-C1/G-C3/G-K3 in `docs/UVO.ledger.jsonl` (append-only — use
   `node scripts/track.mjs` / `codwen track`, never hand-edit the CSV/MD).

**Done means (all VERIFIED):** `node conformance/harness/run.mjs --require-complete` exits 0 with 7 impls;
`independent-python` reproduces all 13 vector files; the three SDKs each reproduce `encoding.json`,
`encoding-bodies.json` and `rejections.json`; removing `encoding-bodies.json` fails all three SDK runners;
no existing impl (`rust-reference`, `independent-js`, `independent-go`) was edited.

---

## Appendix — evidence index

- `conformance/harness/run.mjs` — contract (read end-to-end): collect `:35-48`, invoke `:50-67`, grade
  `:59-64,87-100`, complete-check `:135-149`.
- `conformance/harness/implementations.json` — 3 entries (`rust-reference`, `independent-js`, `independent-go`).
- `apps/uvo-cli/src/conformance.rs:62-73,120-124` — the canonical verdict JSON + stderr log rule.
- `conformance/implementations/independent-js/run.mjs` (single file, ~1 498 lines) and
  `conformance/implementations/independent-go/{main.go,run.mjs}` (~2 727 lines + Windows build launcher).
- `conformance/README.md` — enumeration of derivations + "what the vectors do NOT cover".
- `docs/limitations.md:88-95` — signature validity is modelled, not cryptographic.
- `sdk/node/src/index.ts:105,146-168,195` · `sdk/python/src/codwen_uvo/vectors.py:16,73,117-130,171-174` ·
  `sdk/go/uvo/vectors.go:52-54,77-96` — the optional-bodies handling (G-K3).
- `sdk/wasm/src/lib.rs:1-8` — wasm exposes `canonical_encode`/`decode_transaction`/`apply_transactions`
  (Merkle of the Rust engine; excluded from registration).
- `docs/00-master-plan.md:226-233` — the launch gate.
- `docs/status/2026-12-11-uvo-final-research/B-gaps-inventory.md:69-84` — G-C1..G-K3 source rows.
