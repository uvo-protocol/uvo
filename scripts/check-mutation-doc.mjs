#!/usr/bin/env node
// The recorded mutation numbers must match the document that quotes them.
//
// `docs/mutation-testing.md` states a measured result three times over: the
// headline "N mutants tested in M: C caught, U unviable", the wrapper's own
// summary block, and the "all" row of the per-slice table. `docs/mutation-latest.json`
// is the machine-readable record of the run those numbers came from. Neither is
// generated from the other, so the two drift apart silently -- and a measurement
// block that no longer describes the code is a claim nothing re-checks.
//
// This guard closes that gap. It fails when:
//
//   * the document's three statements disagree with each other or with the record;
//   * the arithmetic does not hold (generated = caught + missed + unviable + timeout);
//   * the record contains survivors (a run with survivors is not the latest
//     measured result of a green gate);
//   * the scope size stated in the document, or the number of files in
//     `.cargo/mutants.toml`'s `examine_globs`, differs from the record -- so
//     widening the scope without touching the document fails here;
//   * a local `target/mutants.out/` report exists, covers at least as many
//     mutants as the record, and its counts differ from the record (so a run
//     after the covered code changed cannot leave the document stale). A report
//     that is smaller than the record came from a filtered run (`-F apps/uvo-cli`,
//     the documented pre-push check) or from a run that was interrupted; it is
//     named and skipped rather than reported as drift;
//   * a file the record's scope covers (an `.cargo/mutants.toml` `examine_globs`
//     entry) changed between the recorded commit and HEAD -- so the recorded
//     numbers describe a tree the scope no longer matches. Added 2026-12-15:
//     `crates/uvo-hide/src/lib.rs` changed in `258c0ab`, a commit AFTER the
//     recorded `4666f34`, and the ancestry check alone stayed silent;
//   * the same totals, stated in prose in `docs/limitations.md`,
//     `docs/README.md` and the site's hand-maintained copy of the limitations
//     page, disagree with the record (those three DID drift: they still said
//     643/573/70 after the scope had grown to 669/598/71).
//
// Usage:
//   node scripts/check-mutation-doc.mjs
//   node scripts/check-mutation-doc.mjs --from-target --runtime 34m --source "local run"
//   node scripts/check-mutation-doc.mjs --self-test
//
// `--from-target` records a finished local run: it reads the report the gate
// wrapper left in `target/mutants.out/` and rewrites `docs/mutation-latest.json`.
// It is a deliberate act, so it is not done automatically by a gate run; the
// numbers in `docs/mutation-testing.md` are then yours to transcribe, and this
// guard tells you exactly which statement is still behind.
//
// Exit codes:
//   0  the document and the record agree
//   1  they disagree (the difference is named)
//   2  a file could not be read, or the report to record is missing

import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
// The mutant list is defined once, here and in `check-mutant-scope.mjs`.
import { listFromCargo, summarise } from "./lib/mutant-list.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");

const docPath = join(root, "docs", "mutation-testing.md");
const recordPath = join(root, "docs", "mutation-latest.json");
const tomlPath = join(root, ".cargo", "mutants.toml");
const outDir = join(root, "target", "mutants.out");

function die(message) {
  console.error(`check-mutation-doc: ${message}`);
  process.exit(2);
}

function readText(path) {
  if (!existsSync(path)) die(`cannot read ${path}`);
  return readFileSync(path, "utf8");
}

/** Run a command and capture it; used for the `git` questions this script asks. */
function run(command, args) {
  return spawnSync(command, args, { cwd: root, encoding: "utf8", shell: false });
}

function nonEmptyLines(path) {
  if (!existsSync(path)) return [];
  return readFileSync(path, "utf8")
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);
}

/** The files `.cargo/mutants.toml` mutates, one per `examine_globs` entry. */
function scopeFiles() {
  const text = readText(tomlPath);
  const array = /examine_globs\s*=\s*\[([\s\S]*?)\]/.exec(text);
  if (!array) die("`.cargo/mutants.toml` has no examine_globs array");
  const entries = array[1]
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.startsWith('"'));
  if (entries.length === 0) die("`examine_globs` is empty");
  return entries;
}

/**
 * One `examine_globs` line as a git pathspec. `scopeFiles()` returns each line as it
 * appears in `.cargo/mutants.toml` -- quoted and comma-terminated, e.g.
 * `"crates/uvo-hide/src/lib.rs",` -- and that string is NOT a pathspec git can match.
 * Pure, so the self-test proves the unquoting rather than trusting it.
 */
function scopePath(entry) {
  const match = /^"(.*)"\s*,?\s*$/.exec(entry.trim());
  return match ? match[1] : entry.trim();
}

/**
 * Which of the scope's entries changed between the recorded commit and HEAD, and how
 * many entries were examined at all. `changed` answers "did this path move since the
 * recorded commit?" so the self-test can drive this with fixtures and no repository.
 * The examined count is the population floor: a run over zero entries proves nothing,
 * and the caller reports it rather than passing vacuously.
 */
function scopeDrift(entries, changed) {
  const drifted = entries.filter((entry) => changed(entry));
  return { checked: entries.length, drifted };
}

/** Every statement of the numbers in the document, or null when it is gone. */
function numbersFromDoc(text) {
  const summary = /^[ \t]*generated\s*:\s*(\d+)\s*$\n^[ \t]*caught\s*:\s*(\d+)\s*$\n^[ \t]*missed\s*:\s*(\d+)\s*$\n^[ \t]*unviable\s*:\s*(\d+)\s*$\n^[ \t]*timeout\s*:\s*(\d+)\s*$/m.exec(
    text,
  );
  const headline = /(\d+)\s+mutants tested in (\S+):\s*(\d+)\s*caught,\s*(\d+)\s*unviable/.exec(text);
  const allRow = /^\|\s*all\s*\|([^|]*)\|([^|]*)\|([^|]*)\|([^|]*)\|([^|]*)\|/m.exec(text);
  const measured = /^## Latest measured result -- (\d{4}-\d{2}-\d{2})/m.exec(text);
  const scopeClaims = [
    ...text.matchAll(/(\d+)\s+(?:mutation targets|files, listed under Configuration)/g),
  ].map((match) => Number(match[1]));

  if (!summary) die("the document no longer carries the wrapper's summary block");
  if (!headline) die('the document no longer carries an "N mutants tested in M" line');
  if (!allRow) die('the document no longer carries the per-slice "all" row');
  if (!measured) die('the document no longer carries a "Latest measured result" heading');
  if (scopeClaims.length === 0) die("the document no longer states the size of the scope");

  return {
    summary: {
      generated: Number(summary[1]),
      caught: Number(summary[2]),
      missed: Number(summary[3]),
      unviable: Number(summary[4]),
      timeout: Number(summary[5]),
    },
    headline: {
      generated: Number(headline[1]),
      runtime: headline[2],
      caught: Number(headline[3]),
      unviable: Number(headline[4]),
    },
    allRow: {
      generated: Number(allRow[2]),
      caught: Number(allRow[3]),
      unviable: Number(allRow[4]),
      missed: Number(allRow[5]),
    },
    measured: measured[1],
    scopeClaims,
  };
}

function flagValue(name) {
  const index = process.argv.indexOf(name);
  return index === -1 ? null : process.argv[index + 1];
}

// ---------------------------------------------------------------------------
// Self-test: the scope-drift check fires when it should, and is not vacuous
// ---------------------------------------------------------------------------
function selfTest() {
  const problems = [];
  // The population floor: an all-but-empty fixture proves nothing, so a real fixture
  // must carry at least this many entries, and every one must be examined.
  const SCOPE_FLOOR = 3;
  // Raw `.cargo/mutants.toml` lines, exactly as `scopeFiles()` returns them: quoted
  // and comma-terminated. The parser must turn them into paths a pathspec can match.
  const rawEntries = [
    '"crates/uvo-hide/src/lib.rs",',
    '"crates/uvo-format/src/lib.rs",',
    '"apps/uvo-cli/src/main.rs",',
  ];
  const entries = rawEntries.map(scopePath);

  // Arm D: an `examine_globs` line becomes a bare path (a quoted pathspec matches
  // nothing, which is how the drift check was silently deaf before 2026-12-15).
  if (entries[0] !== "crates/uvo-hide/src/lib.rs" || entries.some((path) => path.includes('"'))) {
    problems.push(`an examine_globs line was not unquoted (got ${JSON.stringify(entries)})`);
  }

  // Arm A: a scope file changed since the recorded commit -- must be reported BY NAME.
  const oneChanged = scopeDrift(entries, (entry) => entry === "crates/uvo-hide/src/lib.rs");
  if (oneChanged.drifted.length !== 1 || oneChanged.drifted[0] !== "crates/uvo-hide/src/lib.rs") {
    problems.push(
      `a changed scope file was not reported by name (drifted: ${JSON.stringify(oneChanged.drifted)})`,
    );
  }

  // Arm B: no scope file changed -- must pass.
  const noneChanged = scopeDrift(entries, () => false);
  if (noneChanged.drifted.length !== 0) {
    problems.push(`an unchanged scope reported drift: ${JSON.stringify(noneChanged.drifted)}`);
  }

  // Arm C: the population floor -- every entry examined in both arms, and the fixture
  // itself large enough that the check has something to look at.
  for (const [label, result] of [["changed", oneChanged], ["unchanged", noneChanged]]) {
    if (result.checked !== entries.length) {
      problems.push(`${label} fixture examined ${result.checked} of ${entries.length} scope entries`);
    }
  }
  if (entries.length < SCOPE_FLOOR) {
    problems.push(`the self-test scope has ${entries.length} entries (floor ${SCOPE_FLOOR})`);
  }

  if (problems.length === 0) {
    console.log(
      `check-mutation-doc: PASS - self-test clean (3 fixtures: an examine_globs line unquoted, ` +
        `a changed scope file reported by name, an unchanged scope passing), each examining all ` +
        `${entries.length} scope entries`,
    );
    process.exit(0);
  }
  for (const problem of problems) console.error(`FAIL  self-test: ${problem}`);
  console.error(`check-mutation-doc: self-test failed (${problems.length} problem(s))`);
  process.exit(1);
}

// --self-test runs the fixtures above and exits; it never records or checks a run.
if (process.argv.includes("--self-test")) selfTest();

// `--from-target`: record a run that has just finished, before checking anything.
if (process.argv.includes("--from-target")) {
  const counts = {
    caught: nonEmptyLines(join(outDir, "caught.txt")).length,
    missed: nonEmptyLines(join(outDir, "missed.txt")).length,
    unviable: nonEmptyLines(join(outDir, "unviable.txt")).length,
    timeout: nonEmptyLines(join(outDir, "timeout.txt")).length,
  };
  const generated = counts.caught + counts.missed + counts.unviable + counts.timeout;
  if (generated === 0) {
    die(`no report in ${outDir} - run \`node scripts/check-mutants.mjs\` first`);
  }
  // The runtime comes from the run itself when it can: `scripts/check-mutants.mjs`
  // writes `duration.txt` beside the outcome files. `--runtime` overrides it for a
  // run made some other way (for example `cargo mutants` invoked directly), so the
  // number is still a measurement and not a guess.
  const runtimeFile = join(outDir, "duration.txt");
  const runtime =
    flagValue("--runtime") ??
    (existsSync(runtimeFile) ? readFileSync(runtimeFile, "utf8").trim() : null);
  if (!runtime) {
    die(
      "no --runtime and no duration.txt in the report directory: pass --runtime <e.g. 34m> " +
        "for a run that did not go through scripts/check-mutants.mjs",
    );
  }
  const measured = flagValue("--date") ?? new Date().toISOString().slice(0, 10);
  // The tree the run measured, so a reader can tell whether these numbers describe
  // the code in front of them. Defaults to HEAD, which is what a local recording
  // means; pass `--sha` for a run made on another commit.
  const sha =
    flagValue("--sha") ??
    run("git", ["rev-parse", "HEAD"]).stdout.trim();
  // A digest of the mutant list, so a later change that keeps the same count
  // (a rename, a replacement) is still detectable without a full run.
  //
  // It comes from the ONE definition both sides import
  // (`scripts/lib/mutant-list.mjs`), which enumerates the scope with
  // `cargo mutants --list` - the same source `scripts/check-mutant-scope.mjs`
  // compares against. An earlier revision digested `mutants.json` rows instead
  // and the two could never agree.
  const mutantsPath = join(outDir, "mutants.json");
  if (!existsSync(mutantsPath)) {
    die(`no ${mutantsPath} - it is written by the same run as the outcome files`);
  }
  const listed = listFromCargo(root);
  if (listed.error) {
    die(
      `cannot enumerate the scope for the digest: ${listed.error}. ` +
        "Run the recording where cargo-mutants is available.",
    );
  }
  const scopeDigest = summarise(listed.names).digest;
  // The out-of-workspace surfaces are a separate run (their own CI job), so a
  // `--from-target` of the workspace report carries their totals over unchanged.
  const previous = existsSync(recordPath)
    ? JSON.parse(readFileSync(recordPath, "utf8"))
    : {};
  const record = {
    measured,
    command: "node scripts/check-mutants.mjs",
    source: flagValue("--source") ?? "local run",
    sha,
    runtime,
    generated,
    ...counts,
    scopeFiles: scopeFiles().length,
    scopeDigest,
  };
  for (const key of ["surfaces", "surfacesCommand", "surfacesSource"]) {
    if (previous[key] !== undefined) record[key] = previous[key];
  }
  writeFileSync(recordPath, `${JSON.stringify(record, null, 2)}\n`);
  console.log(`check-mutation-doc: recorded ${recordPath}`);
  console.log(
    `  ${generated} generated, ${counts.caught} caught, ${counts.missed} missed, ` +
      `${counts.unviable} unviable, ${counts.timeout} timeout, ${runtime}, ${measured}`,
  );
  console.log("  now transcribe the same numbers into docs/mutation-testing.md\n");
}

const record = JSON.parse(readText(recordPath));
const doc = numbersFromDoc(readText(docPath));
const scope = scopeFiles();

const failures = [];
// Things that could NOT be checked, reported rather than passed over silently and
// never counted as failures (a shallow clone is not a defect in the record).
const notes = [];

// The record must say WHICH tree it measured, or a reader cannot tell whether the
// numbers describe the code in front of them - and it must be a commit on this
// line of work, not an unrelated one. Added 2026-12-13: the seam changed the
// scope while every document kept quoting the old run, and nothing said so.
// Whether the recorded commit resolved to a real, ancestor commit on this clone; the
// scope-drift check below needs it, and asks only where the question is answerable.
let shaResolvable = false;
let cloneShallow = false;
if (typeof record.sha !== "string" || !/^[0-9a-f]{40}$/.test(record.sha)) {
  failures.push(
    "the record carries no measured commit sha (a 40-character lowercase hex string): " +
      "re-record with `--from-target`, which writes the sha it measured",
  );
} else {
  // A SHALLOW clone cannot answer the question, and answering it anyway produces a
  // false finding: measured 2026-12-13, `actions/checkout@v5` fetches with depth 1,
  // the pack still carried the commit the record names (as a delta base) while the
  // graft cut the parent link, so `merge-base --is-ancestor` said "not an ancestor"
  // for a perfectly good record. Ask whether the clone is shallow, not whether the
  // object happens to be present.
  cloneShallow = run("git", ["rev-parse", "--is-shallow-repository"]).stdout.trim() === "true";
  if (cloneShallow) {
    notes.push(
      "this clone is shallow, so the record's commit ancestry was not checked; " +
        "fetch the full history (the CI job that runs this check uses fetch-depth 0) to have it checked",
    );
  } else if (run("git", ["cat-file", "-e", `${record.sha}^{commit}`]).status !== 0) {
    failures.push(
      `the record names a commit this repository does not contain: ${record.sha}. ` +
        "The numbers describe a tree that is not in this clone at all",
    );
  } else if (run("git", ["merge-base", "--is-ancestor", record.sha, "HEAD"]).status !== 0) {
    failures.push(
      `the record was measured on ${record.sha.slice(0, 12)}, which is not an ancestor of HEAD: ` +
        "the numbers describe a tree this one does not contain",
    );
  } else {
    shaResolvable = true;
  }
}

// The record must describe the tree its SCOPE still names. Ancestry (above) only says
// the recorded commit is on this line of work; a scope file can move in a LATER commit
// while the record keeps its old numbers. Measured 2026-12-15: `crates/uvo-hide/src/lib.rs`
// (an `examine_globs` entry) changed in `258c0ab`, a commit after the recorded `4666f34`,
// so the recorded 1142 mutants described a tree the current scope no longer matches --
// and the ancestry check alone said nothing. Runs without cargo: it asks git, not the tool.
if (shaResolvable) {
  const changedSince = (path) =>
    run("git", ["diff", "--name-only", `${record.sha}..HEAD`, "--", path]).stdout.trim().length > 0;
  const drift = scopeDrift(scope.map(scopePath), changedSince);
  if (drift.drifted.length > 0) {
    failures.push(
      `${drift.drifted.length} scope file(s) changed between the recorded sha ` +
        `${record.sha.slice(0, 12)} and HEAD: ${drift.drifted.join(", ")}. ` +
        "The record's numbers describe a different tree than the scope they claim - " +
        "re-record: node scripts/check-mutation-doc.mjs --from-target --runtime <m> --source '<where>'",
    );
  }
} else if (!cloneShallow) {
  notes.push(
    "the record's scope drift was not checked because its measured commit did not resolve on this clone",
  );
}

const same = (what, actual, expected) => {
  if (actual !== expected) {
    failures.push(`${what}: the document says ${actual}, the recorded run says ${expected}`);
  }
};

// The document states the numbers three times; all three must match the record.
same("the wrapper summary block's `generated`", doc.summary.generated, record.generated);
same("the wrapper summary block's `caught`", doc.summary.caught, record.caught);
same("the wrapper summary block's `missed`", doc.summary.missed, record.missed);
same("the wrapper summary block's `unviable`", doc.summary.unviable, record.unviable);
same("the wrapper summary block's `timeout`", doc.summary.timeout, record.timeout);
same("the `N mutants tested` line's count", doc.headline.generated, record.generated);
same("the `N mutants tested` line's caught", doc.headline.caught, record.caught);
same("the `N mutants tested` line's unviable", doc.headline.unviable, record.unviable);
same('the per-slice "all" row generated', doc.allRow.generated, record.generated);
same('the per-slice "all" row caught', doc.allRow.caught, record.caught);
same('the per-slice "all" row unviable', doc.allRow.unviable, record.unviable);
same('the per-slice "all" row missed', doc.allRow.missed, record.missed);
same("the date of the measured result", doc.measured, record.measured);
if (record.runtime) {
  same("the runtime of the measured result", doc.headline.runtime, record.runtime);
}

// The record itself has to be a coherent, green result.
const total = record.caught + record.missed + record.unviable + record.timeout;
if (total !== record.generated) {
  failures.push(
    `the record's arithmetic does not hold: ${record.caught} + ${record.missed} + ` +
      `${record.unviable} + ${record.timeout} = ${total}, not ${record.generated}`,
  );
}
if (record.missed !== 0) {
  failures.push(`the record has ${record.missed} surviving mutant(s) - that is not a green gate`);
}

// The size of the scope is stated in the document and fixed by the config.
if (record.scopeFiles !== scope.length) {
  failures.push(
    `the record covers ${record.scopeFiles} file(s) but .cargo/mutants.toml lists ` +
      `${scope.length} - re-run the gate and record it`,
  );
}
for (const claim of doc.scopeClaims) {
  if (claim !== scope.length) {
    failures.push(
      `the document says the scope is ${claim} file(s) but .cargo/mutants.toml lists ${scope.length}`,
    );
  }
}

// When a report is on disk (a local run just happened), it must be the one the
// record and the document describe: this is what catches a stale document after
// the covered code changed.
const local = {
  caught: nonEmptyLines(join(outDir, "caught.txt")).length,
  missed: nonEmptyLines(join(outDir, "missed.txt")).length,
  unviable: nonEmptyLines(join(outDir, "unviable.txt")).length,
  timeout: nonEmptyLines(join(outDir, "timeout.txt")).length,
};
const localGenerated = local.caught + local.missed + local.unviable + local.timeout;
if (localGenerated > 0 && localGenerated < record.generated) {
  // A filtered run (`-F apps/uvo-cli`) or one that was interrupted leaves a
  // partial report in the same directory. Comparing it against a full run would
  // report a difference that is not drift, so only an equal-or-larger report --
  // code that grew while the document stayed put -- is compared below.
  console.log(
    `note: target/mutants.out holds ${localGenerated} generated mutant(s), fewer than the ` +
      `recorded ${record.generated}: a filtered or interrupted run. Skipping the local ` +
      "comparison.",
  );
} else if (localGenerated > 0) {
  for (const key of ["caught", "missed", "unviable", "timeout"]) {
    if (local[key] !== record[key]) {
      failures.push(
        `the report in target/mutants.out has ${local[key]} ${key}, the record has ` +
          `${record[key]} - the document describes an older run`,
      );
    }
  }
  if (localGenerated !== record.generated) {
    failures.push(
      `the report in target/mutants.out has ${localGenerated} generated, the record has ` +
        `${record.generated}`,
    );
  }
}

// The same totals are stated in prose in three other documents. Two of them are
// hand-maintained copies (`site/README.md` maps the site page to
// `../docs/limitations.md` as a manual copy, updated in the same commit by
// convention), so nothing stops a number from going stale in one and not the
// other - which is exactly what happened: the workspace totals read 643/573/70
// for a while after the scope grew to 669/598/71. Each statement is checked
// against the record, and a statement that has moved or been reworded is itself
// reported, so a renamed sentence cannot silently stop being checked.
const asNumber = (value) => Number(value);
const fieldOf = (path) => path.split(".").reduce((acc, key) => (acc == null ? acc : acc[key]), record);

const PROSE_CHECKS = [
  // The limitations page, in the repository and in its site copy.
  ...["docs/limitations.md", "site/src/content/docs/limitations.mdx"].flatMap((file) => [
    {
      file,
      what: "the workspace totals",
      re: /no survivors out of (\d+) mutants generated across the (\d+) workspace files/,
      fields: ["generated", "scopeFiles"],
    },
    {
      file,
      what: "the caught/unviable split",
      re: /\((\d+) caught, (\d+) unviable/,
      fields: ["caught", "unviable"],
    },
    {
      file,
      what: "the surface totals",
      re: /`benchmarks` \((\d+)\), `sdk\/wasm` \((\d+)\) and `fuzz` \((\d+)\)/,
      fields: ["surfaces.benchmarks", "surfaces.sdk/wasm", "surfaces.fuzz"],
    },
  ]),
  {
    file: "docs/README.md",
    what: "the mutation summary",
    re: /\((\d+) mutants, (\d+) caught, (\d+) unviable, (\d+) surviving\)/,
    fields: ["generated", "caught", "unviable", "missed"],
  },
];

for (const entry of PROSE_CHECKS) {
  const path = join(root, entry.file);
  if (!existsSync(path)) {
    failures.push(`${entry.file} is missing - the numbers it carries are no longer checked`);
    continue;
  }
  const match = entry.re.exec(readFileSync(path, "utf8"));
  if (!match) {
    failures.push(
      `${entry.file} no longer states ${entry.what} in the expected form - re-point this check ` +
        "at the new wording rather than deleting it",
    );
    continue;
  }
  entry.fields.forEach((field, index) => {
    const actual = asNumber(match[index + 1]);
    const expected = fieldOf(field);
    if (expected === undefined) {
      failures.push(`${entry.file} states ${field}, which the record does not carry`);
    } else if (actual !== expected) {
      failures.push(`${entry.file} says ${entry.what} is ${actual}, the recorded run says ${expected}`);
    }
  });
}

if (failures.length > 0) {
  console.error("check-mutation-doc: FAIL - the document and the recorded run disagree:");
  for (const failure of failures) console.error(`  ${failure}`);
  for (const note of notes) console.error(`  note: ${note}`);
  console.error(
    "\n  The fix is to re-run the gate, record it with `--from-target`, and transcribe the " +
      "numbers into docs/mutation-testing.md.",
  );
  process.exit(1);
}

for (const note of notes) console.log(`note: ${note}`);
const driftLine = shaResolvable
  ? `, and no scope file changed since ${record.sha.slice(0, 12)}`
  : "";
console.log(
  `check-mutation-doc: PASS - docs/mutation-testing.md quotes the recorded run ` +
    `(${record.generated} generated, ${record.caught} caught, ${record.missed} missed, ` +
    `${record.unviable} unviable, ${record.runtime}, ${record.measured}) over ${scope.length} files` +
    `${driftLine}, and the ${PROSE_CHECKS.length} prose statements of those totals agree with it.`,
);
process.exit(0);
