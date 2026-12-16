#!/usr/bin/env node
// A blocking gate for the TLA+ model in `formal/tla/`.
//
// It runs TLC (the TLA+ model checker) over `UvoTransition.tla` + its config and
// FAILS (exit 1) unless TLC reports that no error was found and that no state was
// left on the queue. A counterexample means an invariant the model states is
// broken by the transition relation -- the model has regressed.
//
// It checks EVERY model in `formal/tla/` registered in MODELS below: today the
// economic transition model `UvoTransition`, the single-round ordering model
// `UvoOrdering`, the HotStuff 3-chain commit model `UvoHotstuff`, the
// partition-protection model `UvoPartition` and the fork-resolution model
// `UvoFork`. It ALSO fails if a model's config
// INVARIANTS list is not exactly the set the gate requires: TLC checks only what
// the config names, so deleting a line would make the model check pass while
// checking LESS. That list is the mutation guard -- remove an invariant from a
// config and the gate goes red.
//
// Each model is a bounded MODEL, not a refinement proof (see formal/tla/README.md):
// passing this gate says the stated invariants hold over the reachable states of
// each abstraction, nothing about the Rust. It exists so the models cannot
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
  readFileSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, "..");
const tlaDir = join(repoRoot, "formal", "tla");

// The models the gate checks, each with the invariants its config MUST list. This
// is the regression guard: TLC checks only the names a config lists, so a deleted
// line would let a model check pass while checking less. Removing any name here (or
// from the model's .cfg) fails the gate.
const MODELS = [
  {
    module: "UvoTransition",
    invariants: [
      "TypeOK",
      "Inv01Conservation",
      "Inv02NoDoubleSpend",
      "Inv03Authorised",
      "Inv04IssuerOnly",
      "Inv08TrustedDevice",
      "Inv09Delegation",
      "Inv10DomainSeparation",
      "Inv12NoReplay",
      "Inv13Locks",
      "Inv14AssetDistinct",
      "Inv18IdentityContinuity",
      "Inv20CrossDomain",
    ],
  },
  {
    module: "UvoOrdering",
    invariants: ["TypeOK", "Agreement", "NoSplitView", "QuorumAgreement"],
  },
  {
    module: "UvoHotstuff",
    invariants: ["TypeOK", "CommittedAgreement"],
  },
  {
    module: "UvoPartition",
    invariants: ["TypeOK", "NoTwoConflictingFinal"],
  },
  {
    module: "UvoFork",
    invariants: ["TypeOK", "NoReorgOfCommitted"],
  },
];

// Parse the identifiers under INVARIANTS in a TLC config: every token on the lines
// after the `INVARIANTS` keyword, up to a blank line or the next ALL-CAPS keyword.
// `\*` starts a comment in a TLC config; `#` is tolerated too.
function parseCfgInvariants(text) {
  const names = [];
  let inBlock = false;
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.replace(/\\\*.*$/, "").replace(/#.*$/, "").trim();
    if (!inBlock) {
      if (/^INVARIANTS\b/i.test(line)) inBlock = true;
      continue;
    }
    if (line === "") break;
    if (/^[A-Z][A-Z0-9_-]*$/.test(line)) break;
    for (const tok of line.split(/\s+/)) names.push(tok);
  }
  return names;
}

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

// --- 2b. Check each model's config and run TLC on it -------------------------

function lastMatch(re, text) {
  const m = [...text.matchAll(re)];
  return m.length ? m[m.length - 1] : null;
}

let failed = false;

for (const model of MODELS) {
  const { module, invariants: expected } = model;

  const cfgText = readFileSync(join(tlaDir, `${module}.cfg`), "utf8");
  const listed = parseCfgInvariants(cfgText);
  const missing = expected.filter((n) => !listed.includes(n));
  const extra = listed.filter((n) => !expected.includes(n));

  if (missing.length > 0 || extra.length > 0) {
    console.error(
      `\ncheck-formal: FAIL - ${module}.cfg's INVARIANTS list does not match the ` +
        `${expected.length} invariants this gate requires.\n` +
        (missing.length ? `  missing: ${missing.join(", ")}\n` : "") +
        (extra.length ? `  unexpected: ${extra.join(", ")}\n` : "") +
        `  (TLC checks only what the config names; a deleted line would silently weaken the model.)`,
    );
    failed = true;
    continue;
  }

  console.log(
    `check-formal: ${module}: config lists all ${expected.length} expected invariants.`,
  );

  // Copy the module + config into a throwaway working directory, so TLC's
  // `states/` metadata never dirties the tree.
  const workDir = mkdtempSync(join(tmpdir(), "uvo-tlc-"));
  for (const file of [`${module}.tla`, `${module}.cfg`]) {
    copyFileSync(join(tlaDir, file), join(workDir, file));
  }

  const args = [
    "-XX:+UseParallelGC",
    "-cp",
    jarPath,
    "tlc2.TLC",
    "-deadlock",
    "-workers",
    "4",
    "-config",
    `${module}.cfg`,
    `${module}.tla`,
  ];

  console.log(`check-formal: ${module}: java ${args.join(" ")}\n`);

  const run = spawnSync("java", args, {
    cwd: workDir,
    encoding: "utf8",
    // TLC can take a minute on a cold JVM; bound it so a wedged run fails the gate
    // instead of hanging the job.
    timeout: 12 * 60 * 1000,
    maxBuffer: 32 * 1024 * 1024,
  });

  const output = `${run.stdout ?? ""}${run.stderr ?? ""}`;
  process.stdout.write(output);

  const distinct = lastMatch(/(\d+) distinct states? found/g, output);
  const applied = lastMatch(/state: (\S+)/g, output); // present only on a trace

  const ok =
    output.includes("No error has been found.") &&
    output.includes("0 states left on queue.") &&
    run.status === 0;

  if (!ok) {
    console.error(
      `\ncheck-formal: FAIL - ${module}: TLC did not report a clean model check ` +
        `(exit ${run.status}${applied ? `, reached state ${applied[1]}` : ""}).`,
    );
    failed = true;
    continue;
  }

  console.log(
    `check-formal: ${module}: PASS - TLC found no error` +
      (distinct ? `; ${distinct[1]} distinct states.` : `.`),
  );
}

if (failed) {
  process.exit(1);
}

console.log(`\ncheck-formal: PASS - ${MODELS.length} model(s) checked cleanly.`);
process.exit(0);
