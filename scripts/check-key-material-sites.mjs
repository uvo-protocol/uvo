#!/usr/bin/env node
// Key-material guard — fails when a production source starts materialising a
// signing key at a **new** place without saying so.
//
// Why it exists: signing key material is created in this repository (the HIDE
// adapter's `Device`, and the callers that build one), and a security condition
// requires that a key be held by a device that cannot export it. A slice that
// spreads key creation to a new call site is therefore a security-relevant
// change, and it must be visible in review rather than arriving inside an
// unrelated commit.
//
// The rule is an explicit marker: a key-materialising call in a production file
// is allowed only when the same line, or the line above it, carries
// `key-material-ok:` with a reason. A new call site without one fails this gate
// until someone writes down why it is there.
//
//   node scripts/check-key-material-sites.mjs
//   node scripts/check-key-material-sites.mjs --json
//   node scripts/check-key-material-sites.mjs --self-test
//
// ## What it does NOT cover, stated rather than implied
//
// - **Test code inside a production file.** `#[cfg(test)]` modules are excluded
//   with the convention that a test module is the trailing region of its file:
//   everything after the file's LAST `#[cfg(test)]` line is ignored. A test
//   module placed above production code would be scanned, and would then need a
//   marker like any other line.
// - **Files under a `tests/` directory** are excluded outright: those are the
//   oracles, and a key built there is a fixture.
// - **Example, benchmark and fuzz code** outside `src/` directories is not
//   scanned.
// - It is a **source-level** rule. It cannot see a key materialised through a
//   path this script does not name, which is why the list of patterns lives in
//   one place and is meant to grow with the code.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, extname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const repoRoot = dirname(dirname(fileURLToPath(import.meta.url)));

// The calls that bring a signing key into being. Add a pattern here when the
// code gains a new way to materialise one.
const KEY_MATERIAL_CALLS = [
  /Device::from_seed\s*\(/,
  /Device::generate\s*\(/,
  /SigningIdentity::from_bytes\s*\(/,
  /SigningIdentity::generate\s*\(/,
];

const MARKER = "key-material-ok:";
const SCAN_ROOTS = ["crates", "apps"];

const { values } = parseArgs({
  options: {
    json: { type: "boolean", default: false },
    help: { type: "boolean", default: false },
    "self-test": { type: "boolean", default: false },
  },
});

if (values.help) {
  console.log(`Usage: node scripts/check-key-material-sites.mjs [--json] [--self-test]

Scans production sources under ${SCAN_ROOTS.join(", ")} for signing-key creation
and requires each one to carry a "${MARKER} <reason>" marker on its own line or
the line above. Test modules at the end of a file and files under tests/ are
skipped. --self-test runs the rule against its own fixtures and a population
floor, so a rule that had gone deaf fails instead of passing in silence.`);
  process.exit(0);
}

/** Every ``*.rs`` file under a `src/` directory below `root`. */
function sourceFiles(root) {
  const found = [];
  const walk = (dir) => {
    let entries;
    try {
      entries = readdirSync(dir, { withFileTypes: true });
    } catch {
      return;
    }
    for (const entry of entries) {
      const full = join(dir, entry.name);
      if (entry.isDirectory()) {
        if (entry.name === "target" || entry.name === "tests") continue;
        walk(full);
        continue;
      }
      if (extname(entry.name) !== ".rs") continue;
      // Only production code: a file directly inside a `src/` directory tree.
      if (!dirname(full).split(/[\\/]/).includes("src")) continue;
      found.push(full);
    }
  };
  walk(root);
  return found;
}

/**
 * The rule over one file's text. Pure, so the self-test drives it with fixtures
 * rather than with files on disk.
 *
 * Convention: a test module is the trailing region of its file — everything from
 * the file's LAST `#[cfg(test)]` line onward.
 */
export function scanText(text) {
  const lines = text.split(/\r?\n/);
  let lastTestModule = -1;
  lines.forEach((line, index) => {
    if (line.includes("#[cfg(test)]")) lastTestModule = index;
  });
  const unmarked = [];
  let productionCalls = 0;
  for (let index = 0; index < lines.length; index += 1) {
    if (lastTestModule !== -1 && index >= lastTestModule) continue;
    const line = lines[index];
    if (line.trimStart().startsWith("//")) continue;
    if (!KEY_MATERIAL_CALLS.some((pattern) => pattern.test(line))) continue;
    productionCalls += 1;
    const previous = index > 0 ? lines[index - 1] : "";
    if (line.includes(MARKER) || previous.includes(MARKER)) continue;
    unmarked.push({ line: index + 1, text: line.trim() });
  }
  return { unmarked, productionCalls };
}

/** The rule over the repository. Returns the counts the verdict is built from. */
function scanRepository() {
  const result = { scanned: 0, marked: 0, findings: [] };
  for (const root of SCAN_ROOTS) {
    const abs = join(repoRoot, root);
    try {
      statSync(abs);
    } catch {
      continue;
    }
    for (const file of sourceFiles(abs)) {
      result.scanned += 1;
      const rel = relative(repoRoot, file).replace(/\\/g, "/");
      const { unmarked, productionCalls } = scanText(readFileSync(file, "utf8"));
      result.marked += productionCalls - unmarked.length;
      for (const entry of unmarked) result.findings.push(`${rel}:${entry.line}: ${entry.text}`);
    }
  }
  return result;
}

const { scanned, marked, findings } = scanRepository();

// ---------------------------------------------------------------------------
// Self-test: the rule fails when it should, and a green run is not vacuous
// ---------------------------------------------------------------------------
function selfTest() {
  const problems = [];
  const fixtures = [
    {
      what: "an unmarked call fails",
      text: "fn a() {\n    let device = Device::generate().unwrap();\n}\n",
      unmarked: 1,
    },
    {
      what: "a marker on the line above passes",
      text: "fn a() {\n    // key-material-ok: fixture\n    let device = Device::generate().unwrap();\n}\n",
      unmarked: 0,
    },
    {
      what: "a marker on the same line passes",
      text: "fn a() {\n    let device = Device::generate().unwrap(); // key-material-ok: fixture\n}\n",
      unmarked: 0,
    },
    {
      what: "a trailing test module is excluded",
      text: "fn production() {}\n\n#[cfg(test)]\nmod tests {\n    fn a() {\n        let device = Device::generate().unwrap();\n    }\n}\n",
      unmarked: 0,
    },
    {
      what: "a comment naming the call is not a call",
      text: "fn a() {\n    // Device::generate() is used elsewhere\n}\n",
      unmarked: 0,
    },
    {
      what: "seed restore is covered too",
      text: "fn a() {\n    let device = Device::from_seed(&seed).unwrap();\n}\n",
      unmarked: 1,
    },
  ];
  for (const fixture of fixtures) {
    const { unmarked } = scanText(fixture.text);
    if (unmarked.length !== fixture.unmarked) {
      problems.push(`${fixture.what}: got ${unmarked.length} finding(s), expected ${fixture.unmarked}`);
    }
  }
  // The repository itself, plus the floor that makes a green run mean something:
  // a rule that had gone deaf (no files walked, no call ever matched) must fail
  // here rather than pass in silence.
  const real = scanRepository();
  if (real.findings.length !== 0) {
    problems.push(`the repository has ${real.findings.length} unmarked call(s): ${real.findings[0]}`);
  }
  if (real.scanned < 20) problems.push(`only ${real.scanned} production file(s) scanned (floor 20)`);
  if (real.marked < 8) problems.push(`only ${real.marked} marked call(s) found (floor 8)`);

  if (problems.length === 0) {
    console.log(
      `check-key-material-sites: PASS - self-test clean (${fixtures.length} fixtures), ${real.marked} marked call(s) in ${real.scanned} production file(s)`,
    );
    process.exit(0);
  }
  for (const problem of problems) console.error(`FAIL  self-test: ${problem}`);
  console.error(`check-key-material-sites: self-test failed (${problems.length} problem(s))`);
  process.exit(1);
}

if (values["self-test"]) selfTest();

if (values.json) {
  console.log(JSON.stringify({ scanned, marked, findings }, null, 2));
} else if (findings.length === 0) {
  console.log(
    `check-key-material-sites: PASS - ${marked} marked key-materialising call(s) in ${scanned} production file(s), none unmarked`,
  );
} else {
  for (const finding of findings) console.error(`FAIL  ${finding}`);
  console.error(
    `check-key-material-sites: ${findings.length} unmarked key-materialising call(s); add a "${MARKER} <reason>" comment on the line or above it`,
  );
}
process.exit(findings.length === 0 ? 0 : 1);
