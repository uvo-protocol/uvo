#!/usr/bin/env node
// UVO verifier-coverage gate — the one-command verifier must not silently miss a
// gate that CI runs.
//
// `scripts/verify.mjs` exists so that "green" is one command with visible output.
// That promise decays the moment a new check is wired into a workflow and nobody
// adds it to the verifier: the verifier keeps passing while a gate it claims to
// stand for is not in it. Nothing else in the repository can notice that, because
// the two lists live in different files and neither reads the other.
//
// This gate reads both lists and compares them:
//
//   * every `scripts/*.mjs` a workflow invokes must be a step of `verify.mjs`, or
//     an entry in EXCEPTIONS below with a written reason;
//   * an EXCEPTIONS entry that no workflow invokes any more is itself reported,
//     so the list cannot rot into a pile of stale justifications.
//
//   node scripts/check-verify-coverage.mjs
//   node scripts/check-verify-coverage.mjs --self-test
//
// What it does NOT check: whether a gate is any good, or whether the verifier's
// step actually enforces what its comment says. It checks that nothing is missing.
// It also checks PRESENCE, not whether a step is unconditional: the two heavy
// mutation gates are steps of the verifier but sit behind `--with-mutation`, and
// that is deliberate (a half-hour gate must not run on every invocation).
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const workflowsDir = join(repoRoot, ".github", "workflows");
const verifierPath = join(repoRoot, "scripts", "verify.mjs");

const { values } = parseArgs({
  options: {
    help: { type: "boolean", default: false },
    "self-test": { type: "boolean", default: false },
  },
});

if (values.help) {
  console.log(`Usage: node scripts/check-verify-coverage.mjs [--self-test]

Reads every \`.github/workflows/*.yml\`, collects the \`scripts/*.mjs\` each one
invokes, and requires each to appear in \`scripts/verify.mjs\` or in this file's
EXCEPTIONS (which carry a reason and are themselves checked for staleness).`);
  process.exit(0);
}

/**
 * Gates a workflow runs that are deliberately NOT steps of the verifier, each
 * with the reason. A missing reason here is the finding, so it is one line per
 * entry and nothing is grouped.
 */
const EXCEPTIONS = new Map([
  [
    "scripts/bench-ratchet.mjs",
    "it compares benchmark numbers against a stored baseline, so it needs a benchmark run first; it is not a property of the tree",
  ],
  [
    "scripts/gen-status.mjs",
    "it WRITES a status page as part of a build; it reports nothing about the tree",
  ],
  [
    "scripts/check-site-live.mjs",
    "it needs the network and a deployed site, and it runs on a schedule rather than on a push",
  ],
]);

/** Every `scripts/*.mjs` mentioned inside one text. */
function scriptsIn(text) {
  const found = new Set();
  for (const match of text.matchAll(/scripts\/[A-Za-z0-9._/-]+\.mjs/g)) found.add(match[0]);
  return [...found];
}

/** Compare the two lists. Pure, so the self-test drives it with fixtures. */
function compare(workflowTexts, verifierText, exceptions = new Map()) {
  const fromCi = new Set();
  for (const text of workflowTexts) for (const script of scriptsIn(text)) fromCi.add(script);
  const inVerifier = new Set(scriptsIn(verifierText));

  const findings = [];
  for (const script of [...fromCi].sort()) {
    if (inVerifier.has(script)) continue;
    if (exceptions.has(script)) continue;
    findings.push(
      `${script} runs in a workflow but is not a step of scripts/verify.mjs ` +
        "(add it there, or add an exception with a reason)",
    );
  }
  for (const script of [...exceptions.keys()].sort()) {
    if (!fromCi.has(script)) {
      findings.push(`${script} is listed as an exception but no workflow invokes it any more - drop the entry`);
    }
  }
  const fromCiCount = fromCi.size;
  const inVerifierCount = inVerifier.size;
  return { findings, fromCiCount, inVerifierCount, fromCi: [...fromCi].sort() };
}

function selfTest() {
  const problems = [];
  const workflowText = "      - run: node scripts/check-a.mjs\n      - run: node scripts/check-b.mjs\n";
  const verifierComplete = 'command: ["node", "scripts/check-a.mjs"]\ncommand: ["node", "scripts/check-b.mjs"]\n';
  const verifierMissing = 'command: ["node", "scripts/check-a.mjs"]\n';

  const complete = compare([workflowText], verifierComplete);
  if (complete.findings.length !== 0) problems.push(`a complete pair reported a finding: ${complete.findings[0]}`);
  if (complete.fromCiCount !== 2 || complete.inVerifierCount !== 2) {
    problems.push(`counting is wrong: fromCi=${complete.fromCiCount} inVerifier=${complete.inVerifierCount}`);
  }

  const missing = compare([workflowText], verifierMissing);
  if (!missing.findings.some((finding) => finding.startsWith("scripts/check-b.mjs runs in a workflow"))) {
    problems.push("a gate missing from the verifier was not reported");
  }

  const excused = compare([workflowText], verifierMissing, new Map([["scripts/check-b.mjs", "reason"]]));
  if (excused.findings.length !== 0) problems.push(`a documented exception still reported a finding: ${excused.findings[0]}`);

  const stale = compare([workflowText], verifierComplete, new Map([["scripts/check-z.mjs", "reason"]]));
  if (!stale.findings.some((finding) => finding.startsWith("scripts/check-z.mjs is listed as an exception"))) {
    problems.push("a stale exception was not reported");
  }

  if (problems.length === 0) {
    console.log("check-verify-coverage: PASS - self-test clean (4 fixtures: complete, missing, excused, stale exception)");
    process.exit(0);
  }
  for (const problem of problems) console.error(`FAIL  self-test: ${problem}`);
  console.error(`check-verify-coverage: self-test failed (${problems.length} problem(s))`);
  process.exit(1);
}

if (values["self-test"]) selfTest();

if (!existsSync(workflowsDir) || !existsSync(verifierPath)) {
  console.error(`check-verify-coverage: cannot read ${workflowsDir} or ${verifierPath}`);
  process.exit(2);
}

const workflowTexts = readdirSync(workflowsDir)
  .filter((name) => name.endsWith(".yml") || name.endsWith(".yaml"))
  .map((name) => readFileSync(join(workflowsDir, name), "utf8"));
const verifierText = readFileSync(verifierPath, "utf8");
const outcome = compare(workflowTexts, verifierText, EXCEPTIONS);

if (outcome.findings.length === 0) {
  console.log(
    `check-verify-coverage: PASS - the ${outcome.fromCiCount} gate(s) the workflows invoke are all steps of scripts/verify.mjs, except ${EXCEPTIONS.size} documented exception(s)`,
  );
  process.exit(0);
}
for (const finding of outcome.findings) console.error(`FAIL  ${finding}`);
console.error(`check-verify-coverage: ${outcome.findings.length} problem(s)`);
process.exit(1);
