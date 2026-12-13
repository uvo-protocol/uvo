#!/usr/bin/env node
// Owner-row guard -- every row of the "Open owner decisions" table in
// governance/DECISIONS.md must carry a prose closing section that says what would
// close it, and that section must point at a repository file the owner or the
// third party works from.
//
// The table -- `| OWN-n | date | title | question | why it is the owner's | status |`
// -- records that a decision is the owner's to make. It does not record what would
// close it: that lives in prose further down, one section per row, naming the file
// the closure depends on (a counsel brief, an audit scope, a levels document).
// Nothing kept the two in step. A row could be added with no closing section at
// all, or the file its section names could be renamed away, and the table would
// read exactly the same.
//
// This guard reads the one file plus the filesystem and fails when:
//
//   * a row has no occurrence of its id outside its own table row -- no closing
//     section exists;
//   * its closing section names no repository file in backticks;
//   * its closing section names a repository file that does not exist on disk;
//   * the row's status (the last table cell) is not one of the recognised words.
//
// It needs no network and no install step.
//
// Usage:
//   node scripts/check-owner-rows.mjs              # check and print a summary
//   node scripts/check-owner-rows.mjs --list       # one line per row
//   node scripts/check-owner-rows.mjs --json       # findings and counts as JSON
//   node scripts/check-owner-rows.mjs --self-test  # run the guard on its fixtures
//
// Exit codes:
//   0  every row has a closing section naming an existing file and a known status
//   1  a finding (each one named on its own line)
//   2  a setup failure: the document could not be read, or it holds fewer than the
//      anti-vacuity floor of rows or closing sections
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { parseArgs } from "node:util";

// The repository root, from this file's own location, so the guard runs from any
// working directory.
const ROOT = resolve(import.meta.dirname, "..");
const DOC = resolve(ROOT, "governance", "DECISIONS.md");

// Anti-vacuity floor: a guard that matches nothing because the table was renamed,
// reflowed or emptied must fail loudly instead of printing PASS.
const MIN_OWNER_ROWS = 5;

const ROW_RE = /^\|\s*(OWN-\d+)\s*\|/;
const STATUS_RE = /^(open|taken|answered|superseded)\b/i;
// A backticked token counts as a repository file only when it ends in a known
// extension, so a domain (`uvo.apps.codwen.com`), a scope word (`dns:*`) or a CLI
// name (`wrangler`) is never mistaken for the artifact a row depends on.
const PATH_RE =
  /^[A-Za-z0-9_][A-Za-z0-9._/-]*\.(md|markdown|mjs|cjs|js|ts|tsx|rs|json|jsonl|toml|yaml|yml|tla|cfg|txt|html|css|sh|ps1)$/;

const USAGE = "usage: node scripts/check-owner-rows.mjs [--list] [--json] [--self-test]";

/** The last table cell of a row line, with surrounding whitespace collapsed. */
function lastCell(line) {
  const body = line.trim().replace(/^\|/, "").replace(/\|$/, "");
  const cells = body.split("|");
  return cells[cells.length - 1].trim().replace(/\s+/g, " ");
}

/** A matcher for an id as a whole token: OWN-1 must not match inside OWN-10. */
function idPattern(id) {
  const escaped = id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return new RegExp(`(?<![A-Za-z0-9])${escaped}(?![0-9A-Za-z])`);
}

/**
 * Split the document into readable blocks: a heading is its own block, a bullet
 * item starts a block, a blank line or a table row ends one, and anything else
 * continues the current block. This is what keeps one row's closing section
 * separable from the next one's -- the bullet list of rows is not one block.
 */
function blocksOf(lines, rowLines) {
  const isBlank = (line) => line.trim() === "";
  const isBullet = (line) => /^\s*[-*+]\s/.test(line);
  const isHeading = (line) => /^#{1,6}\s/.test(line);
  const blocks = [];
  let current = null;
  for (let index = 0; index < lines.length; index++) {
    const line = lines[index];
    if (isBlank(line) || rowLines.has(index)) {
      current = null;
      continue;
    }
    if (isHeading(line)) {
      blocks.push({ start: index, text: line });
      current = null;
      continue;
    }
    if (isBullet(line) || current === null) {
      current = { start: index, text: line };
      blocks.push(current);
      continue;
    }
    current.text += `\n${line}`;
  }
  return blocks;
}

/** The distinct repository-file paths named in backticks across some text. */
function pathsIn(text) {
  const found = [];
  const seen = new Set();
  for (const match of text.matchAll(/`([^`]+)`/g)) {
    const token = match[1].trim();
    if (!PATH_RE.test(token) || seen.has(token)) continue;
    seen.add(token);
    found.push(token);
  }
  return found;
}

/**
 * Scan a document. Pure: it reads only `text` and asks `fileExists` whether a
 * named path is on disk, so the self-test drives it with fixtures and no
 * filesystem.
 *
 * Returns the parsed rows (id, status, and the paths its closing section names)
 * and one finding string per problem.
 */
export function scan({ text, fileExists }) {
  const lines = text.split(/\r?\n/);

  const rowLines = new Set();
  const rows = [];
  lines.forEach((line, index) => {
    const match = ROW_RE.exec(line);
    if (!match) return;
    rowLines.add(index);
    rows.push({ id: match[1], status: lastCell(line), line: index, sections: [], paths: [] });
  });

  const blocks = blocksOf(lines, rowLines);
  for (const row of rows) {
    const pattern = idPattern(row.id);
    // The closing section is prose that comes after the row; it is every block --
    // bullet or paragraph -- that names the id.
    for (const block of blocks) {
      if (block.start > row.line && pattern.test(block.text)) row.sections.push(block);
    }
  }

  const findings = [];
  for (const row of rows) {
    if (row.sections.length === 0) {
      findings.push(`${row.id}: no closing section outside the table row`);
    } else {
      row.paths = pathsIn(row.sections.map((block) => block.text).join("\n"));
      if (row.paths.length === 0) {
        findings.push(`${row.id}: its closing section names no repository file`);
      }
      for (const path of row.paths) {
        if (!fileExists(path)) {
          findings.push(`${row.id}: its closing section names ${path}, which does not exist`);
        }
      }
    }
    if (!STATUS_RE.test(row.status)) {
      findings.push(`${row.id}: unrecognised status ${row.status}`);
    }
  }
  return { rows, findings };
}

// ---------------------------------------------------------------------------
// Self-test: each fixture drives one arm of the guard through scan()
// ---------------------------------------------------------------------------
function selfTest() {
  const problems = [];

  const header =
    "| ID | Date | Title | Question | Why it is the owner's | Status |\n" +
    "|---|---|---|---|---|---|\n";
  const row = (id, status) => `| ${id} | 2026-12-07 | Title | Question? | It is the owner's. | ${status} |\n`;

  const fixtures = [
    {
      what: "a good file: two rows, each closing section naming an existing file, reports nothing",
      text:
        `${header}${row("OWN-1", "open - owner")}${row("OWN-2", "open - owner")}\n` +
        "- **OWN-1 (trademark)** -- evidence is in `docs/a.md`. What closes it: counsel's opinion.\n" +
        "- **OWN-2 (domains)** -- see `docs/b.md`. What remains open: the registration spend.\n",
      existing: ["docs/a.md", "docs/b.md"],
      expectedFindings: 0,
      expectedSubstrings: [],
    },
    {
      what: "a row with no closing prose is reported",
      text: `${header}${row("OWN-1", "open - owner")}${row("OWN-2", "open - owner")}\n`,
      existing: [],
      expectedFindings: 2,
      expectedSubstrings: [
        "OWN-1: no closing section outside the table row",
        "OWN-2: no closing section outside the table row",
      ],
    },
    {
      what: "closing prose naming no file is reported",
      text:
        `${header}${row("OWN-1", "open - owner")}${row("OWN-2", "open - owner")}\n` +
        "- **OWN-1 (trademark)** -- waiting on counsel's opinion.\n" +
        "- **OWN-2 (domains)** -- the registration spend remains.\n",
      existing: [],
      expectedFindings: 2,
      expectedSubstrings: [
        "OWN-1: its closing section names no repository file",
        "OWN-2: its closing section names no repository file",
      ],
    },
    {
      what: "closing prose naming a file that does not exist is reported",
      text: `${header}${row("OWN-1", "open - owner")}\n- **OWN-1 (trademark)** -- evidence is in \`docs/gone.md\`.\n`,
      existing: [],
      expectedFindings: 1,
      expectedSubstrings: ["OWN-1: its closing section names docs/gone.md, which does not exist"],
    },
    {
      what: "an unrecognised status is reported",
      text: `${header}${row("OWN-1", "maybe")}\n- **OWN-1 (trademark)** -- evidence is in \`docs/a.md\`.\n`,
      existing: ["docs/a.md"],
      expectedFindings: 1,
      expectedSubstrings: ["OWN-1: unrecognised status maybe"],
    },
    {
      what: "a closing section naming an existing and a missing file reports only the missing one",
      text:
        `${header}${row("OWN-1", "open - owner")}\n` +
        "- **OWN-1 (trademark)** -- brief in \`docs/a.md\`; annex in \`docs/gone.md\`.\n",
      existing: ["docs/a.md"],
      expectedFindings: 1,
      expectedSubstrings: ["OWN-1: its closing section names docs/gone.md, which does not exist"],
      forbiddenSubstrings: ["docs/a.md", "names no repository file"],
    },
  ];

  for (const fixture of fixtures) {
    const existing = new Set(fixture.existing ?? []);
    const { findings } = scan({ text: fixture.text, fileExists: (path) => existing.has(path) });
    if (findings.length !== fixture.expectedFindings) {
      problems.push(
        `${fixture.what}: ${findings.length} finding(s), expected ${fixture.expectedFindings}` +
          (findings.length > 0 ? ` [${findings.join("; ")}]` : ""),
      );
    }
    for (const substring of fixture.expectedSubstrings ?? []) {
      if (!findings.some((finding) => finding.includes(substring))) {
        problems.push(`${fixture.what}: no finding contains "${substring}"`);
      }
    }
    for (const substring of fixture.forbiddenSubstrings ?? []) {
      if (findings.some((finding) => finding.includes(substring))) {
        problems.push(`${fixture.what}: a finding contains "${substring}", which it must not`);
      }
    }
  }

  if (problems.length === 0) {
    console.log(`check-owner-rows: self-test PASS - ${fixtures.length} fixture(s)`);
    process.exit(0);
  }
  for (const problem of problems) console.error(`FAIL  self-test: ${problem}`);
  console.error(`check-owner-rows: self-test failed (${problems.length} problem(s))`);
  process.exit(2);
}

let parsed;
try {
  parsed = parseArgs({
    options: {
      list: { type: "boolean", default: false },
      json: { type: "boolean", default: false },
      "self-test": { type: "boolean", default: false },
      help: { type: "boolean", default: false },
    },
  });
} catch (error) {
  console.error(`check-owner-rows: ${error.message}`);
  console.error(`check-owner-rows: ${USAGE}`);
  process.exit(2);
}
const { values } = parsed;

if (values.help) {
  console.log(`Usage: node scripts/check-owner-rows.mjs [--list] [--json] [--self-test]

Reads governance/DECISIONS.md and requires every "Open owner decisions" row to
carry a closing section -- prose after the row that names the row's id -- whose
backticked repository file paths all exist on disk, and a status that is one of
open, taken, answered or superseded.

  --list       one line per row: <id>  <status>  <paths its closing section names>
  --json       the rows, the counts and the findings as one JSON object
  --self-test  run the guard against its own fixtures (never reads the document)

Exit codes: 0 pass, 1 findings, 2 setup failure.`);
  process.exit(0);
}

if (values["self-test"]) selfTest();

let text;
try {
  text = readFileSync(DOC, "utf8");
} catch (error) {
  console.error(`check-owner-rows: cannot read ${DOC}: ${error.message}`);
  process.exit(2);
}

const { rows, findings } = scan({
  text,
  fileExists: (path) => existsSync(resolve(ROOT, path)),
});

const rowCount = rows.length;
const closingReferences = rows.filter((row) => row.sections.length > 0).length;
if (rowCount < MIN_OWNER_ROWS || closingReferences < MIN_OWNER_ROWS) {
  console.error(
    `check-owner-rows: setup failure - ${rowCount} owner row(s) and ` +
      `${closingReferences} closing-section reference(s), fewer than the floor of ${MIN_OWNER_ROWS} ` +
      "(a guard that reads nothing must never print PASS)",
  );
  process.exit(2);
}

if (values.json) {
  console.log(
    JSON.stringify(
      {
        rows: rows.map((row) => ({ id: row.id, status: row.status, paths: row.paths })),
        counts: { rows: rowCount, closingReferences },
        findings,
      },
      null,
      2,
    ),
  );
  process.exit(findings.length === 0 ? 0 : 1);
}

if (values.list) {
  for (const row of rows) {
    console.log(`${row.id}  ${row.status}  ${row.paths.length > 0 ? row.paths.join(", ") : "-"}`);
  }
  process.exit(findings.length === 0 ? 0 : 1);
}

if (findings.length > 0) {
  console.error(`check-owner-rows: FAIL - ${findings.length} finding(s) in governance/DECISIONS.md:`);
  for (const finding of findings) console.error(`  ${finding}`);
  process.exit(1);
}

console.log(
  `check-owner-rows: PASS - ${rowCount} owner row(s), each with a closing section and an existing reference`,
);
process.exit(0);
