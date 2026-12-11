#!/usr/bin/env node
// A blocking gate for the TLA+ model in `formal/tla/`.
//
// It runs TLC (the TLA+ model checker) over `UvoTransition.tla` + its config and
// FAILS (exit 1) unless TLC reports that no error was found and that no state was
// left on the queue. A counterexample means an invariant the model states is
// broken by the transition relation -- the model has regressed.
//
// The model is a bounded MODEL, not a refinement proof (see formal/tla/README.md):
// passing this gate says the six stated invariants hold over the reachable states
// of the abstraction, nothing about the Rust. It exists so the model cannot
// silently rot, matching the repo's rule that "a level is met only if a command
// shows it".
//
// TLC resolves the module BY NAME from the current directory and writes its
// `states/` metadata beside it. This script therefore copies the two files into a
// throwaway directory under the OS temp dir and runs TLC THERE, so the repository
// tree is never dirtied by a state directory.
//
// Usage:
//   node scripts/check-formal.mjs
//
// tla2tools.jar is located in this order (the first that exists wins):
//   1. $UVO_TLA2TOOLS_JAR                        (explicit override)
//   2. <repo>/.copilot-tmp/tla2tools.jar         (the local download location)
//   3. <os tmp>/uvo-tla2tools/tla2tools.jar      (the per-machine cache, and the
//                                                download target in CI)
// If none exists the jar is downloaded from the TLA+ releases to location 3.
//
// Exit codes:
//   0  TLC completed with "No error has been found." and "0 states left on queue."
//   1  TLC reported an error / a counterexample trace (an invariant failed)
//   2  the check could not run (no java, no jar and the download failed)

import { spawnSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, "..");
const tlaDir = join(repoRoot, "formal", "tla");

const JAR_URL =
  "https://github.com/tlaplus/tlaplus/releases/latest/download/tla2tools.jar";

// --- 1. Locate (or fetch) tla2tools.jar -------------------------------------

const cacheJar = join(tmpdir(), "uvo-tla2tools", "tla2tools.jar");
const candidates = [
  process.env.UVO_TLA2TOOLS_JAR,
  join(repoRoot, ".copilot-tmp", "tla2tools.jar"),
  cacheJar,
];

let jarPath = candidates.find((p) => p && existsSync(p));

if (!jarPath) {
  console.log(`check-formal: tla2tools.jar not found locally; downloading from ${JAR_URL}`);
  try {
    mkdirSync(dirname(cacheJar), { recursive: true });
    const res = await fetch(JAR_URL, { signal: AbortSignal.timeout(120_000) });
    if (!res.ok) {
      throw new Error(`HTTP ${res.status} ${res.statusText}`);
    }
    const bytes = Buffer.from(await res.arrayBuffer());
    if (bytes.length < 100_000) {
      // A redirect page or an error page is far smaller than the real jar (~2 MB).
      throw new Error(`downloaded only ${bytes.length} bytes (not a jar?)`);
    }
    writeFileSync(cacheJar, bytes);
    jarPath = cacheJar;
    console.log(`check-formal: downloaded ${bytes.length} bytes to ${cacheJar}`);
  } catch (err) {
    console.error(
      `\ncheck-formal: FAIL (setup) - could not obtain tla2tools.jar (${err.message}).\n` +
        `  Download it manually and point $UVO_TLA2TOOLS_JAR at it, or place it at\n` +
        `  ${join(repoRoot, ".copilot-tmp", "tla2tools.jar")}.`,
    );
    process.exit(2);
  }
}

console.log(`check-formal: using ${jarPath}`);

// --- 2. Verify java is on PATH ----------------------------------------------

const javaVersion = spawnSync("java", ["-version"], { encoding: "utf8" });
if (javaVersion.error || javaVersion.status !== 0) {
  console.error(
    `\ncheck-formal: FAIL (setup) - 'java' is not runnable (${javaVersion.error?.message ?? `exit ${javaVersion.status}`}).\n` +
      `  TLC needs Java 11+ on the PATH.`,
  );
  process.exit(2);
}

// --- 3. Copy the module + config into a throwaway working directory ---------

const workDir = mkdtempSync(join(tmpdir(), "uvo-tlc-"));
for (const file of ["UvoTransition.tla", "UvoTransition.cfg"]) {
  copyFileSync(join(tlaDir, file), join(workDir, file));
}

// --- 4. Run TLC --------------------------------------------------------------

const args = [
  "-XX:+UseParallelGC",
  "-cp",
  jarPath,
  "tlc2.TLC",
  "-deadlock",
  "-workers",
  "4",
  "-config",
  "UvoTransition.cfg",
  "UvoTransition.tla",
];

console.log(`check-formal: java ${args.join(" ")}\n`);

const run = spawnSync("java", args, {
  cwd: workDir,
  encoding: "utf8",
  // TLC can take a minute on a cold JVM; bound it so a wedged run fails the gate
  // instead of hanging the job.
  timeout: 10 * 60 * 1000,
  maxBuffer: 16 * 1024 * 1024,
});

const output = `${run.stdout ?? ""}${run.stderr ?? ""}`;
process.stdout.write(output);

// --- 5. Decide ---------------------------------------------------------------

function lastMatch(re, text) {
  const m = [...text.matchAll(re)];
  return m.length ? m[m.length - 1] : null;
}

const distinct = lastMatch(/(\d+) distinct states? found/g, output);
const applied = lastMatch(/state: (\S+)/g, output); // present only on a trace

const ok =
  output.includes("No error has been found.") &&
  output.includes("0 states left on queue.") &&
  run.status === 0;

if (!ok) {
  console.error(
    `\ncheck-formal: FAIL - TLC did not report a clean model check ` +
      `(exit ${run.status}${applied ? `, reached state ${applied[1]}` : ""}).`,
  );
  process.exit(1);
}

console.log(
  `\ncheck-formal: PASS - TLC found no error` +
    (distinct ? `; ${distinct[1]} distinct states.` : `.`),
);
process.exit(0);
