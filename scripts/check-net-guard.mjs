#!/usr/bin/env node
// The loopback ordering prototype's equivocation guard is load-bearing, and this
// gate proves it by mutation instead of asserting it in prose.
//
// `crates/uvo-net/src/sim.rs`, inside `run_view`, detects a split view with one
// check:
//
//     if votes.len() > 1 {
//
// Two distinct commitments collected in one view mean the leader equivocated:
// the round is refused with `NetError::SplitView` and no agreement is claimed.
// The behaviour test `an_equivocating_leader_is_detected_as_a_split_view`
// (`crates/uvo-net/tests/ordering.rs`) is named for exactly that rule, so
// deleting the guard MUST make the test fail. Until this gate existed, that was
// only prose -- a claim nothing re-checked.
//
// Per run this gate:
//   * reads the source and asserts the guard text occurs EXACTLY ONCE. Zero
//     means a mutation that would silently do nothing; more than once means an
//     ambiguous mutation that would corrupt the file. Both are findings, not
//     passes;
//   * writes the mutated source (`if votes.len() > 1 {` -> `if false {`), runs
//     the named test, and REQUIRES the command to FAIL. A command that still
//     PASSES is a finding: the guard is not load-bearing;
//   * restores the source from the exact bytes read before the mutation and
//     verifies the restore by sha256;
//   * re-runs the named test on the restored source and requires it to PASS, so
//     the restore is proven rather than assumed.
//
// Usage:
//   node scripts/check-net-guard.mjs
//   node scripts/check-net-guard.mjs --self-test
//
// Exit codes:
//   0  the guard is present once, its removal fails the test, the file is
//      restored byte for byte, and the restored test passes
//   1  a finding (guard absent or ambiguous, the mutation survived, the restore
//      mismatched, or the restored run failed)
//   2  a setup failure (cargo missing, the source unreadable) -- never reported
//      as a pass

import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const SOURCE_REL = "crates/uvo-net/src/sim.rs";
const SOURCE_PATH = join(root, "crates", "uvo-net", "src", "sim.rs");

/** The exact guard text, as it appears in the source. */
const GUARD = "if votes.len() > 1 {";
/** The mutation a suspect would make to delete the guard. */
const MUTATION = "if false {";
/** The behaviour test named for the rule the guard enforces. */
const TEST_NAME = "an_equivocating_leader_is_detected_as_a_split_view";
/** The command whose failure proves the guard is load-bearing. */
const COMMAND = ["cargo", "test", "-p", "uvo-net", "--test", "ordering", TEST_NAME];

const sha256 = (buffer) => createHash("sha256").update(buffer).digest("hex");

/** How many times `needle` appears in `haystack`, non-overlapping. Pure. */
function countOccurrences(haystack, needle) {
  if (needle.length === 0) return 0;
  let count = 0;
  let from = 0;
  for (;;) {
    const at = haystack.indexOf(needle, from);
    if (at === -1) return count;
    count += 1;
    from = at + needle.length;
  }
}

/** The lines worth quoting from a cargo run: the verdict and any panic. Pure. */
function decisiveLines(output) {
  if (!output) return [];
  return output
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) =>
      /(test result|FAILED|panicked|assertion|an_equivocating_leader_is_detected_as_a_split_view)/i.test(
        line,
      ),
    )
    .slice(0, 8);
}

/**
 * Run the whole gate against one source file.
 *
 * `read`, `write`, `hash` and `run` are injectable so the self-test drives this
 * exact code with fixtures and no compiler. `run(phase)` is called with the
 * phase `"mutated"` and, when the mutation was killed, `"restored"`; the caller
 * runs the same command both times and judges the two exits apart. Returns a
 * structured verdict and never throws for an expected finding.
 */
function checkGuard({ path, read, write, hash, run, guard = GUARD, mutation = MUTATION }) {
  let original;
  try {
    original = read(path);
  } catch (error) {
    return { setupFailure: `${path} is not readable (${error.message})` };
  }
  const text = original.toString("utf8");
  const occurrences = countOccurrences(text, guard);
  if (occurrences === 0) {
    return {
      occurrences,
      findings: [
        `the guard "${guard}" is not present in ${path}, so the mutation would change nothing`,
      ],
    };
  }
  if (occurrences > 1) {
    return {
      occurrences,
      findings: [
        `the guard "${guard}" occurs ${occurrences} times in ${path}, so the mutation is ambiguous and would corrupt the file`,
      ],
    };
  }
  if (guard === mutation) {
    return {
      occurrences,
      findings: [`the mutation "${mutation}" equals the guard, so it mutates nothing`],
    };
  }

  const before = hash(original);
  write(path, text.replace(guard, mutation));
  const mutated = run("mutated");
  // Restore from the exact bytes read before the mutation.
  write(path, original);
  const after = hash(read(path));
  const restoredHashMatches = after === before;

  if (mutated.setup) {
    // The command never started (e.g. cargo missing). The file is already
    // restored; report a setup failure, never a killed mutation.
    return {
      occurrences,
      before,
      after,
      restoredHashMatches,
      setupFailure: `the mutated test run did not start (${mutated.setup})`,
    };
  }
  if (!restoredHashMatches) {
    return {
      occurrences,
      before,
      after,
      restoredHashMatches,
      findings: [`${path} was NOT restored byte for byte (${before} -> ${after})`],
    };
  }

  if (mutated.status === 0) {
    return {
      occurrences,
      before,
      after,
      restoredHashMatches,
      mutatedFailed: false,
      mutatedStatus: mutated.status,
      mutatedOutput: mutated.output,
      findings: [
        `the mutation SURVIVED - removing the guard ("${guard}" -> "${mutation}") still passed "${TEST_NAME}", so the guard is not load-bearing`,
      ],
    };
  }

  // The mutation was killed. Prove the restore by re-running on the restored
  // source and requiring a pass.
  const restored = run("restored");
  if (restored.setup) {
    return {
      occurrences,
      before,
      after,
      restoredHashMatches,
      mutatedFailed: true,
      mutatedStatus: mutated.status,
      mutatedOutput: mutated.output,
      setupFailure: `the restored test run did not start (${restored.setup})`,
    };
  }
  const findings = [];
  if (restored.status !== 0) {
    findings.push(
      `the restored test run did not pass (exit ${restored.status}), so the restore is not proven`,
    );
  }
  return {
    occurrences,
    before,
    after,
    restoredHashMatches,
    mutatedFailed: true,
    restoredPassed: restored.status === 0,
    mutatedStatus: mutated.status,
    mutatedOutput: mutated.output,
    restoredOutput: restored.output,
    findings,
  };
}

// ---------------------------------------------------------------------------
// Self-test: the search and the mutate/restore logic, driven on fixtures with
// no compiler, so the gate cannot be vacuous.
// ---------------------------------------------------------------------------
function selfTest() {
  const problems = [];
  const FIXTURE_FLOOR = 6;

  // Arm 0: the search itself is not vacuous.
  if (
    countOccurrences("aXbXc", "X") !== 2 ||
    countOccurrences("abc", "X") !== 0 ||
    countOccurrences("X", "X") !== 1
  ) {
    problems.push("countOccurrences does not count non-overlapping occurrences correctly");
  }

  const realSource = [
    "        // An honest round yields exactly one commitment.",
    "        if votes.len() > 1 {",
    "            return Err(NetError::SplitView { round, view });",
    "        }",
    "        Ok(None)",
    "",
  ].join("\n");

  const fixtures = [
    {
      name: "guard present once, mutation killed, restore exact, restored run passes",
      source: realSource,
      mutatedStatus: 101,
      restoredStatus: 0,
      wantFindings: 0,
      wantSetup: false,
      wantMutatedFailed: true,
      wantRestoredPassed: true,
      wantRestoredHashMatches: true,
    },
    {
      name: "guard absent",
      source: "// the guard was renamed\n        if other { }\n",
      wantFindings: 1,
      wantSetup: false,
    },
    {
      name: "guard occurs twice",
      source: "if votes.len() > 1 {\n}\nif votes.len() > 1 {\n}\n",
      wantFindings: 1,
      wantSetup: false,
    },
    {
      name: "the mutation survives",
      source: realSource,
      mutatedStatus: 0,
      restoredStatus: 0,
      wantFindings: 1,
      wantSetup: false,
      wantMutatedFailed: false,
    },
    {
      name: "the mutation equals the guard",
      source: realSource,
      mutation: GUARD,
      wantFindings: 1,
      wantSetup: false,
    },
    {
      name: "the restore is not byte for byte",
      source: realSource,
      mutatedStatus: 101,
      corruptRestore: true,
      wantFindings: 1,
      wantSetup: false,
      wantRestoredHashMatches: false,
    },
    {
      name: "the restored run does not pass",
      source: realSource,
      mutatedStatus: 101,
      restoredStatus: 1,
      wantFindings: 1,
      wantSetup: false,
      wantRestoredPassed: false,
    },
    {
      name: "the command cannot start (cargo missing)",
      source: realSource,
      setup: "cargo could not be started: spawnSync cargo ENOENT",
      wantFindings: 0,
      wantSetup: true,
    },
  ];

  if (fixtures.length < FIXTURE_FLOOR) {
    problems.push(`the self-test has ${fixtures.length} fixtures (floor ${FIXTURE_FLOOR})`);
  }

  for (const fixture of fixtures) {
    const path = "fixture.rs";
    const store = new Map([[path, Buffer.from(fixture.source, "utf8")]]);
    let writes = 0;
    const read = (p) => {
      const value = store.get(p);
      if (value === undefined) throw new Error("no such file");
      return value;
    };
    const write = (p, content) => {
      writes += 1;
      if (fixture.corruptRestore && writes === 2) {
        // The second write is the restore; the fixture breaks it on purpose.
        store.set(p, Buffer.from("// corrupted by the fixture\n", "utf8"));
        return;
      }
      store.set(p, Buffer.from(content));
    };
    const observations = [];
    const run = (phase) => {
      const onDisk = store.get(path).toString("utf8");
      observations.push({
        phase,
        hasGuard: onDisk.includes(GUARD),
        hasMutation: onDisk.includes(MUTATION),
      });
      const status = phase === "mutated" ? (fixture.mutatedStatus ?? 0) : (fixture.restoredStatus ?? 0);
      return { status, setup: phase === "mutated" ? (fixture.setup ?? null) : null };
    };

    const verdict = checkGuard({
      path,
      read,
      write,
      hash: sha256,
      run,
      mutation: fixture.mutation ?? MUTATION,
    });

    const findings = verdict.findings ?? [];
    const isSetup = Boolean(verdict.setupFailure);
    if (isSetup !== fixture.wantSetup) {
      problems.push(
        `fixture "${fixture.name}": expected setupFailure=${fixture.wantSetup}, got ${isSetup} (${verdict.setupFailure ?? ""})`,
      );
    }
    if (isSetup && fixture.wantSetup && findings.length !== 0) {
      problems.push(
        `fixture "${fixture.name}": a setup failure also reported ${findings.length} finding(s)`,
      );
    }
    if (!isSetup && findings.length !== fixture.wantFindings) {
      problems.push(
        `fixture "${fixture.name}": expected ${fixture.wantFindings} finding(s), got ${findings.length} - ${findings.join("; ")}`,
      );
    }
    if (fixture.wantMutatedFailed !== undefined && verdict.mutatedFailed !== fixture.wantMutatedFailed) {
      problems.push(
        `fixture "${fixture.name}": expected mutatedFailed=${fixture.wantMutatedFailed}, got ${verdict.mutatedFailed}`,
      );
    }
    if (fixture.wantRestoredPassed !== undefined && verdict.restoredPassed !== fixture.wantRestoredPassed) {
      problems.push(
        `fixture "${fixture.name}": expected restoredPassed=${fixture.wantRestoredPassed}, got ${verdict.restoredPassed}`,
      );
    }
    if (
      fixture.wantRestoredHashMatches !== undefined &&
      verdict.restoredHashMatches !== fixture.wantRestoredHashMatches
    ) {
      problems.push(
        `fixture "${fixture.name}": expected restoredHashMatches=${fixture.wantRestoredHashMatches}, got ${verdict.restoredHashMatches}`,
      );
    }
    // The healthy fixture must have had the mutation on disk while the command
    // ran -- else a command failing for an unrelated reason would read as a
    // killed mutation -- and the guard back on disk for the restored run.
    if (fixture.name.startsWith("guard present once")) {
      const mutated = observations.find((o) => o.phase === "mutated");
      if (!mutated || mutated.hasMutation !== true || mutated.hasGuard !== false) {
        problems.push(
          `fixture "${fixture.name}": the mutation was not on disk when the mutated command ran`,
        );
      }
      const restored = observations.find((o) => o.phase === "restored");
      if (!restored || restored.hasGuard !== true) {
        problems.push(
          `fixture "${fixture.name}": the guard was not back on disk when the restored command ran`,
        );
      }
    }
  }

  if (problems.length === 0) {
    console.log(
      `check-net-guard: PASS - self-test clean (${fixtures.length} fixtures: guard-once+kill, guard-absent, ` +
        `guard-twice, survivor, self-mutation, corrupt-restore, restored-run-fails, command-did-not-start), ` +
        `each driving the gate's own search and mutate/restore logic without cargo`,
    );
    process.exit(0);
  }
  for (const problem of problems) console.error(`FAIL  self-test: ${problem}`);
  console.error(`check-net-guard: self-test failed (${problems.length} problem(s))`);
  process.exit(1);
}

// --self-test runs the fixtures above and exits; it never touches the source.
if (process.argv.includes("--self-test")) selfTest();

// ---------------------------------------------------------------------------
// The real run.
// ---------------------------------------------------------------------------
const read = (path) => readFileSync(path);
const write = (path, content) => writeFileSync(path, content);
const hash = (buffer) => sha256(buffer);

function cargoRun(phase) {
  const [program, ...args] = COMMAND;
  const result = spawnSync(program, args, { cwd: root, encoding: "utf8" });
  if (result.error) {
    return { status: null, setup: `cargo could not be started: ${result.error.message}`, output: "" };
  }
  const output = `${result.stdout ?? ""}${result.stderr ?? ""}`;
  return { status: result.status, setup: null, output, phase };
}

let verdict;
try {
  verdict = checkGuard({ path: SOURCE_PATH, read, write, hash, run: cargoRun });
} catch (error) {
  console.error(`check-net-guard: SETUP FAILURE - ${error.stack ?? error.message}`);
  process.exit(2);
}

if (verdict.setupFailure) {
  console.error(`check-net-guard: SETUP FAILURE - ${verdict.setupFailure}`);
  if (verdict.after !== undefined && verdict.restoredHashMatches === false) {
    console.error(`FAIL  ${SOURCE_REL} is NOT restored - restore it before continuing`);
  }
  process.exit(2);
}

// A finding about the guard text itself (absent, or ambiguous).
if (verdict.occurrences !== undefined && verdict.occurrences !== 1) {
  for (const finding of verdict.findings ?? []) console.error(`FAIL  ${finding}`);
  console.error("check-net-guard: 1 finding(s)");
  process.exit(1);
}

if (verdict.findings && verdict.findings.length > 0) {
  for (const finding of verdict.findings) console.error(`FAIL  ${finding}`);
  console.error(`check-net-guard: ${verdict.findings.length} finding(s)`);
  process.exit(1);
}

// Defence in depth: never print PASS unless every property held.
if (
  verdict.occurrences !== 1 ||
  verdict.restoredHashMatches !== true ||
  verdict.restoredPassed !== true
) {
  console.error(
    `check-net-guard: SETUP FAILURE - the gate reached an unexpected state: ${JSON.stringify(verdict)}`,
  );
  process.exit(2);
}

console.log("check-net-guard: PASS");
console.log(`  guard "${GUARD}" present exactly once in ${SOURCE_REL}`);
console.log(`  mutated run FAILED (exit ${verdict.mutatedStatus}):`);
for (const line of decisiveLines(verdict.mutatedOutput)) console.log(`      ${line}`);
console.log(`  restored ${SOURCE_REL}, sha256 ${verdict.after} matches the pre-mutation bytes`);
console.log("  restored run PASSED");
process.exit(0);
