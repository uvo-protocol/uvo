#!/usr/bin/env node
// The "Specification Ready" gate — level 2 of docs/00-master-plan.md §11, defined
// in governance/LEVELS.md. A level holds only if a COMMAND shows it; this is that
// command.
//
// It reads spec/registry.json and fails unless every document is at least
// `specified` (normative text written) and each file agrees. See
// docs/decisions/0003-registry-status-axes.md for why there are two axes.
//
// Per registry row:
//   1. `status`  (document maturity)      ∈ { draft, specified, implemented }
//   2. `build`   (implementation state)   ∈ { implemented, partial, not built, n/a }
//   3. the referenced file exists under spec/
//   4. the file's own `**Status:**` header agrees with `status` (a `.json` row —
//      the registry itself — carries no Markdown header and is exempt)
//   5. no `TODO` / `FIXME` / `placeholder` / "to be completed|defined" in any file
//   6. LEVEL 2: no row is `draft` — every document is at least `specified`.
//
// Exit 0 when every check holds, 1 otherwise.

import { readFileSync, existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const registryPath = join(root, "spec", "registry.json");

const DOC_STATUSES = ["draft", "specified", "implemented"];
const BUILD_STATES = ["implemented", "partial", "not built", "n/a"];

if (!existsSync(registryPath)) {
  console.error(`check-spec-status: no registry at ${registryPath}`);
  process.exit(1);
}

let registry;
try {
  registry = JSON.parse(readFileSync(registryPath, "utf8"));
} catch (error) {
  console.error(`check-spec-status: registry.json does not parse: ${error.message}`);
  process.exit(1);
}
if (!Array.isArray(registry.specs)) {
  console.error("check-spec-status: registry.specs is not an array");
  process.exit(1);
}

const problems = [];

for (const spec of registry.specs) {
  const { id, file, status, build } = spec;

  if (!DOC_STATUSES.includes(status)) {
    problems.push(`${id}: document status ${JSON.stringify(status)} is not one of ${DOC_STATUSES.join(" | ")}`);
  }
  if (!BUILD_STATES.includes(build)) {
    problems.push(`${id}: build state ${JSON.stringify(build)} is not one of ${BUILD_STATES.join(" | ")}`);
  }

  const abs = join(root, "spec", file);
  if (!existsSync(abs)) {
    problems.push(`${id}: file spec/${file} does not exist`);
    continue;
  }
  const text = readFileSync(abs, "utf8");

  if (/TODO|FIXME|placeholder|to be (completed|defined)/i.test(text)) {
    problems.push(`${id}: spec/${file} contains a placeholder marker`);
  }

  if (file.endsWith(".json")) continue; // the registry carries no Markdown header

  // Two header styles exist: inline (`- **Status:** specified`) and table
  // (`| **Status** | implemented |`). Look only in the header region so a prose
  // use of the word "status" deeper in the document cannot be mistaken for it.
  const head = text.split(/\r?\n/).slice(0, 60).join("\n");
  const m = head.match(/\bStatus\b[^\n]{0,40}?\b(draft|specified|implemented|partial|not built)\b/i);
  if (!m) {
    problems.push(`${id}: spec/${file} has no recognisable "Status" header`);
    continue;
  }
  const declared = m[1].toLowerCase();
  if (status === "implemented" && declared !== "implemented") {
    problems.push(`${id}: registry says implemented but spec/${file} declares ${JSON.stringify(declared)}`);
  }
  if (status === "specified" && declared !== "specified" && declared !== "implemented") {
    problems.push(`${id}: registry says specified but spec/${file} declares ${JSON.stringify(declared)}`);
  }
}

if (problems.length > 0) {
  console.error(`check-spec-status: FAIL - ${problems.length} problem(s):`);
  for (const p of problems) console.error(`  - ${p}`);
  process.exit(1);
}

const drafts = registry.specs.filter((s) => s.status === "draft");
if (drafts.length > 0) {
  console.error(
    `check-spec-status: FAIL - ${drafts.length} document(s) are still draft (${drafts
      .map((s) => s.id)
      .join(", ")}); Level 2 (Specification Ready) is not met.`,
  );
  process.exit(1);
}

const count = (key) =>
  registry.specs.reduce((acc, s) => ((acc[s[key]] = (acc[s[key]] || 0) + 1), acc), {});

const maturity = count("status");
const builds = count("build");

console.log(`check-spec-status: PASS - ${registry.specs.length} document(s), none draft.`);
console.log(
  `  document maturity: ${DOC_STATUSES.map((s) => `${s}=${maturity[s] || 0}`).join("  ")}`,
);
console.log(`  build state:       ${BUILD_STATES.map((s) => `${s}=${builds[s] || 0}`).join("  ")}`);
console.log(
  "  Level 2 (Specification Ready): MET - every document in spec/registry.json is at least `specified`.",
);
process.exit(0);
