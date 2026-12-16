#!/usr/bin/env node
// Prose counts against the tree -- the gate half of audit idea 12.
//
// `docs/status/2026-12-15-protocol-audit-and-gaps.md` (section 8, idea 12) asked
// for a gate that derives the crate count from `crates/` and compares it with the
// prose, after the audit measured `README.md` claiming 11 crates where the tree
// held 17. The README half landed in the same wave (section 10, item 12, records
// that state); this closes the gate half, so the next crate added without its
// prose updated fails here instead of drifting silently.
//
// Two counts are derived from the tree and compared with every prose statement
// that counts the tree as an inventory:
//
//   * the crate count -- directories under `crates/` holding a `Cargo.toml`;
//   * the independent-implementation count -- directories under
//     `conformance/implementations/`, each an implementation that imports no
//     uvo-* crate.
//
// `README.md` is checked exactly: a stated count that disagrees with the tree is
// a finding, and the finding names both numbers.
//
// `AGENTS.md` is trust surface -- an agent cannot edit it, it needs an owner
// ticket -- and it still carries the pre-correction counts. Its two Layout-block
// lines are therefore carried as EXPLICIT PENDING entries below, each naming the
// file, the line, the wrong value it tolerates, and the proposal that fixes them
// (`UVOAGENTSLAYOUTCOUNTS20261216`; the check names the proposal but does not
// read it -- it lives outside the repository, and a CI runner has no copy of it).
//
// A pending entry FAILS WHEN STALE: the moment its line no longer states the
// pending value (the owner applied the proposal, or the line changed another
// way), the exemption tolerates nothing and this check refuses until the entry
// is removed from this file. So the gate neither mis-fires while the proposal is
// unapplied nor keeps tolerating a wrong line after it lands.
//
// Deliberately NOT checked: the "at least two independent implementations"
// phrases (`README.md` section 4, `conformance/README.md`, and the prose echoes
// in `AGENTS.md` and `README.md`). They state the launch gate -- a floor -- not
// an inventory of what the tree holds, so comparing them as counts would be
// wrong rather than strict. Only a statement that counts the tree is compared.
//
// Usage:
//   node scripts/check-crate-count.mjs
//   node scripts/check-crate-count.mjs --self-test
//
// Exit codes:
//   0  every stated count matches the tree (pending entries printed as notes)
//   1  a stated count disagrees with the tree, a statement is missing, or a
//      pending entry is stale
//   2  a directory or file this check reads is absent

import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");

const PROPOSAL_ID = "UVOAGENTSLAYOUTCOUNTS20261216";

/**
 * The quantities the prose states as an inventory count, each with the narrow
 * pattern that finds its statement. One pattern per file: a file can phrase one
 * count differently from another, and the narrow patterns keep a match from
 * landing on a sentence that is not counting the tree.
 */
const QUANTITIES = [
  {
    id: "crates",
    what: "the crate count",
    targets: [
      // README.md's repository map: "17 crates: uvo-types ... uvo-storage".
      { file: "README.md", pattern: /(\d+)\s+crates\b/ },
      // AGENTS.md's Layout block: "11 Rust crates: uvo-types, ...".
      { file: "AGENTS.md", pattern: /(\d+)\s+Rust crates\b/ },
    ],
  },
  {
    id: "implementations",
    what: "the independent-implementation count",
    targets: [
      // The Layout-block line that both names and counts the implementations:
      // "{independent-js,independent-go}, two independent implementations that
      // import no uvo-* crate". The other mentions of "two independent
      // implementations" in AGENTS.md and README.md echo the launch gate
      // ("at least two") and are deliberately not matched -- see the header.
      {
        file: "AGENTS.md",
        pattern: /(\w+)\s+independent implementations? that import no uvo-\* crate/,
      },
    ],
  },
];

/**
 * Prose lines that still carry a pre-correction count and cannot be edited from
 * an agent session: `AGENTS.md` is trust surface, so it changes only through an
 * owner ticket, and the exact replacement text plus the measurements are filed
 * as the named proposal. Each entry tolerates one line carrying one wrong value
 * and fails when that value is gone, so it cannot outlive the drift it excuses.
 */
const PENDING = [
  {
    file: "AGENTS.md",
    quantity: "crates",
    line: "the `crates/` line of the Layout block",
    pendingValue: 11,
    pendingText: "11 Rust crates",
    proposalId: PROPOSAL_ID,
  },
  {
    file: "AGENTS.md",
    quantity: "implementations",
    line: "the `conformance/` line of the Layout block",
    pendingValue: 2,
    pendingText: "two independent implementations that import no uvo-* crate",
    proposalId: PROPOSAL_ID,
  },
];

/** Number words a count statement may use, beside digits. */
const NUMBER_WORDS = new Map([
  ["one", 1],
  ["two", 2],
  ["three", 3],
  ["four", 4],
  ["five", 5],
  ["six", 6],
  ["seven", 7],
  ["eight", 8],
  ["nine", 9],
  ["ten", 10],
  ["eleven", 11],
  ["twelve", 12],
]);

/** The number a statement's captured token names, or null when it names none. Pure. */
function parseCount(token) {
  if (/^\d+$/.test(token)) return Number(token);
  return NUMBER_WORDS.get(token.toLowerCase()) ?? null;
}

/**
 * The count one prose text states, as `{ value, text }` (the matched phrase is
 * kept for the messages), or null when the statement is not there. Pure, so the
 * self-test drives it with fixtures rather than with files on disk.
 */
function statedCount(text, pattern) {
  const match = pattern.exec(text);
  if (match === null) return null;
  const value = parseCount(match[1]);
  if (value === null) return null;
  return { value, text: match[0].trim() };
}

/** The pattern that finds one pending entry's statement. Pure. */
function patternFor(entry) {
  const quantity = QUANTITIES.find((candidate) => candidate.id === entry.quantity);
  return quantity.targets.find((candidate) => candidate.file === entry.file).pattern;
}

/**
 * The comparison itself, pure: the counts derived from the tree (`derived`),
 * against the text of each prose file (`files`, a Map of name to contents), for
 * the given pending entries. Returns the notes (what matched, and which entries
 * are still pending) and the findings; the self-test drives it with fixtures and
 * no filesystem.
 */
function evaluate({ derived, files, pending }) {
  const notes = [];
  const findings = [];

  for (const quantity of QUANTITIES) {
    const derivedValue = derived[quantity.id];
    for (const target of quantity.targets) {
      const text = files.get(target.file);
      if (typeof text !== "string") {
        findings.push(`${target.file}: cannot check ${quantity.what} - the file was not read`);
        continue;
      }
      const statement = statedCount(text, target.pattern);
      if (statement === null) {
        findings.push(
          `${target.file}: the statement of ${quantity.what} is not there any more ` +
            `(no phrase matching ${target.pattern.source}); restore the statement, or update this check`,
        );
        continue;
      }
      if (statement.value === derivedValue) {
        notes.push(`${target.file} states "${statement.text}" - matches the tree (${derivedValue})`);
        continue;
      }
      const entry = pending.find(
        (candidate) => candidate.file === target.file && candidate.quantity === quantity.id,
      );
      if (entry !== undefined && statement.value === entry.pendingValue) {
        notes.push(
          `${target.file} (${entry.line}) still states "${statement.text}" where the tree holds ` +
            `${derivedValue} - pending on proposal ${entry.proposalId} (trust surface, not applied here)`,
        );
        continue;
      }
      findings.push(
        `${target.file} states "${statement.text}" (${statement.value}); the tree holds ${derivedValue} - ` +
          `update the prose, or file a proposal and add a pending entry here`,
      );
    }
  }

  // A pending exemption must not outlive the drift it excuses: it applies while
  // its line still states the pending value, and is stale the moment it does not
  // (the proposal was applied, the line was reworded, or the value changed).
  for (const entry of pending) {
    const text = files.get(entry.file);
    const statement = typeof text === "string" ? statedCount(text, patternFor(entry)) : null;
    const derivedValue = derived[entry.quantity];
    const where = `${entry.file} (${entry.line})`;
    if (statement === null) {
      findings.push(
        `the pending exemption for ${where} is stale: the line no longer states anything ` +
          `matching "${entry.pendingText}"; remove the exemption from scripts/check-crate-count.mjs ` +
          `(proposal ${entry.proposalId})`,
      );
    } else if (statement.value !== entry.pendingValue) {
      findings.push(
        `the pending exemption for ${where} is stale: the line now states "${statement.text}" ` +
          `(${statement.value}), not the pending value ${entry.pendingValue}` +
          (statement.value === derivedValue ? " - it matches the tree now" : "") +
          `; remove the exemption from scripts/check-crate-count.mjs (proposal ${entry.proposalId})`,
      );
    } else if (derivedValue === entry.pendingValue) {
      findings.push(
        `the pending exemption for ${where} no longer excuses anything: its pending value ` +
          `${entry.pendingValue} equals the count derived from the tree; remove the exemption from ` +
          "scripts/check-crate-count.mjs",
      );
    }
  }

  return { notes, findings };
}

/**
 * Directories under `dir` that hold a `Cargo.toml`, sorted; null when `dir` is
 * not there. The same derivation `.cargo/mutants.toml`'s coverage gate uses: a
 * crate is a directory with a manifest, not a name.
 */
function crateDirectories(dir) {
  if (!existsSync(dir)) return null;
  return readdirSync(dir, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && existsSync(join(dir, entry.name, "Cargo.toml")))
    .map((entry) => entry.name)
    .sort();
}

/** Directories under `dir`, sorted; null when `dir` is not there. */
function implementationDirectories(dir) {
  if (!existsSync(dir)) return null;
  return readdirSync(dir, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort();
}

// ---------------------------------------------------------------------------
// Self-test: every arm fires when it should, and the derivation counts the tree
// ---------------------------------------------------------------------------
function selfTest() {
  const problems = [];
  let fixtureCount = 0;

  /** One line per fixture: PASS or FAIL, with what was observed. */
  const fixture = (ok, what, detail) => {
    fixtureCount += 1;
    console.log(`${ok ? "PASS" : "FAIL"}  ${what}: ${detail}`);
    if (!ok) problems.push(`${what}: ${detail}`);
  };

  const readme = (count) =>
    [
      "# UVO Protocol - Universal Value Object",
      "Status: specification + reference implementation.",
      `├── crates/                            ← ${count} crates: uvo-types … uvo-storage`,
    ].join("\n");
  const agents = ({ crateCount, implementationWord }) =>
    [
      "## Layout",
      "",
      `    crates/          ${crateCount} Rust crates: uvo-types, uvo-format`,
      "    apps/            uvo-cli (the Genesis + conformance CLI)",
      "    conformance/     frozen vectors + the differential harness",
      `                     and implementations/{independent-js,independent-go}, ${implementationWord} independent implementations that import no uvo-* crate`,
    ].join("\n");
  const filesWith = ({ readmeCount, crateCount, implementationWord }) =>
    new Map([
      ["README.md", readme(readmeCount)],
      ["AGENTS.md", agents({ crateCount, implementationWord })],
    ]);
  const derived = { crates: 17, implementations: 3 };

  const fixtures = [
    {
      what: "README matching, the applied steady state (entries removed)",
      files: filesWith({ readmeCount: 17, crateCount: 17, implementationWord: "three" }),
      pending: [],
      expectedFindings: 0,
      expectedNotes: 3,
      expectFindingTexts: [],
      expectNoteTexts: [
        'README.md states "17 crates" - matches the tree (17)',
        'AGENTS.md states "17 Rust crates" - matches the tree (17)',
        'AGENTS.md states "three independent implementations that import no uvo-* crate" - matches the tree (3)',
      ],
    },
    {
      what: "README drifted: the finding names both numbers",
      files: filesWith({ readmeCount: 16, crateCount: 17, implementationWord: "three" }),
      pending: [],
      expectedFindings: 1,
      expectedNotes: 2,
      expectFindingTexts: ['README.md states "16 crates" (16); the tree holds 17'],
      expectNoteTexts: [],
    },
    {
      what: "pending AGENTS.md entries present: pass with a note each",
      files: filesWith({ readmeCount: 17, crateCount: 11, implementationWord: "two" }),
      pending: PENDING,
      expectedFindings: 0,
      expectedNotes: 3,
      expectFindingTexts: [],
      expectNoteTexts: [
        'still states "11 Rust crates" where the tree holds 17',
        `pending on proposal ${PROPOSAL_ID}`,
        'still states "two independent implementations that import no uvo-* crate" where the tree holds 3',
      ],
    },
    {
      what: "pending entries stale after the proposal is applied: fail, remove them",
      files: filesWith({ readmeCount: 17, crateCount: 17, implementationWord: "three" }),
      pending: PENDING,
      expectedFindings: 2,
      expectedNotes: 3,
      expectFindingTexts: [
        "is stale",
        `remove the exemption from scripts/check-crate-count.mjs (proposal ${PROPOSAL_ID})`,
      ],
      expectNoteTexts: [],
    },
    {
      what: "a value neither the tree's nor the pending one is refused",
      files: filesWith({ readmeCount: 17, crateCount: 12, implementationWord: "two" }),
      pending: PENDING,
      expectedFindings: 2,
      expectedNotes: 2,
      expectFindingTexts: [
        'AGENTS.md states "12 Rust crates" (12); the tree holds 17',
        "is stale",
      ],
      expectNoteTexts: ['still states "two independent implementations that import no uvo-* crate"'],
    },
    {
      what: "a statement that is gone is refused, not skipped",
      files: new Map([
        ["README.md", "# UVO Protocol\nNo count statement here."],
        ["AGENTS.md", agents({ crateCount: 17, implementationWord: "three" })],
      ]),
      pending: [],
      expectedFindings: 1,
      expectedNotes: 2,
      expectFindingTexts: ["README.md: the statement of the crate count is not there any more"],
      expectNoteTexts: [],
    },
  ];

  for (const case_ of fixtures) {
    const outcome = evaluate({ derived, files: case_.files, pending: case_.pending });
    const ok =
      outcome.findings.length === case_.expectedFindings &&
      outcome.notes.length === case_.expectedNotes &&
      case_.expectFindingTexts.every((text) => outcome.findings.some((finding) => finding.includes(text))) &&
      case_.expectNoteTexts.every((text) => outcome.notes.some((note) => note.includes(text)));
    fixture(
      ok,
      case_.what,
      `${outcome.findings.length} finding(s), ${outcome.notes.length} note(s); expected ` +
        `${case_.expectedFindings} finding(s), ${case_.expectedNotes} note(s)`,
    );
  }

  // The derivation itself, on a fixture directory: a crate is a directory with a
  // Cargo.toml (a directory without one, and a plain file, do not count), and an
  // implementation is a directory under the implementations root.
  const dir = mkdtempSync(join(tmpdir(), "uvo-crate-count-"));
  try {
    for (const name of ["aaa", "bbb", "ccc"]) mkdirSync(join(dir, "crates", name), { recursive: true });
    writeFileSync(join(dir, "crates", "aaa", "Cargo.toml"), "[package]\n");
    writeFileSync(join(dir, "crates", "bbb", "Cargo.toml"), "[package]\n");
    writeFileSync(join(dir, "crates", "notes.txt"), "not a crate\n");
    for (const name of ["independent-js", "independent-go"]) {
      mkdirSync(join(dir, "implementations", name), { recursive: true });
    }
    writeFileSync(join(dir, "implementations", "README.md"), "not a directory\n");
    const crates = crateDirectories(join(dir, "crates"));
    const implementations = implementationDirectories(join(dir, "implementations"));
    const ok =
      Array.isArray(crates) &&
      crates.length === 2 &&
      crates[0] === "aaa" &&
      crates[1] === "bbb" &&
      Array.isArray(implementations) &&
      implementations.length === 2 &&
      implementations[0] === "independent-go" &&
      implementations[1] === "independent-js" &&
      crateDirectories(join(dir, "absent")) === null &&
      implementationDirectories(join(dir, "absent")) === null;
    fixture(
      ok,
      "the derivation on a fixture directory",
      `crates [${crates}], implementations [${implementations}]; a missing directory gives null`,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }

  if (problems.length === 0) {
    console.log(`check-crate-count: self-test PASS - ${fixtureCount} fixture(s)`);
    process.exit(0);
  }
  for (const problem of problems) console.error(`FAIL  self-test: ${problem}`);
  console.error(`check-crate-count: self-test failed (${problems.length} problem(s))`);
  process.exit(1);
}

if (process.argv.includes("--help")) {
  console.log(`Usage: node scripts/check-crate-count.mjs [--self-test]

Derives the crate count (directories under crates/ holding a Cargo.toml) and the
independent-implementation count (directories under conformance/implementations/)
and compares them with the prose that states them. README.md is checked exactly;
the two AGENTS.md Layout-block lines are carried as explicit pending entries
(proposal ${PROPOSAL_ID}) that fail when stale. --self-test runs the fixtures.`);
  process.exit(0);
}

if (process.argv.includes("--self-test")) selfTest();

const cratesDir = join(root, "crates");
const implementationsDir = join(root, "conformance", "implementations");
const crateNames = crateDirectories(cratesDir);
const implementationNames = implementationDirectories(implementationsDir);
if (crateNames === null || implementationNames === null) {
  console.error(`check-crate-count: cannot read ${cratesDir} or ${implementationsDir}`);
  process.exit(2);
}
const derived = { crates: crateNames.length, implementations: implementationNames.length };

const files = new Map();
for (const name of ["README.md", "AGENTS.md"]) {
  const path = join(root, name);
  if (!existsSync(path)) {
    console.error(`check-crate-count: cannot read ${path}`);
    process.exit(2);
  }
  files.set(name, readFileSync(path, "utf8"));
}

const outcome = evaluate({ derived, files, pending: PENDING });

console.log(`check-crate-count: compared the tree against the prose:`);
console.log(`  crates/                      ${derived.crates} crate(s): ${crateNames.join(", ")}`);
console.log(
  `  conformance/implementations/ ${derived.implementations} independent implementation(s): ` +
    implementationNames.join(", "),
);
for (const note of outcome.notes) console.log(`  note: ${note}`);
for (const finding of outcome.findings) console.error(`FAIL  ${finding}`);

if (outcome.findings.length === 0) {
  const statements = QUANTITIES.reduce((sum, quantity) => sum + quantity.targets.length, 0);
  console.log(
    `check-crate-count: PASS - ${QUANTITIES.length} count(s) derived from the tree, ` +
      `${statements} prose statement(s) checked, ${PENDING.length} pending exemption(s) still applicable`,
  );
  process.exit(0);
}
console.error(`check-crate-count: ${outcome.findings.length} problem(s)`);
process.exit(1);
