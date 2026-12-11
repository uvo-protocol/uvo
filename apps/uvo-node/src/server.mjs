#!/usr/bin/env node
// apps/uvo-node/src/server.mjs
//
// uvo-node — an EXPERIMENTAL, LOCAL-ONLY HTTP service for the UVO Genesis
// experiment. It is a thin wrapper: it shells out to the `uvo` reference CLI and
// to the differential conformance harness, and serves the specification registry.
//
// IT IS NOT A UVO NETWORK NODE. The Genesis phase has no consensus, no
// peer-to-peer transport, no discovery and no synchronisation (see
// docs/limitations.md). This process is single-writer, binds to loopback by
// default, and has no authentication and no TLS. Do not expose it beyond
// localhost.
//
// Standard library only — no dependencies.
//
// Environment:
//   UVO_CLI_BIN    (required) path to (or name of) the `uvo` CLI binary.
//   UVO_NODE_HOST  (optional) listen host, default 127.0.0.1.
//   UVO_NODE_PORT  (optional) listen port, default 8787.

import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
// src/server.mjs -> apps/uvo-node/src -> apps/uvo-node -> apps -> repository root.
const REPO_ROOT = resolve(here, '..', '..', '..');

const CLI_BIN = process.env.UVO_CLI_BIN;
const HOST = process.env.UVO_NODE_HOST ?? '127.0.0.1';
const PORT = Number(process.env.UVO_NODE_PORT ?? 8787);

const REGISTRY_FILE = resolve(REPO_ROOT, 'spec', 'registry.json');
const HARNESS_FILE = resolve(REPO_ROOT, 'conformance', 'harness', 'run.mjs');

const KIND = 'experimental-local-service';
const DISCLAIMER =
  'Local experimental service. Not a UVO network node: the Genesis phase has no ' +
  'consensus, no P2P transport, no discovery and no synchronisation.';

const CLI_TIMEOUT_MS = 15_000;
// Generous: the harness may fall back to `cargo run`, which compiles the reference.
const HARNESS_TIMEOUT_MS = 600_000;
const MAX_BODY_BYTES = 64 * 1024;

/// Run a child process ASYNCHRONOUSLY so it never blocks the HTTP event loop.
///
/// This is the whole point of the service being usable while a long conformance
/// run is in flight: `spawnSync` freezes the Node process (and therefore every
/// other request, including `/health` and `/v1/specs`) until the child exits,
/// whereas `spawn` yields to the loop and lets concurrent requests be served.
///
/// The resolved shape mirrors `child_process.spawnSync` so the callers below are
/// unchanged: on success `{ error: null, status, signal, stdout, stderr }`; on a
/// spawn failure, a timeout or a `maxBuffer` overflow `error` is set (with
/// `status: null`), exactly as `spawnSync` reports those conditions. A bounded
/// `timeoutMs` always terminates a runaway child (SIGTERM, then SIGKILL).
function runChild(bin, args, opts = {}) {
  const { cwd, timeoutMs, maxBuffer } = opts;
  return new Promise((resolvePromise) => {
    let child;
    try {
      child = spawn(bin, args, { cwd, stdio: ['ignore', 'pipe', 'pipe'] });
    } catch (error) {
      resolvePromise({ error: asError(error), status: null, signal: null, stdout: '', stderr: '' });
      return;
    }

    const stdoutChunks = [];
    const stderrChunks = [];
    let stdoutBytes = 0;
    let stderrBytes = 0;
    let overflow = false;
    let timedOut = false;
    let settled = false;

    const killTimer =
      timeoutMs && timeoutMs > 0
        ? setTimeout(() => {
            timedOut = true;
            child.kill('SIGTERM');
            // Escalate if the child ignores SIGTERM, so the bound is real.
            const force = setTimeout(() => child.kill('SIGKILL'), 2_000);
            force.unref?.();
          }, timeoutMs)
        : null;

    const onData = (stream, chunk) => {
      if (stream === 'out') {
        stdoutBytes += chunk.length;
        stdoutChunks.push(chunk);
        if (maxBuffer && stdoutBytes > maxBuffer) overflow = true;
      } else {
        stderrBytes += chunk.length;
        stderrChunks.push(chunk);
        if (maxBuffer && stderrBytes > maxBuffer) overflow = true;
      }
      if (overflow && !timedOut) child.kill('SIGKILL');
    };

    child.stdout?.on('data', (chunk) => onData('out', chunk));
    child.stderr?.on('data', (chunk) => onData('err', chunk));

    const finish = (code, signal) => {
      if (settled) return;
      settled = true;
      if (killTimer) clearTimeout(killTimer);
      const stdout = Buffer.concat(stdoutChunks).toString('utf8');
      const stderr = Buffer.concat(stderrChunks).toString('utf8');
      if (timedOut) {
        const error = new Error(`child process timed out after ${timeoutMs} ms`);
        error.code = 'ETIMEDOUT';
        resolvePromise({ error, status: null, signal, stdout, stderr });
        return;
      }
      if (overflow) {
        const error = new Error(`child process output exceeded maxBuffer of ${maxBuffer} bytes`);
        error.code = 'ENOBUFS';
        resolvePromise({ error, status: null, signal, stdout, stderr });
        return;
      }
      resolvePromise({ error: null, status: code, signal, stdout, stderr });
    };

    child.on('error', (error) => {
      if (settled) return;
      settled = true;
      if (killTimer) clearTimeout(killTimer);
      resolvePromise({ error: asError(error), status: null, signal: null, stdout: '', stderr: '' });
    });
    child.on('close', (code, signal) => finish(code, signal));
  });
}

function asError(value) {
  return value instanceof Error ? value : new Error(String(value));
}

if (!CLI_BIN) {
  process.stderr.write(
    [
      'uvo-node: refusing to start — the environment variable UVO_CLI_BIN is not set.',
      '',
      'This service shells out to the `uvo` reference CLI for its /health probe and',
      'passes the same value to the conformance harness. Set UVO_CLI_BIN to the binary',
      'path (or a name on PATH) and start again. Example:',
      '',
      '  $env:UVO_CLI_BIN = "E:\\gh\\uvo\\target\\debug\\uvo.exe"',
      '  node apps/uvo-node/src/server.mjs',
      '',
    ].join('\n'),
  );
  process.exit(1);
}

function sendJson(res, status, body) {
  const text = `${JSON.stringify(body, null, 2)}\n`;
  res.writeHead(status, {
    'content-type': 'application/json; charset=utf-8',
    'content-length': Buffer.byteLength(text),
  });
  res.end(text);
}

/// Run `uvo --version` and report whether the binary is reachable.
async function cliProbe() {
  const result = await runChild(CLI_BIN, ['--version'], {
    timeoutMs: CLI_TIMEOUT_MS,
    maxBuffer: 1 << 20,
  });
  if (result.error) {
    return { ok: false, error: String(result.error.message ?? result.error) };
  }
  if (result.status !== 0) {
    const stderr = (result.stderr ?? '').trim();
    return { ok: false, error: stderr || `uvo exited with status ${result.status}` };
  }
  return { ok: true, version: (result.stdout ?? '').trim() };
}

/// Run the differential harness and return its JSON verdict (if any).
async function runHarness({ requireComplete }) {
  const args = [HARNESS_FILE, '--json'];
  if (requireComplete) args.push('--require-complete');
  const result = await runChild(process.execPath, args, {
    cwd: REPO_ROOT,
    timeoutMs: HARNESS_TIMEOUT_MS,
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) {
    return { spawned: false, error: String(result.error.message ?? result.error) };
  }
  const stdout = (result.stdout ?? '').trim();
  // `--json` prints one compact line; tolerate a wrapper that appends lines by
  // trying the whole stream first and the last line second.
  let report = null;
  for (const candidate of [stdout, stdout.split('\n').pop() ?? '']) {
    try {
      report = JSON.parse(candidate);
      break;
    } catch {
      report = null;
    }
  }
  return {
    spawned: true,
    exitStatus: result.status,
    report,
    stderr: (result.stderr ?? '').trim(),
  };
}

function readBody(req) {
  return new Promise((resolvePromise, rejectPromise) => {
    const chunks = [];
    let size = 0;
    req.on('data', (chunk) => {
      size += chunk.length;
      if (size > MAX_BODY_BYTES) {
        const error = new Error('request body too large');
        error.status = 413;
        rejectPromise(error);
        req.destroy();
        return;
      }
      chunks.push(chunk);
    });
    req.on('end', () => resolvePromise(Buffer.concat(chunks).toString('utf8')));
    req.on('error', rejectPromise);
  });
}

/// An empty body is allowed; a non-empty body must be a JSON object.
function parseOptionalJsonBody(text) {
  const trimmed = text.trim();
  if (trimmed === '') return {};
  let value;
  try {
    value = JSON.parse(trimmed);
  } catch (error) {
    const wrapped = new Error(`invalid JSON body: ${error.message}`);
    wrapped.status = 400;
    throw wrapped;
  }
  if (value === null || typeof value !== 'object' || Array.isArray(value)) {
    const error = new Error('body must be a JSON object');
    error.status = 400;
    throw error;
  }
  return value;
}

async function handle(req, res) {
  const url = new URL(req.url ?? '/', `http://${req.headers.host ?? 'localhost'}`);
  const { pathname } = url;
  const method = req.method ?? 'GET';

  if (pathname === '/health') {
    if (method !== 'GET') {
      return sendJson(res, 405, { error: 'method not allowed', path: pathname, allow: 'GET' });
    }
    const probe = await cliProbe();
    return sendJson(res, probe.ok ? 200 : 503, {
      service: 'uvo-node',
      kind: KIND,
      ok: probe.ok,
      cli: probe.ok ? { bin: CLI_BIN, version: probe.version } : { bin: CLI_BIN, error: probe.error },
      network: false,
      consensus: false,
      p2p: false,
      note: DISCLAIMER,
    });
  }

  if (pathname === '/v1/specs') {
    if (method !== 'GET') {
      return sendJson(res, 405, { error: 'method not allowed', path: pathname, allow: 'GET' });
    }
    let text;
    try {
      text = readFileSync(REGISTRY_FILE, 'utf8');
    } catch (error) {
      return sendJson(res, 500, {
        error: 'cannot read the spec registry',
        file: 'spec/registry.json',
        detail: String(error.message ?? error),
      });
    }
    res.writeHead(200, {
      'content-type': 'application/json; charset=utf-8',
      'content-length': Buffer.byteLength(text),
    });
    return res.end(text);
  }

  if (pathname === '/v1/conformance') {
    if (method !== 'POST') {
      return sendJson(res, 405, { error: 'method not allowed', path: pathname, allow: 'POST' });
    }
    let body;
    try {
      body = parseOptionalJsonBody(await readBody(req));
    } catch (error) {
      return sendJson(res, error.status ?? 400, { error: String(error.message ?? error) });
    }
    const outcome = await runHarness({ requireComplete: body.requireComplete === true });
    if (!outcome.spawned) {
      return sendJson(res, 502, {
        error: 'failed to launch the conformance harness',
        harness: 'conformance/harness/run.mjs',
        detail: outcome.error,
      });
    }
    if (!outcome.report) {
      return sendJson(res, 502, {
        error: 'the conformance harness did not return a JSON report',
        harness: 'conformance/harness/run.mjs',
        exitStatus: outcome.exitStatus,
        stderr: outcome.stderr,
      });
    }
    // The harness's own `ok` field carries the verdict; a disagreement is a valid
    // report (`ok: false`), not an HTTP error.
    return sendJson(res, 200, outcome.report);
  }

  return sendJson(res, 404, { error: 'not found', path: pathname });
}

const server = createServer((req, res) => {
  handle(req, res).catch((error) => {
    if (!res.headersSent) {
      sendJson(res, 500, { error: 'internal error', detail: String(error?.message ?? error) });
    } else {
      res.end();
    }
  });
});

server.on('clientError', (_error, socket) => {
  socket.end('HTTP/1.1 400 Bad Request\r\n\r\n');
});

server.listen(PORT, HOST, () => {
  process.stdout.write(
    [
      `uvo-node listening on http://${HOST}:${PORT}`,
      `  UVO_CLI_BIN = ${CLI_BIN}`,
      `  repo root   = ${REPO_ROOT}`,
      `  ${DISCLAIMER}`,
      '',
    ].join('\n'),
  );
});

process.on('SIGINT', () => server.close(() => process.exit(0)));
process.on('SIGTERM', () => server.close(() => process.exit(0)));
