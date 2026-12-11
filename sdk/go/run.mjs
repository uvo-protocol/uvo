#!/usr/bin/env node
// Launcher for the Go SDK's conformance harness adapter (`cmd/uvoharness`).
//
// It only compiles the adapter and runs it, forwarding stdout, stderr and the
// exit code. It exists because spawning the Go toolchain (`go build` / `go run`)
// through Node's `spawnSync` hangs on Windows: the `go` process starts a compiler
// grandchild that inherits the parent's stdout pipe and keeps it open, so the
// pipe never reaches EOF and the caller waits forever (the same reason
// `conformance/implementations/independent-go/run.mjs` exists). Building with
// `stdio: "ignore"` removes that pipe, and the compiled binary then runs
// correctly under `spawnSync` with piped stdio — which is how the differential
// harness invokes an implementation.
//
// Usage: node run.mjs <vector-file>

import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, join, resolve } from 'node:path';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';

const here = dirname(fileURLToPath(import.meta.url)); // sdk/go
const repoRoot = resolve(here, '..', '..'); // repository root
const vector = process.argv[2];

if (!vector) {
  process.stderr.write('usage: node sdk/go/run.mjs <vector-file>\n');
  process.exitCode = 2;
} else {
  const buildDir = mkdtempSync(join(tmpdir(), 'uvo-sdk-go-harness-'));
  const bin = join(buildDir, process.platform === 'win32' ? 'uvoharness.exe' : 'uvoharness');

  const build = spawnSync('go', ['build', '-o', bin, './cmd/uvoharness'], {
    cwd: here,
    stdio: 'ignore',
    timeout: 120000,
  });

  if (build.error || build.status !== 0) {
    process.stderr.write(`go build failed (status ${build.status}): ${build.error ?? ''}\n`);
    rmSync(buildDir, { recursive: true, force: true });
    process.exitCode = 2;
  } else {
    // cwd = repo root so the repo-root-relative vector path resolves.
    const run = spawnSync(bin, [vector], { cwd: repoRoot, encoding: 'utf8', timeout: 120000 });
    rmSync(buildDir, { recursive: true, force: true });
    process.stdout.write(run.stdout ?? '');
    if (run.stderr) process.stderr.write(run.stderr);
    process.exitCode = run.status ?? 1;
  }
}
