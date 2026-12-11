# uvo-node — experimental local service

A **standard-library-only** Node.js HTTP service that exposes the UVO
deterministic engine and the conformance harness over HTTP on the loopback
interface. It is a thin wrapper: it **shells out** to the `uvo` reference CLI and
to the differential conformance harness. It has **no dependencies**.

> **This is not a UVO network node.** The Genesis phase has no consensus, no
> peer-to-peer transport, no discovery and no synchronisation
> (`../docs/limitations.md`). `uvo-node` runs on one machine, is single-writer,
> and has no authentication and no TLS. Do not expose it beyond `localhost`.

> **The ordering prototype is `crates/uvo-net`, not this service.** A
> loopback-only, in-process, single-threaded simulator of one ordering round
> (a fixed leader proposes a batch, a `2f + 1` quorum signs a `State::commitment`,
> a silent leader triggers a view change, and an equivocating leader is refused)
> lives in `crates/uvo-net`. It is a prototype, deploys nothing and is **not**
> part of `uvo-node`. This service stays a local, loopback-only wrapper over the
> CLI and gains no transport.

## Requirements

- **Node.js ≥ 20** (verified on Node 26). No packages to install.
- A built `uvo` reference CLI binary, provided through `UVO_CLI_BIN`.
- The conformance harness at `conformance/harness/run.mjs` (present in this
  repository).

## Configure

| Variable | Required | Default | Meaning |
|---|---|---|---|
| `UVO_CLI_BIN` | yes | — | Path to (or name of) the `uvo` CLI binary. The service **refuses to start** without it and passes the same value to the harness so the Rust reference is not recompiled via `cargo run`. |
| `UVO_NODE_HOST` | no | `127.0.0.1` | Listen host. Keep it on loopback. |
| `UVO_NODE_PORT` | no | `8787` | Listen port. |

## Run

Build the CLI once, then start the service. From the repository root:

```powershell
# 1. Build the reference CLI (once).
cargo build -p uvo-cli

# 2. Point the service at it and start.
$env:UVO_CLI_BIN = "E:\gh\uvo\target\debug\uvo.exe"
node apps/uvo-node/src/server.mjs
# -> uvo-node listening on http://127.0.0.1:8787
```

Or from the app directory, using the package script:

```powershell
cd apps/uvo-node
$env:UVO_CLI_BIN = "E:\gh\uvo\target\debug\uvo.exe"
node src/server.mjs      # same as `npm start` / `pnpm start`
```

There is nothing to install: `npm install` is not needed and there is no
`node_modules`.

If `UVO_CLI_BIN` is unset, the process prints the reason and exits with status 1
without listening — it never runs half-configured.

## Endpoints

| Method | Path | Request | Response |
|---|---|---|---|
| `GET` | `/health` | — | `200` with `{ service, kind, ok, cli, network:false, consensus:false, p2p:false, note }`. `503` when the `uvo` CLI cannot be executed. |
| `GET` | `/v1/specs` | — | The contents of `spec/registry.json` (`200`, `application/json`). `500` if the file is unreadable. |
| `POST` | `/v1/conformance` | optional JSON body `{ "requireComplete": true }` | The differential harness's `--json` report (`200`). `502` if the harness cannot be launched or returns no JSON. |

Any other path is `404`; a known path with the wrong method is `405`. Error
bodies are JSON: `{ "error": "...", ... }`.

### `GET /health`

Runs `uvo --version` and reports whether the binary is reachable. It returns `200`
when the CLI responds and `503` when it does not; the body says which, and always
repeats that the service is local (no network, no consensus, no P2P).

```powershell
curl.exe -s http://127.0.0.1:8787/health
```

### `GET /v1/specs`

Serves `spec/registry.json` verbatim — the specification registry (id, title,
file and status for each document). It is the file itself, not a rewritten copy.

```powershell
curl.exe -s http://127.0.0.1:8787/v1/specs
```

### `POST /v1/conformance`

Runs `node conformance/harness/run.mjs --json` with the repository root as the
working directory and `UVO_CLI_BIN` in the environment, and returns the harness's
JSON report. A body of `{ "requireComplete": true }` adds `--require-complete`, so
the report also enforces the two-implementation launch gate. The report's own `ok`
field carries the verdict — a run where the implementations disagree is a valid
report (`ok: false`), not an HTTP error.

```powershell
curl.exe -s -X POST http://127.0.0.1:8787/v1/conformance `
  -H "content-type: application/json" -d '{ "requireComplete": true }'
```

The first run can take a while: if `UVO_CLI_BIN` points at a prebuilt binary the
harness uses it directly; otherwise the harness falls back to `cargo run`, which
may compile the reference first.

## Limitations

- **Not a network node.** No P2P, no consensus, no discovery, no synchronisation.
  The name is aspirational for a later phase; today the process wraps the local
  CLI. `docs/limitations.md` lists every property the protocol does not yet have.
- **Local and unauthenticated.** No auth, no TLS, no rate limiting. Loopback only.
- **Stateless.** The service keeps no registry of its own; every request delegates
  to the CLI or to the harness.
- **`/v1/conformance` inherits the harness's coverage.** The harness checks the
  frozen vectors (the deterministic core and the canonical codec), not the whole
  surface, and runs only the implementations registered in
  `conformance/harness/implementations.json`.
- **Asynchronous shelling out, with a bounded timeout.** The CLI probe and the
  harness are launched with `node:child_process` `spawn` (never `spawnSync`), so a
  long conformance run does **not** block the HTTP event loop: `/health` and
  `/v1/specs` keep answering while the child runs. Each child has a bounded
  timeout (`UVO` CLI probe 15 s, harness 600 s) after which it is terminated
  (SIGTERM, then SIGKILL). The service is still single-writer and unauthenticated;
  this only removes the head-of-line blocking a synchronous call caused.
