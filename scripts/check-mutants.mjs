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
//   0  every mutant was caught
//   1  at least one mutant SURVIVED
//   2  cargo-mutants could not run, produced no mutants.out, generated no
//      mutant, or did NOT FINISH: it exited with a status that is not one of its
//      verdicts, or the report holds an outcome for fewer mutants than the run
//      listed. Measured 2026-12-30: two gate runs shared `target/mutants.out`,
//      cargo-mutants aborted with `Error: The file exists. (os error 80)` after
//      1008 of 2041 mutants, and this wrapper printed PASS and exited 0, because
//      it counted the outcome files and looked at nothing else.
//      It also exits 2, before touching anything, when ANOTHER gate is running in
//      this clone: the second wrapper of that day removed the first one's report
//      directory under it (the `rmSync` below), which is what broke both runs.
//      The lock is `target/mutants.gate.lock`; one left by a process that is gone
//      is taken over.
//
//   node scripts/check-mutants.mjs --self-test
// drives the verdict with fixtures (no cargo, no report), the measured truncated
// run among them.

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, "..");
// The report location matches `output = "target"` in .cargo/mutants.toml, so
// it lands under the git-ignored /target directory rather than the repo root.
const outDir = join(repoRoot, "target", "mutants.out");
const lockPath = join(repoRoot, "target", "mutants.gate.lock");

/**
 * What to do about the gate lock, as a pure function so the self-test can drive
 * it: `holder` is the parsed lock file (or null when there is none, or it does
 * not parse), `alive` says whether a process id is still running.
 */
function lockDecision(holder, alive) {
  if (!holder || !Number.isInteger(holder.pid)) return { take: true, stale: holder !== null };
  if (alive(holder.pid)) return { take: false, holder };
  return { take: true, stale: true };
}

function processAlive(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    // EPERM: the process exists and belongs to someone else. Anything else
    // (ESRCH) means it is gone.
    return error.code === "EPERM";
  }
}

function readLock() {
  try {
    return JSON.parse(readFileSync(lockPath, "utf8"));
  } catch {
    return null;
  }
}

/** Take the gate lock or exit 2 naming the gate that holds it. */
function takeLock(commandLine) {
  mkdirSync(dirname(lockPath), { recursive: true });
  const mine = JSON.stringify({ pid: process.pid, started: new Date().toISOString(), command: commandLine });
  for (let attempt = 0; attempt < 2; attempt++) {
    try {
      // `wx`: fails when the file exists, so two wrappers starting together
      // cannot both believe they hold it.
      writeFileSync(lockPath, `${mine}\n`, { flag: "wx" });
      process.on("exit", () => {
        const held = readLock();
        if (held && held.pid === process.pid) rmSync(lockPath, { force: true });
      });
      return;
    } catch (error) {
      if (error.code !== "EEXIST") throw error;
      const decision = lockDecision(readLock(), processAlive);
      if (!decision.take) {
        console.error(
          `check-mutants: FAIL - another mutation gate is running in this clone (pid ${decision.holder.pid}, ` +
            `started ${decision.holder.started}: ${decision.holder.command}). Two gates share ` +
            "target/mutants.out and destroy each other's report. Wait for it, or stop it; nothing was touched.",
        );
        process.exit(2);
      }
      // Left behind by a process that is gone: remove it and try once more.
      rmSync(lockPath, { force: true });
    }
  }
  console.error(`check-mutants: FAIL - could not take ${lockPath}; nothing was touched.`);
  process.exit(2);
}

// The statuses with which cargo-mutants reports a verdict over the whole list:
// 0 every mutant caught, 2 at least one missed, 3 at least one timed out. Any
// other status (1 usage, 4 the baseline failed, an internal error, a signal) is
// a run that did not get to the end of its list.
const VERDICT_STATUSES = [0, 2, 3];

/**
 * The wrapper's verdict, as a pure function of what the run left behind, so the
 * self-test can drive it with fixtures.
 *
 * `listed` is the number of mutants the run set out to test (the rows of its own
 * `mutants.json`), or null when that is not known.
 */
function verdictOf({ status, signal, caught, missed, unviable, timeout, listed }) {
  const generated = caught + missed + unviable + timeout;
  if (missed > 0) {
    return { exit: 1, message: `FAIL - ${missed} surviving mutant(s).` };
  }
  if (generated === 0) {
    return {
      exit: 2,
      message: "FAIL - no mutants were generated (check the scope in .cargo/mutants.toml).",
    };
  }
  const of = listed === null ? "" : ` of ${listed}`;
  if (signal || !VERDICT_STATUSES.includes(status)) {
    return {
      exit: 2,
      message:
        `FAIL - cargo-mutants did not finish (${signal ? `signal ${signal}` : `exit ${status}`}): ` +
        `the report holds an outcome for ${generated}${of} mutant(s). This is not a measurement; run it again.`,
    };
  }
  if (listed !== null && generated !== listed) {
    return {
      exit: 2,
      message:
        `FAIL - the report holds an outcome for ${generated} mutant(s) but the run listed ${listed}. ` +
        "This is not a measurement; run it again.",
    };
  }
  return { exit: 0, message: "PASS - every generated mutant was caught." };
}

if (process.argv.includes("--self-test")) {
  const fixtures = [
    // The measured failure of 2026-12-30: aborted at 1008 of 2041, nothing missed.
    { name: "aborted run, nothing missed so far", input: { status: 1, signal: null, caught: 836, missed: 0, unviable: 172, timeout: 0, listed: 2041 }, exit: 2 },
    { name: "killed by a signal", input: { status: null, signal: "SIGTERM", caught: 836, missed: 0, unviable: 172, timeout: 0, listed: 2041 }, exit: 2 },
    { name: "verdict status but a short report", input: { status: 0, signal: null, caught: 836, missed: 0, unviable: 172, timeout: 0, listed: 2041 }, exit: 2 },
    { name: "complete run, all caught", input: { status: 0, signal: null, caught: 1706, missed: 0, unviable: 314, timeout: 0, listed: 2020 }, exit: 0 },
    { name: "complete run with a timeout", input: { status: 3, signal: null, caught: 424, missed: 0, unviable: 86, timeout: 1, listed: null }, exit: 0 },
    { name: "complete run, list size unknown", input: { status: 0, signal: null, caught: 424, missed: 0, unviable: 86, timeout: 0, listed: null }, exit: 0 },
    { name: "a survivor", input: { status: 2, signal: null, caught: 1705, missed: 1, unviable: 314, timeout: 0, listed: 2020 }, exit: 1 },
    { name: "a survivor in an aborted run is still named", input: { status: 1, signal: null, caught: 835, missed: 1, unviable: 172, timeout: 0, listed: 2041 }, exit: 1 },
    { name: "nothing generated", input: { status: 0, signal: null, caught: 0, missed: 0, unviable: 0, timeout: 0, listed: 0 }, exit: 2 },
  ];
  const problems = [];
  for (const fixture of fixtures) {
    const got = verdictOf(fixture.input).exit;
    if (got !== fixture.exit) {
      problems.push(`${fixture.name}: expected exit ${fixture.exit}, got ${got}`);
    }
  }
  const exits = new Set(fixtures.map((f) => f.exit));
  if (fixtures.length < 9 || exits.size !== 3) {
    problems.push(`the self-test holds ${fixtures.length} fixture(s) over ${exits.size} exit code(s) (floor 9 over 3)`);
  }
  // The gate lock: a live holder refuses, a dead or unreadable one is taken over.
  const lockFixtures = [
    { name: "no lock", holder: null, alive: () => false, take: true },
    { name: "a live gate holds it", holder: { pid: 4242, started: "t", command: "c" }, alive: (pid) => pid === 4242, take: false },
    { name: "the holder is gone", holder: { pid: 4242, started: "t", command: "c" }, alive: () => false, take: true },
    { name: "a lock without a process id", holder: { started: "t" }, alive: () => true, take: true },
  ];
  for (const fixture of lockFixtures) {
    const got = lockDecision(fixture.holder, fixture.alive).take;
    if (got !== fixture.take) {
      problems.push(`lock, ${fixture.name}: expected take=${fixture.take}, got ${got}`);
    }
  }
  if (!lockFixtures.some((f) => !f.take) || !lockFixtures.some((f) => f.take)) {
    problems.push("the lock self-test no longer holds both a refusal and a take-over");
  }
  if (problems.length > 0) {
    console.error("check-mutants: SELF-TEST FAIL");
    for (const p of problems) console.error(`  ${p}`);
    process.exit(1);
  }
  console.log(
    `check-mutants: SELF-TEST OK (${fixtures.length} fixtures over exit codes 0, 1 and 2: an aborted run, ` +
      "a killed run and a short report fail; a complete run passes; a survivor is named even in an aborted run; " +
      `${lockFixtures.length} lock fixtures: a live gate refuses a second one, a dead holder is taken over)`,
  );
  process.exit(0);
}

const userArgs = process.argv.slice(2);
const hasFlag = (...names) =>
  userArgs.some((a) => names.includes(a) || names.some((n) => a.startsWith(n + "=")));

const args = [];
if (!hasFlag("-p", "--package", "--workspace")) args.push("--workspace");
  if (!hasFlag("-t", "--timeout")) args.push("--timeout", "300");
args.push(...userArgs);

console.log(`check-mutants: cargo mutants ${args.join(" ")}\n`);

// One gate per clone, decided BEFORE the report directory is removed.
takeLock(`cargo mutants ${args.join(" ")}`);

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

// How many mutants this run set out to test: the rows of the `mutants.json` it
// wrote, which is the list AFTER `-F`/`--re` filters and AFTER `--shard`
// (measured: 45 rows for a 45-mutant filtered run, 2041 for the whole scope, and
// 511 for `--shard 0/4 --sharding round-robin` of that scope, the number the tool
// itself announces as "Found 511 mutants to test"). So a shard that stops short
// of its own list fails like any other run.
function listedCount() {
  const p = join(outDir, "mutants.json");
  if (!existsSync(p)) return null;
  try {
    const rows = JSON.parse(readFileSync(p, "utf8"));
    return Array.isArray(rows) ? rows.length : null;
  } catch {
    return null;
  }
}

const verdict = verdictOf({
  status: run.status,
  signal: run.signal,
  caught: caught.length,
  missed: survivors.length,
  unviable: unviable.length,
  timeout: timeout.length,
  listed: listedCount(),
});

console.log("\ncheck-mutants summary");
console.log(`  generated : ${generated}`);
console.log(`  caught    : ${caught.length}`);
console.log(`  missed    : ${survivors.length}`);
console.log(`  unviable  : ${unviable.length}`);
console.log(`  timeout   : ${timeout.length}`);

if (survivors.length > 0) {
  console.log("\nSURVIVING MUTANTS (the code changed and every test still passed):");
  for (const s of survivors) console.log(`  ${s}`);
}

if (verdict.exit !== 0) {
  // No duration.txt for a run that is not a measurement: `check-mutation-doc.mjs
  // --from-target` then has no runtime to record and says so.
  console.error(`\ncheck-mutants: ${verdict.message}`);
  process.exit(verdict.exit);
}

// The measured wall clock, as a whole number of minutes (the unit the documents
// quote), written beside the outcome files so `check-mutation-doc.mjs
// --from-target` can record it without a human retyping it.
const runtimeMinutes = Math.max(1, Math.round(wallMs / 60_000));
writeFileSync(join(outDir, "duration.txt"), `${runtimeMinutes}m\n`);
console.log(`\ncheck-mutants: runtime ${runtimeMinutes}m (wall clock, written to duration.txt)`);

console.log(`\ncheck-mutants: ${verdict.message}`);
process.exit(0);
