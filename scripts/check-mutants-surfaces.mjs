#!/usr/bin/env node
// Run the OUT-OF-WORKSPACE mutation surfaces and FAIL (exit 1) if any mutant
// SURVIVED on any of them.
//
// The root `cargo mutants --workspace` run (scripts/check-mutants.mjs) covers the
// 14 files that belong to the cargo workspace. Three surfaces are their own
// workspaces -- `benchmarks`, `sdk/wasm` and `fuzz` are each excluded from (or
// outside) the root manifest -- so they can never ride in that run. Each carries
// its own `.cargo/mutants.toml`; this script runs cargo-mutants with the surface
// directory as the working directory, so cargo-mutants discovers that config and
// writes its report to `<surface>/target/mutants.out`.
//
// Usage:
//   node scripts/check-mutants-surfaces.mjs
//
// Exit codes:
//   0  every surface caught every generated mutant
//   1  at least one mutant SURVIVED on some surface
//   2  a surface produced no report (a setup problem)

import { spawnSync } from "node:child_process";
import { readFileSync, existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");

// Each entry: the surface directory, and what it covers.
const surfaces = [
  ["benchmarks", "the benchmark harness"],
  ["sdk/wasm", "the wasm SDK bindings"],
  ["fuzz", "the fuzz harness helpers"],
];

function nonEmptyLines(file) {
  if (!existsSync(file)) return [];
  return readFileSync(file, "utf8")
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l.length > 0);
}

let status = 0;
let totalMissed = 0;

for (const [rel, what] of surfaces) {
  const dir = join(root, rel);
  console.log(`\n=== ${rel} (${what}) : cargo mutants --timeout 120 ===`);

  const run = spawnSync("cargo", ["mutants", "--timeout", "120"], {
    cwd: dir,
    stdio: "inherit",
    shell: false,
  });

  const outDir = join(dir, "target", "mutants.out");
  if (!existsSync(outDir)) {
    console.error(
      `check-mutants-surfaces: no report at ${outDir} (cargo-mutants exited ${run.status}).`,
    );
    status = 2;
    continue;
  }

  const caught = nonEmptyLines(join(outDir, "caught.txt"));
  const missed = nonEmptyLines(join(outDir, "missed.txt"));
  const unviable = nonEmptyLines(join(outDir, "unviable.txt"));
  console.log(
    `${rel}: caught ${caught.length}, missed ${missed.length}, unviable ${unviable.length}`,
  );

  if (missed.length > 0) {
    for (const m of missed) console.error(`  SURVIVOR ${rel}/${m}`);
    totalMissed += missed.length;
    status = status === 2 ? 2 : 1;
  }
}

if (status === 2) {
  console.error("\ncheck-mutants-surfaces: FAIL - a surface produced no report.");
  process.exit(2);
}
if (status === 1) {
  console.error(`\ncheck-mutants-surfaces: FAIL - ${totalMissed} surviving mutant(s).`);
  process.exit(1);
}

console.log("\ncheck-mutants-surfaces: PASS - every surface caught every generated mutant.");
process.exit(0);
