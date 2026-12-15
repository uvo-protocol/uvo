#!/usr/bin/env node
// UVO differential conformance harness.
//
// Runs every frozen vector file against every implementation listed in
// `implementations.json` and requires that they all agree: each implementation
// must pass every vector. With `--require-complete` it additionally requires at
// least two implementations and at least one vector of each kind, so the
// "two independent implementations" launch gate cannot be claimed by a single
// implementation passing its own tests.
//
// Usage:
//   node conformance/harness/run.mjs [--require-complete] [--json]
//
// Set UVO_CLI_BIN to a prebuilt `uvo` binary to skip `cargo run` for the Rust
// reference implementation.

import { spawnSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, '..', '..');
const conformanceDir = join(repoRoot, 'conformance');

const argv = process.argv.slice(2);
const requireComplete = argv.includes('--require-complete');
const emitJson = argv.includes('--json');

function collectVectors(dir, out) {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    const stat = statSync(path);
    if (stat.isDirectory()) {
      if (name === 'implementations' || name === 'harness') continue;
      collectVectors(path, out);
    } else if (name.endsWith('.json')) {
      try {
        const doc = JSON.parse(readFileSync(path, 'utf8'));
        if (doc.kind) out.push({ path, kind: doc.kind });
      } catch {
        // Not a vector file; ignore.
      }
    }
  }
}

/**
 * The vectors an implementation declares for ITSELF, as file paths relative to
 * the repository root. Each must parse to an object carrying a string `kind`.
 * These are fed to that implementation alone and are never joined to the shared
 * corpus, so a kind only one implementation implements (the transport refusals)
 * does not reach the economic implementations and does not join the reference
 * engine's "every vector file" walk over `conformance/`.
 */
function ownVectors(paths) {
  const out = [];
  for (const rel of paths) {
    const path = join(repoRoot, rel);
    try {
      const doc = JSON.parse(readFileSync(path, 'utf8'));
      if (doc.kind) out.push({ path, kind: doc.kind });
    } catch {
      // Not a vector file; ignore.
    }
  }
  return out;
}

function runImplementation(impl, vectorPath) {
  const file = relative(repoRoot, vectorPath).replaceAll('\\', '/');
  let command;
  let args;
  if (impl.binEnv && process.env[impl.binEnv]) {
    command = process.env[impl.binEnv];
    args = [...(impl.binArgs ?? []), file];
  } else {
    command = impl.command[0];
    args = [...impl.command.slice(1), file];
  }
  const result = spawnSync(command, args, { cwd: repoRoot, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  const stdout = result.stdout ?? '';
  let parsed = null;
  try {
    parsed = JSON.parse(stdout.trim().split('\n').pop());
  } catch {
    parsed = null;
  }
  return { status: result.status, parsed, stderr: (result.stderr ?? '').slice(-2000) };
}

function main() {
  const manifest = JSON.parse(readFileSync(join(here, 'implementations.json'), 'utf8'));
  const implementations = manifest.implementations ?? [];
  const vectors = [];
  collectVectors(conformanceDir, vectors);
  vectors.sort((a, b) => a.path.localeCompare(b.path));

  const failures = [];
  const perImplementation = new Map();

  for (const impl of implementations) {
    // An implementation may declare the vector kinds it handles (default
    // ["*"]). The harness then only feeds it vectors of those kinds, so a
    // codec-only binding can be registered without being handed a scenario
    // file it cannot run.
    //
    // An implementation may instead declare its OWN `vectors` (paths relative
    // to the repo root); those are fed to IT ALONE and are never added to the
    // shared corpus.
    const applicable = Array.isArray(impl.vectors)
      ? ownVectors(impl.vectors)
      : (impl.kinds ?? ["*"]).includes("*")
        ? vectors
        : vectors.filter((v) => (impl.kinds ?? ["*"]).includes(v.kind));
    let passedFiles = 0;
    for (const vector of applicable) {
      const outcome = runImplementation(impl, vector.path);
      const ok = outcome.parsed?.passed === true;
      if (ok) passedFiles += 1;
      else {
        const failing = (outcome.parsed?.results ?? []).filter((r) => !r.ok).map((r) => `${r.id}: ${r.detail}`);
        failures.push({
          impl: impl.id,
          file: relative(repoRoot, vector.path).replaceAll('\\', '/'),
          reason: outcome.parsed ? failing.join('; ') || 'reported not passed' : `no JSON verdict (exit ${outcome.status}): ${outcome.stderr}`,
        });
      }
    }
    perImplementation.set(impl.id, { passed: passedFiles, total: applicable.length });
  }

  let complete = true;
  if (requireComplete) {
    if (implementations.length < 2) {
      complete = false;
      failures.push({ impl: '-', file: '-', reason: 'fewer than two implementations are registered' });
    }
    const kinds = new Set(vectors.map((v) => v.kind));
    for (const required of ['encoding', 'rejections', 'scenario']) {
      if (!kinds.has(required)) {
        complete = false;
        failures.push({ impl: '-', file: '-', reason: `no '${required}' vectors found` });
      }
    }
  }

  const ok = failures.length === 0 && complete;

  if (emitJson) {
    // One compact line: this is the machine-readable contract, consumed by
    // `apps/uvo-node` (which reads the last line) and by the per-implementation
    // driver above, which parses each child's stdout the same way.
    process.stdout.write(
      `${JSON.stringify({ ok, implementations: [...perImplementation].map(([id, r]) => ({ id, passed: r.passed, total: r.total })), vectors: vectors.length, failures })}\n`,
    );
  } else {
    console.log(`UVO differential conformance: ${vectors.length} vector file(s), ${implementations.length} implementation(s)`);
    for (const [id, r] of perImplementation) {
      console.log(`  ${id}: ${r.passed}/${r.total} vector files passed`);
    }
    if (failures.length) {
      console.log('\nFailures:');
      for (const failure of failures) console.log(`  [${failure.impl}] ${failure.file}: ${failure.reason}`);
    }
    console.log(`\n${ok ? 'CONFORMANCE OK' : 'CONFORMANCE FAILED'}`);
  }

  // Set the exit code and let Node flush stdout before exiting. `process.exit()`
  // here would truncate the JSON report when stdout is a pipe (the harness is
  // driven by a parent process), which reads as "no JSON verdict".
  process.exitCode = ok ? 0 : 1;
}

main();
