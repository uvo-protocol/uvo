#!/usr/bin/env node
// UVO Definition-of-Done verifier — every gate the repository names, in one run.
//
// `governance/LEVELS.md` and `AGENTS.md` state the commands that make a change
// "done", and they are scattered: the Rust suite and the differential harness,
// then seven small document/code gates, then the site build, then the mutation
// gate that takes half an hour. This runs them in the order a reviewer would and
// prints one verdict per step, so "green" is one command with visible output
// rather than a claim.
//
// It is a Node script rather than a shell script on purpose: the repository is
// developed on Windows and built on Linux, `scripts/` is already `.mjs`, and a
// `.sh` would have needed a shell on one of the two platforms.
//
//   node scripts/verify.mjs                  # the default set
//   node scripts/verify.mjs --with-site      # also build the documentation site
//   node scripts/verify.mjs --with-mutation  # also run the long mutation gate
//   node scripts/verify.mjs --skip cargo     # skip a step by name
//   node scripts/verify.mjs --list           # print the steps and exit
//
// Every step runs even if an earlier one failed, so one invocation reports the
// whole state; the exit code is 0 only when every step that ran passed.
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");

const { values } = parseArgs({
  options: {
    "with-mutation": { type: "boolean", default: false },
    "with-site": { type: "boolean", default: false },
    "skip": { type: "string", default: "" },
    "list": { type: "boolean", default: false },
    "help": { type: "boolean", default: false },
  },
});

/** One step: a name, the command, and why it is in the Definition of Done. */
const steps = [
  {
    name: "fmt",
    command: ["cargo", "fmt", "--all", "--", "--check"],
    why: "every Rust file is formatted (CI runs the same step with the pinned 1.88.0 toolchain)",
  },
  {
    name: "clippy",
    command: ["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
    why: "clippy accepts every target with warnings as errors (CI pins 1.88.0; the two toolchains do not report the same set, so a local pass with a newer one is not CI's verdict)",
  },
  {
    name: "cargo",
    command: ["cargo", "test", "--workspace"],
    why: "the Rust suite: unit, invariant, property and integration tests",
  },
  {
    name: "conformance",
    command: ["node", "conformance/harness/run.mjs", "--require-complete"],
    why: "every registered implementation agrees on every frozen vector",
  },
  {
    name: "ledger",
    command: ["node", "scripts/check-ledger.mjs"],
    why: "the append-only tracker ledger folds cleanly",
  },
  {
    name: "spec-status",
    command: ["node", "scripts/check-spec-status.mjs"],
    why: "every document in spec/registry.json is at least `specified`",
  },
  {
    name: "crate-count",
    command: ["node", "scripts/check-crate-count.mjs"],
    why: "the crate and independent-implementation counts the prose states match the tree (AGENTS.md's pre-correction lines are explicit pending entries on a filed proposal, and an entry fails once it goes stale)",
  },
  {
    name: "formal",
    command: ["node", "scripts/check-formal.mjs"],
    why: "TLC finds no error in the bounded TLA+ model",
  },
  {
    name: "net-guard",
    command: ["node", "scripts/check-net-guard.mjs"],
    why: "the ordering prototype's equivocation guard is load-bearing: its test fails when the guard is removed (mutate, run, restore byte-exact)",
  },
  {
    name: "mutation-doc",
    command: ["node", "scripts/check-mutation-doc.mjs"],
    why: "the recorded mutation numbers and the documents that quote them agree",
  },
  {
    name: "mutant-scope",
    command: ["node", "scripts/check-mutant-scope.mjs"],
    why: "the recorded mutant count and list still describe the scope (seconds, no build)",
  },
  {
    name: "edge-files",
    command: ["node", "scripts/check-edge-files.mjs"],
    why: "_headers, _redirects and security.txt parse and are internally consistent",
  },
  {
    name: "key-material",
    command: ["node", "scripts/check-key-material-sites.mjs"],
    why: "every place that materialises signing key material is declared",
  },
  {
    name: "audit-scope",
    command: ["node", "scripts/check-audit-scope-symbols.mjs"],
    why: "every path and symbol named in the audit scope still exists",
  },
  {
    name: "decision-records",
    command: ["node", "scripts/check-decision-records.mjs"],
    why: "every GD- row in the decision log names a record file that exists, and no record is orphaned",
  },
  {
    name: "owner-rows",
    command: ["node", "scripts/check-owner-rows.mjs"],
    why: "every open owner decision says what would close it and points at an artifact that exists",
  },
  {
    name: "verify-coverage",
    command: ["node", "scripts/check-verify-coverage.mjs"],
    why: "no gate a workflow runs is missing from this verifier",
  },
];

if (values["with-site"]) {
  steps.push({
    name: "site",
    command: ["pnpm", "build"],
    cwd: join(repoRoot, "site"),
    why: "the documentation site builds (bad MDX, dangling links, invalid frontmatter)",
    // On Windows `pnpm` is a `pnpm.cmd` shim, and Node refuses to spawn a
    // `.cmd` without a shell (measured 2026-12-13: the step reported
    // "FAIL (exit null)" - a spawn failure, not a build failure). The other
    // steps are real executables (`cargo`, `node`) and need no shell.
    shell: true,
  });
  steps.push({
    name: "site-numbers",
    command: ["node", "scripts/check-site-numbers.mjs"],
    why: "the rendered page carries the numbers the mutation record carries, not stale ones",
  });
}

if (values["with-mutation"]) {
  steps.push({
    name: "mutation",
    command: ["node", "scripts/check-mutants.mjs"],
    why: "no mutant survives over the scope in .cargo/mutants.toml (half an hour)",
  });
  steps.push({
    name: "mutation-surfaces",
    command: ["node", "scripts/check-mutants-surfaces.mjs"],
    why: "no mutant survives on the three out-of-workspace surfaces (a couple of minutes)",
  });
}

if (values.help) {
  console.log(`Usage: node scripts/verify.mjs [options]

  --with-site      also build the documentation site (needs pnpm)
  --with-mutation  also run the mutation gate (about half an hour)
  --skip a,b       skip steps by name
  --list           print the steps and exit

Steps: ${steps.map((step) => step.name).join(", ")}`);
  process.exit(0);
}

if (values.list) {
  for (const step of steps) {
    console.log(`${step.name.padEnd(17)} ${step.command.join(" ")}`);
    console.log(`${"".padEnd(17)} ${step.why}`);
  }
  process.exit(0);
}

const skipped = new Set(
  values.skip
    .split(",")
    .map((name) => name.trim())
    .filter((name) => name.length > 0),
);

const results = [];
for (const step of steps) {
  if (skipped.has(step.name)) {
    console.log(`\n=== ${step.name}: SKIPPED (--skip)`);
    results.push({ name: step.name, ok: true, skipped: true });
    continue;
  }
  const cwd = step.cwd ?? repoRoot;
  if (!existsSync(cwd)) {
    console.log(`\n=== ${step.name}: SKIPPED (no ${cwd})`);
    results.push({ name: step.name, ok: true, skipped: true });
    continue;
  }
  console.log(`\n=== ${step.name}: ${step.command.join(" ")}`);
  console.log(`    (${step.why})`);
  const run = spawnSync(step.command[0], step.command.slice(1), {
    cwd,
    stdio: "inherit",
    shell: step.shell === true,
  });
  const ok = run.status === 0;
  results.push({ name: step.name, ok, skipped: false });
  // A `null` status is a spawn failure, not a failing command: say which.
  const why = run.error ? `spawn failed: ${run.error.code ?? run.error.message}` : `exit ${run.status}`;
  console.log(`=== ${step.name}: ${ok ? "PASS" : `FAIL (${why})`}`);
}

console.log("\nverify summary");
for (const result of results) {
  console.log(`  ${result.skipped ? "skipped" : result.ok ? "pass   " : "FAIL   "} ${result.name}`);
}
const failed = results.filter((result) => !result.ok);
if (failed.length === 0) {
  console.log(`  ${results.filter((r) => !r.skipped).length} step(s) passed, ${results.filter((r) => r.skipped).length} skipped`);
  process.exit(0);
}
console.error(`  ${failed.length} step(s) failed: ${failed.map((r) => r.name).join(", ")}`);
process.exit(1);
