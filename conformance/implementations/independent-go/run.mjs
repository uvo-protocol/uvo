#!/usr/bin/env node
// Launcher for the independent Go implementation of UVO.
//
// Every byte of conformance logic lives in `main.go`; this file only compiles
// that program and runs it, forwarding stdout, stderr and the exit code. It
// exists because spawning the Go toolchain (`go build` / `go run`) through
// Node's `spawnSync` hangs on Windows: the `go` process starts a compiler
// grandchild that inherits the parent's stdout pipe and keeps it open, so the
// pipe never reaches EOF and the caller waits forever. Building with
// `stdio: "ignore"` removes that pipe, so the build returns promptly, and the
// compiled binary then runs correctly under `spawnSync` with piped stdio - which
// is exactly how the differential harness invokes an implementation.
//
// Usage: node run.mjs <vector-file>

import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, join, resolve } from 'node:path';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, '..', '..', '..');
const source = join(here, 'main.go');
const vector = process.argv[2];

if (!vector) {
  process.stderr.write('usage: node run.mjs <vector-file>\n');
  process.exitCode = 2;
} else {
  const buildDir = mkdtempSync(join(tmpdir(), 'uvo-independent-go-'));
  const bin = join(buildDir, process.platform === 'win32' ? 'independent-go.exe' : 'independent-go');

  const build = spawnSync('go', ['build', '-o', bin, source], {
    cwd: repoRoot,
    stdio: 'ignore',
    timeout: 120000,
  });

  if (build.error || build.status !== 0) {
    process.stderr.write(`go build failed (status ${build.status}): ${build.error ?? ''}\n`);
    rmSync(buildDir, { recursive: true, force: true });
    process.exitCode = 2;
  } else {
    const run = spawnSync(bin, [vector], { cwd: repoRoot, encoding: 'utf8', timeout: 120000 });
    rmSync(buildDir, { recursive: true, force: true });
    // Write the child's streams and set the exit code; Node flushes stdout
    // before exiting, so `process.exit()` (which would truncate a piped stdout)
    // is deliberately not used.
    process.stdout.write(run.stdout ?? '');
    if (run.stderr) process.stderr.write(run.stderr);
    process.exitCode = run.status ?? 1;
  }
}
