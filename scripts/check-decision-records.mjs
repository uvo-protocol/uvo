#!/usr/bin/env node
// The decision table and the decision records must stay in step.
//
// `governance/DECISIONS.md` is the table of record: every decision taken is a
// `GD-00NN` row. A normative decision also ships a record file under
// `docs/decisions/NNNN-slug.md`, and each row names its own file. Nothing
// generates one from the other, so the two drift apart silently -- a row can
// cite a record that was renamed or never written, and a record file can rot
// with no row pointing at it. Neither is visible by reading either file alone.
//
// This guard reads both and fails when:
//
//   * a `GD-` row names no `docs/decisions/<name>.md` path;
//   * the path a row names does not exist on disk;
//   * the file's numeric prefix does not match the row's number
//     (`GD-0017` must name `0017-*.md`);
//   * a file under `docs/decisions/` is named by no row at all.
//
// Both decision tables in `DECISIONS.md` are checked: the main table and the
// programme table (GD-0012..GD-0016). A guard that reads zero rows proves
// nothing, so fewer than FIFTEEN rows or FIFTEEN record files is a setup
// failure (exit 2), never a pass.
//
// Usage:
//   node scripts/check-decision-records.mjs            check the repository
//   node scripts/check-decision-records.mjs --list     list rows and orphans
//   node scripts/check-decision-records.mjs --json     findings and counts as JSON
//   node scripts/check-decision-records.mjs --self-test  run the fixtures
//
// Exit codes:
//   0  the table and the records agree
//   1  they disagree (each finding is named)
//   2  a file could not be read, a floor is not met, or a self-test arm is wrong

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

// ROOT comes from this file's own directory, so the script runs from any cwd.
const ROOT = resolve(import.meta.dirname, "..");
const decisionsPath = join(ROOT, "governance", "DECISIONS.md");
const recordsDir = join(ROOT, "docs", "decisions");

const MIN_ROWS = 15;
const MIN_FILES = 15;

// A table row: a line that opens a cell with the decision id.
const ROW_RE = /^\|\s*(GD-\d{4})\s*\|/;
// The first `docs/decisions/<name>.md` path the row names.
const RECORD_RE = /docs\/decisions\/[A-Za-z0-9._-]+\.md/;
const RECORDS_PREFIX = "docs/decisions/";

function die(message) {
  console.error(`check-decision-records: ${message}`);
  process.exit(2);
}

/**
 * Compare the decision table against the record files. Pure: it takes the table
 * text, the record file names and an existence probe, so the self-test drives it
 * without touching the filesystem.
 *
 * Returns `{ rows, orphans, findings }`: `rows` is `{ id, record }` per `GD-`
 * row (`record` is the path or null), `orphans` the record files no row names.
 */
export function scan({ decisionsText, recordFiles, fileExists }) {
  const rows = [];
  for (const line of decisionsText.split(/\r?\n/)) {
    const row = ROW_RE.exec(line);
    if (!row) continue;
    const record = RECORD_RE.exec(line);
    rows.push({ id: row[1], record: record ? record[0] : null });
  }

  const findings = [];
  const named = new Set();
  for (const { id, record } of rows) {
    if (!record) {
      findings.push(`${id}: names no docs/decisions/ record file`);
      continue;
    }
    named.add(record);
    if (!fileExists(record)) {
      findings.push(`${id}: names ${record}, which does not exist`);
      continue;
    }
    const prefix = /^(\d+)/.exec(record.slice(RECORDS_PREFIX.length));
    if (!prefix || prefix[1] !== id.slice(3)) {
      findings.push(`${id}: names ${record}, whose number does not match`);
    }
  }

  const orphans = recordFiles.filter((file) => !named.has(`${RECORDS_PREFIX}${file}`));
  for (const file of orphans) findings.push(`${file}: no GD row names this record`);

  return { rows, orphans, findings };
}

function scanRepo() {
  if (!existsSync(decisionsPath)) die(`cannot read ${decisionsPath}`);
  if (!existsSync(recordsDir)) die(`cannot read ${recordsDir}`);
  const decisionsText = readFileSync(decisionsPath, "utf8");
  const recordFiles = readdirSync(recordsDir).filter((name) => name.endsWith(".md"));
  const outcome = scan({
    decisionsText,
    recordFiles,
    fileExists: (rel) => existsSync(join(ROOT, rel)),
  });

  // Anti-vacuity floors: a guard that reads almost nothing must not print PASS.
  if (outcome.rows.length < MIN_ROWS) {
    die(
      `only ${outcome.rows.length} GD row(s) in ${decisionsPath} - fewer than the ` +
        `${MIN_ROWS} this guard needs to mean anything`,
    );
  }
  if (recordFiles.length < MIN_FILES) {
    die(
      `only ${recordFiles.length} record file(s) in ${recordsDir} - fewer than the ` +
        `${MIN_FILES} this guard needs to mean anything`,
    );
  }
  return { outcome, recordFiles };
}

function selfTest() {
  const fixtures = [
    {
      name: "clean table",
      decisionsText:
        "| GD-0002 | 2026-01-01 | t | Record: `docs/decisions/0002-good.md` | r | accepted |\n",
      recordFiles: ["0002-good.md"],
      fileExists: () => true,
      wantFindings: 0,
      wantSubstrings: [],
    },
    {
      name: "row with no record path",
      decisionsText: "| GD-0002 | 2026-01-01 | t | no file is named here | r | accepted |\n",
      recordFiles: [],
      fileExists: () => false,
      wantFindings: 1,
      wantSubstrings: ["GD-0002: names no docs/decisions/ record file"],
    },
    {
      name: "row naming a missing file",
      decisionsText:
        "| GD-0002 | 2026-01-01 | t | Record: `docs/decisions/0002-gone.md` | r | accepted |\n",
      recordFiles: [],
      fileExists: () => false,
      wantFindings: 1,
      wantSubstrings: ["GD-0002: names docs/decisions/0002-gone.md, which does not exist"],
    },
    {
      name: "row whose number does not match",
      decisionsText:
        "| GD-0002 | 2026-01-01 | t | Record: `docs/decisions/0003-wrong.md` | r | accepted |\n",
      recordFiles: ["0003-wrong.md"],
      fileExists: () => true,
      wantFindings: 1,
      wantSubstrings: ["GD-0002: names docs/decisions/0003-wrong.md, whose number does not match"],
    },
    {
      name: "orphan record file",
      decisionsText:
        "| GD-0002 | 2026-01-01 | t | Record: `docs/decisions/0002-good.md` | r | accepted |\n",
      recordFiles: ["0002-good.md", "0009-orphan.md"],
      fileExists: () => true,
      wantFindings: 1,
      wantSubstrings: ["0009-orphan.md: no GD row names this record"],
    },
  ];

  let failed = 0;
  for (const fixture of fixtures) {
    const { findings } = scan(fixture);
    const problems = [];
    if (findings.length !== fixture.wantFindings) {
      problems.push(`expected ${fixture.wantFindings} finding(s), got ${findings.length}`);
    }
    for (const substring of fixture.wantSubstrings) {
      if (!findings.some((finding) => finding.includes(substring))) {
        problems.push(`missing expected finding: ${substring}`);
      }
    }
    if (problems.length > 0) {
      failed += 1;
      console.error(`FAIL  fixture "${fixture.name}": ${problems.join("; ")}`);
    }
  }

  if (failed === 0) {
    console.log(`check-decision-records: self-test PASS - ${fixtures.length} fixture(s)`);
    process.exit(0);
  }
  console.error(`check-decision-records: self-test failed (${failed} fixture(s))`);
  process.exit(1);
}

const args = new Set(process.argv.slice(2));

if (args.has("--self-test")) selfTest();

const { outcome, recordFiles } = scanRepo();

if (args.has("--list")) {
  for (const row of outcome.rows) {
    console.log(`${row.id}  ${row.record ?? "(no record named)"}`);
  }
  if (outcome.orphans.length > 0) {
    console.log("");
    console.log("orphan record file(s):");
    for (const file of outcome.orphans) console.log(`  ${file}`);
  }
  process.exit(outcome.findings.length === 0 ? 0 : 1);
}

if (args.has("--json")) {
  console.log(
    JSON.stringify(
      {
        rows: outcome.rows.length,
        recordFiles: recordFiles.length,
        orphans: outcome.orphans.length,
        findings: outcome.findings,
      },
      null,
      2,
    ),
  );
  process.exit(outcome.findings.length === 0 ? 0 : 1);
}

if (outcome.findings.length > 0) {
  for (const finding of outcome.findings) console.error(`  ${finding}`);
  console.error(
    `check-decision-records: ${outcome.findings.length} finding(s) - the table and the ` +
      "records disagree",
  );
  process.exit(1);
}

console.log(
  `check-decision-records: PASS - ${outcome.rows.length} decision row(s), ` +
    `${recordFiles.length} record file(s), ${outcome.orphans.length} orphan(s)`,
);
process.exit(0);
