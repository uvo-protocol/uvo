#!/usr/bin/env node
// Site-numbers guard -- the rendered limitations page must carry the numbers
// recorded in `docs/mutation-latest.json`.
//
// The documentation site mirrors a handful of facts from this repository, among
// them the mutation-testing totals on `site/src/content/docs/limitations.mdx`.
// CI builds the site, but nothing asked whether the RENDERED HTML still carries
// the numbers the repository actually measured: until now that was compared by
// hand, and a hand comparison cannot fail a build. A page that quotes a stale
// total reads exactly like one that quotes the current total.
//
// This guard closes that gap. It reads the machine-readable record
// (`docs/mutation-latest.json`) and the built page
// (`site/dist/limitations/index.html`) and fails when:
//
//   * a string the page must carry is absent --
//     "<generated> mutants generated", "<caught> caught", "<unviable> unviable";
//   * the record's measurement date is not on the rendered page;
//   * the record itself is not a coherent, green result (a non-integer count, or
//     surviving mutants -- a run with survivors is never the result to present).
//
// It does not run the site build and it does not re-measure anything: it compares
// two artifacts that already exist, so it is cheap enough to run on every push.
//
// Usage:
//   node scripts/check-site-numbers.mjs
//   node scripts/check-site-numbers.mjs --record <path> --dist <path>
//   node scripts/check-site-numbers.mjs --json
//   node scripts/check-site-numbers.mjs --self-test
//
// Exit codes:
//   0  the rendered page carries every recorded number and the date
//   1  a number the page does not carry (the missing string is named)
//   2  a setup failure: the site has not been built, the record is malformed, or
//      the self-test found a fixture behaving wrongly

import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { parseArgs } from "node:util";

// The repository root, derived from this file's own location so the guard can be
// invoked from any working directory.
const ROOT = resolve(import.meta.dirname, "..");
const DEFAULT_RECORD = resolve(ROOT, "docs", "mutation-latest.json");
const DEFAULT_DIST = resolve(ROOT, "site", "dist", "limitations", "index.html");
const USAGE =
  "usage: node scripts/check-site-numbers.mjs [--record <path>] [--dist <path>] " +
  "[--json] [--self-test]";
const MISSING_BUILD =
  "check-site-numbers: the site has not been built - run the site build first " +
  "(site/dist/limitations/index.html is absent)";

/**
 * The setup fault in a record, or null when it can be used. Pure, so the
 * self-test drives it with fixtures rather than with a file on disk.
 *
 * `generated`, `caught` and `unviable` must be integers, and `missed` must be
 * zero: a record that reports survivors is not a result to present as fine. The
 * measurement date must be present, or the page's date cannot be checked at all.
 */
export function recordProblem(record) {
  if (record === null || typeof record !== "object" || Array.isArray(record)) {
    return "the record is not a JSON object";
  }
  for (const field of ["generated", "caught", "unviable"]) {
    if (!Number.isInteger(record[field])) {
      return `the record's \`${field}\` is not an integer: ${JSON.stringify(record[field])}`;
    }
  }
  if (record.missed !== 0) {
    return `the record reports ${record.missed} surviving mutant(s) - a record with survivors is not a pass`;
  }
  if (typeof record.measured !== "string" || record.measured.length === 0) {
    return "the record carries no `measured` date, so the page's date cannot be checked";
  }
  return null;
}

/**
 * Compare a validated record against the rendered HTML. Pure, so the self-test
 * drives it without touching the filesystem.
 *
 * Returns the values it looked for and one finding per string the page does not
 * carry.
 */
export function scan({ record, html }) {
  const values = {
    generated: record.generated,
    caught: record.caught,
    unviable: record.unviable,
    measured: record.measured,
  };
  const findings = [];
  const required = [
    `${values.generated} mutants generated`,
    `${values.caught} caught`,
    `${values.unviable} unviable`,
  ];
  for (const token of required) {
    if (!html.includes(token)) findings.push(`${token}: not found in the rendered page`);
  }
  if (!html.includes(values.measured)) {
    findings.push(`${values.measured}: the measurement date is not on the rendered page`);
  }
  return { values, findings };
}

/** The exit-code class a (record, html) pair would produce. Pure. */
function classify(record, html) {
  if (recordProblem(record) !== null) return 2;
  return scan({ record, html }).findings.length > 0 ? 1 : 0;
}

// ---------------------------------------------------------------------------
// Self-test: the guard fires when it should, and setup faults stay setup faults
// ---------------------------------------------------------------------------
function selfTest() {
  const problems = [];

  const goodRecord = { generated: 1142, caught: 998, unviable: 144, missed: 0, measured: "2026-12-13" };
  const allStrings =
    "<p>1142 mutants generated, 998 caught, 144 unviable</p><p>measured 2026-12-13</p>";

  const fixtures = [
    {
      what: "a page carrying all four strings reports nothing",
      record: goodRecord,
      html: allStrings,
      expectedClass: 0,
      expectedFindings: 0,
      expectedSubstrings: [],
    },
    {
      what: "a page missing the generated count reports exactly that string",
      record: goodRecord,
      html: "<p>998 caught, 144 unviable, measured 2026-12-13</p>",
      expectedClass: 1,
      expectedFindings: 1,
      expectedSubstrings: ["1142 mutants generated: not found in the rendered page"],
    },
    {
      what: "a page carrying the wrong caught count reports the absent number",
      record: goodRecord,
      html: "<p>1142 mutants generated, 999 caught, 144 unviable</p><p>measured 2026-12-13</p>",
      expectedClass: 1,
      expectedFindings: 1,
      expectedSubstrings: ["998 caught: not found in the rendered page"],
    },
    {
      what: "a page missing the measurement date reports it",
      record: goodRecord,
      html: "<p>1142 mutants generated, 998 caught, 144 unviable</p>",
      expectedClass: 1,
      expectedFindings: 1,
      expectedSubstrings: ["2026-12-13: the measurement date is not on the rendered page"],
    },
    {
      what: "a record with survivors is a setup failure, not a finding",
      record: { generated: 1142, caught: 998, unviable: 141, missed: 3, measured: "2026-12-13" },
      html: allStrings,
      expectedClass: 2,
      expectedFindings: null,
      expectedSubstrings: ["3 surviving mutant(s)"],
      setup: true,
    },
    {
      what: "a non-integer count is a setup failure",
      record: { generated: "1142", caught: 998, unviable: 144, missed: 0, measured: "2026-12-13" },
      html: allStrings,
      expectedClass: 2,
      expectedFindings: null,
      expectedSubstrings: ["`generated` is not an integer"],
      setup: true,
    },
  ];

  for (const fixture of fixtures) {
    const cls = classify(fixture.record, fixture.html);
    if (cls !== fixture.expectedClass) {
      problems.push(`${fixture.what}: exit class ${cls}, expected ${fixture.expectedClass}`);
      continue;
    }
    if (fixture.setup) {
      const problem = recordProblem(fixture.record);
      if (problem === null) {
        problems.push(`${fixture.what}: expected a setup fault, recordProblem returned null`);
        continue;
      }
      for (const substring of fixture.expectedSubstrings) {
        if (!problem.includes(substring)) {
          problems.push(`${fixture.what}: the setup fault does not mention "${substring}"`);
        }
      }
      continue;
    }
    const { findings } = scan({ record: fixture.record, html: fixture.html });
    if (findings.length !== fixture.expectedFindings) {
      problems.push(`${fixture.what}: ${findings.length} finding(s), expected ${fixture.expectedFindings}`);
    }
    for (const substring of fixture.expectedSubstrings) {
      if (!findings.some((finding) => finding.includes(substring))) {
        problems.push(`${fixture.what}: no finding contains "${substring}"`);
      }
    }
  }

  if (problems.length === 0) {
    console.log(`check-site-numbers: self-test PASS - ${fixtures.length} fixture(s)`);
    process.exit(0);
  }
  for (const problem of problems) console.error(`FAIL  self-test: ${problem}`);
  console.error(`check-site-numbers: self-test failed (${problems.length} problem(s))`);
  process.exit(2);
}

let parsed;
try {
  parsed = parseArgs({
    options: {
      record: { type: "string" },
      dist: { type: "string" },
      json: { type: "boolean", default: false },
      "self-test": { type: "boolean", default: false },
      help: { type: "boolean", default: false },
    },
  });
} catch (error) {
  console.error(`check-site-numbers: ${error.message}`);
  console.error(`check-site-numbers: ${USAGE}`);
  process.exit(2);
}

const { values } = parsed;

if (values.help) {
  console.log(`Usage: node scripts/check-site-numbers.mjs [--record <path>] [--dist <path>] [--json] [--self-test]

Reads the mutation record (${DEFAULT_RECORD})
and the built page (${DEFAULT_DIST}), and requires the page to carry
"<generated> mutants generated", "<caught> caught", "<unviable> unviable" and the
record's measurement date. --record and --dist override the two inputs. --json
prints the values and the findings as one JSON object. --self-test runs the guard
against its own fixtures.`);
  process.exit(0);
}

if (values["self-test"]) selfTest();

const recordPath = values.record ? resolve(values.record) : DEFAULT_RECORD;
const distPath = values.dist ? resolve(values.dist) : DEFAULT_DIST;

if (!existsSync(distPath)) {
  console.error(MISSING_BUILD);
  process.exit(2);
}

let record;
try {
  record = JSON.parse(readFileSync(recordPath, "utf8"));
} catch (error) {
  console.error(`check-site-numbers: cannot read the mutation record ${recordPath}: ${error.message}`);
  process.exit(2);
}

const problem = recordProblem(record);
if (problem !== null) {
  console.error(`check-site-numbers: ${problem} (${recordPath})`);
  process.exit(2);
}

let html;
try {
  html = readFileSync(distPath, "utf8");
} catch (error) {
  console.error(`check-site-numbers: cannot read the rendered page ${distPath}: ${error.message}`);
  process.exit(2);
}

const { values: found, findings } = scan({ record, html });

if (values.json) {
  console.log(JSON.stringify({ values: found, findings }, null, 2));
  process.exit(findings.length === 0 ? 0 : 1);
}

if (findings.length > 0) {
  console.error("check-site-numbers: FAIL - the rendered page does not carry the recorded numbers:");
  for (const finding of findings) console.error(`  ${finding}`);
  process.exit(1);
}

console.log(
  `check-site-numbers: PASS - the rendered page carries ${found.generated} mutants generated, ` +
    `${found.caught} caught and ${found.unviable} unviable (measured ${found.measured})`,
);
process.exit(0);
