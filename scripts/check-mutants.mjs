#!/usr/bin/env node
// A gate wrapper for `cargo mutants` over the UVO reference implementation.
//
// It runs mutation testing over the scope in `.cargo/mutants.toml` (widened
// crate by crate, see docs/mutation-testing.md) and then FAILS (exit 1) if any
// mutant SURVIVED. A survivor means the code's behaviour was changed and every
// test still passed: that behaviour is not actually pinned by any test.
//
// Usage:
//   node scripts/check-mutants.mjs [cargo-mutants args...]
//
// Defaults are inserted only when absent:
//   --workspace        (mutate every package the configured globs select; this
//                      is what makes a multi-crate scope work -- a single `-p`
//                      would mutate only one package)
//   --timeout 300      (per-mutant wall-clock bound, which is ALSO the bound on
//                      the unmutated baseline run: the baseline executes the
//                      whole workspace suite once, and since the wire round
//                      (GD-0023) that suite carries real sockets and
//                      process-per-member tests -- measured 115 s of test time
//                      on an idle machine, so 120 s was no longer a bound, it
//                      was a coin toss. 300 s keeps a hanging mutant bounded
//                      while letting the baseline finish under load.)
// Everything else on the command line is forwarded to cargo-mutants verbatim,
// so a run can be narrowed, e.g.:
//   node scripts/check-mutants.mjs -F "replace trusted -> bool with true"
//   node scripts/check-mutants.mjs -- <cargo-test-filter>
//
// Exit codes:
//   0  every mutant was caught (or no mutants were generated)
//   1  at least one mutant SURVIVED
//   2  cargo-mutants could not run / produced no mutants.out (setup problem)

import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, "..");
// The report location matches `output = "target"` in .cargo/mutants.toml, so
// it lands under the git-ignored /target directory rather than the repo root.
const outDir = join(repoRoot, "target", "mutants.out");

const userArgs = process.argv.slice(2);
const hasFlag = (...names) =>
  userArgs.some((a) => names.includes(a) || names.some((n) => a.startsWith(n + "=")));

const args = [];
if (!hasFlag("-p", "--package", "--workspace")) args.push("--workspace");
  if (!hasFlag("-t", "--timeout")) args.push("--timeout", "300");
args.push(...userArgs);

console.log(`check-mutants: cargo mutants ${args.join(" ")}\n`);

// Invalidate the previous report BEFORE the run, because the report directory
// lives under `target/` and the CI cache restores it: a report from an earlier
// run is present when this one starts. If cargo-mutants fails before writing a
// new report, reading the stale files would turn that failure into a PASS on
// the previous run's numbers - measured 2026-12-18: a shard job with an invalid
// `--shard 4/4` argument exited in 27 s and "passed" on the report restored
// from the cache. With the directory removed first, a run that produced no
// report fails the existsSync check below (exit 2) instead of passing.
rmSync(outDir, { recursive: true, force: true });

const startedAt = Date.now();
const run = spawnSync("cargo", ["mutants", ...args], {
  cwd: repoRoot,
  stdio: "inherit",
  // No shell: arguments such as `-F "delete ! in apply_bind_identity"` contain
  // spaces and must reach cargo-mutants as one argument, not be re-split.
  shell: false,
});
// Wall clock, measured here rather than transcribed by hand: the runtime is part
// of what the record claims, and a number typed from memory is a number nobody
// can check. `outcomes.json` cannot supply it (it carries per-phase durations,
// which sum across every mutant), so the wrapper is the only component that sees
// the run from start to finish.
const wallMs = Date.now() - startedAt;

// cargo-mutants writes mutants.out/ in the working directory, with one file per
// outcome. Those text files are authoritative: one mutant per line, no header.
// (mutants.json lists the generated mutants but carries no outcome, so it is
// not used here.)
function nonEmptyLines(file) {
  const p = join(outDir, file);
  if (!existsSync(p)) return [];
  return readFileSync(p, "utf8")
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l.length > 0);
}

if (!existsSync(outDir)) {
  console.error(
    `\ncheck-mutants: no mutants.out found at ${outDir} (cargo-mutants exited ${run.status}).`,
  );
  process.exit(2);
}

const caught = nonEmptyLines("caught.txt");
const survivors = nonEmptyLines("missed.txt");
const unviable = nonEmptyLines("unviable.txt");
const timeout = nonEmptyLines("timeout.txt");
const generated = caught.length + survivors.length + unviable.length + timeout.length;

console.log("\ncheck-mutants summary");
console.log(`  generated : ${generated}`);
console.log(`  caught    : ${caught.length}`);
console.log(`  missed    : ${survivors.length}`);
console.log(`  unviable  : ${unviable.length}`);
console.log(`  timeout   : ${timeout.length}`);

if (survivors.length > 0) {
  console.log("\nSURVIVING MUTANTS (the code changed and every test still passed):");
  for (const s of survivors) console.log(`  ${s}`);
  console.error(`\ncheck-mutants: FAIL - ${survivors.length} surviving mutant(s).`);
  process.exit(1);
}

if (generated === 0) {
  console.error("\ncheck-mutants: FAIL - no mutants were generated (check the scope in .cargo/mutants.toml).");
  process.exit(2);
}

// The measured wall clock, as a whole number of minutes (the unit the documents
// quote), written beside the outcome files so `check-mutation-doc.mjs
// --from-target` can record it without a human retyping it.
const runtimeMinutes = Math.max(1, Math.round(wallMs / 60_000));
writeFileSync(join(outDir, "duration.txt"), `${runtimeMinutes}m\n`);
console.log(`\ncheck-mutants: runtime ${runtimeMinutes}m (wall clock, written to duration.txt)`);

console.log("\ncheck-mutants: PASS - every generated mutant was caught.");
process.exit(0);
