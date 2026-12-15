#!/usr/bin/env node
// UVO mutant-scope guard — the record's numbers must describe the scope as it is
// today, and finding that out must not cost half an hour.
//
// `docs/mutation-latest.json` records a run: how many mutants were generated over
// the files in `.cargo/mutants.toml`, and (when the recording tool wrote it) a
// digest of the mutant list itself. Nothing in the repository noticed when the
// list changed underneath that record. Measured 2026-12-13: the signer seam added
// three functions to `crates/uvo-hide/src/lib.rs`, so the scope went from 1139
// mutants to 1142 and every document quoting 1139 became a description of a
// scope that no longer exists — while `scripts/check-mutation-doc.mjs` stayed
// green, because it compares documents against the record, not the record
// against the code.
//
// This guard closes that gap cheaply. `cargo mutants --list` enumerates the
// mutants the current scope would produce WITHOUT building anything (seconds, not
// the minutes-to-hours of a real run), so the drift is detectable on every push.
//
//   node scripts/check-mutant-scope.mjs
//   node scripts/check-mutant-scope.mjs --record docs/mutation-latest.json
//   node scripts/check-mutant-scope.mjs --list-file target/mutants.out/mutants.json
//   node scripts/check-mutant-scope.mjs --self-test
//
// What it does NOT check, stated rather than implied: whether any mutant
// survives. That needs the real run (`node scripts/check-mutants.mjs`); this only
// says whether the recorded numbers still describe the code.
//
// Exit codes:
//   0  the scope matches the record (count, and the digest when the record has one)
//   1  the scope drifted from the record
//   2  the record or the mutant list could not be read / produced
import { existsSync, readFileSync, readdirSync, writeFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
// The list is defined once, in scripts/lib/mutant-list.mjs, and imported here and
// by `check-mutation-doc.mjs --from-target`: the two must agree on it exactly, and
// a "kept in sync by hand" comment already failed once.
import { listFromCargo, listFromFile, scopeProblems, summarise } from "./lib/mutant-list.mjs";

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");

const { values } = parseArgs({
  options: {
    record: { type: "string", default: join(repoRoot, "docs", "mutation-latest.json") },
    "list-file": { type: "string" },
    json: { type: "boolean", default: false },
    help: { type: "boolean", default: false },
    "self-test": { type: "boolean", default: false },
  },
});

if (values.help) {
  console.log(`Usage: node scripts/check-mutant-scope.mjs [options]

  --record <path>     the machine-readable record (default docs/mutation-latest.json)
  --list-file <path>  use this mutant list instead of running cargo mutants --list
                      (a mutants.json array, or a text file with one mutant per line)
  --json              print the comparison as JSON
  --self-test         run the guard against its own fixtures, and prove it fires
`);
  process.exit(0);
}

function compare(recordPath, listFile) {
  if (!existsSync(recordPath)) return { error: `cannot read the record at ${recordPath}` };
  const record = JSON.parse(readFileSync(recordPath, "utf8"));

  let names;
  if (listFile) {
    if (!existsSync(listFile)) return { error: `cannot read the mutant list at ${listFile}` };
    names = listFromFile(listFile);
  } else {
    const fromCargo = listFromCargo(repoRoot);
    if (fromCargo.error) return { error: fromCargo.error, stderr: fromCargo.stderr };
    names = fromCargo.names;
  }

  const current = summarise(names);
  const findings = [];
  if (current.count !== record.generated) {
    findings.push(
      `the scope generates ${current.count} mutant(s) now; the record says ${record.generated}`,
    );
  }
  if (typeof record.scopeDigest === "string" && record.scopeDigest !== current.digest) {
    findings.push(
      `the mutant list changed even though the count agrees (record digest ${record.scopeDigest.slice(0, 12)}..., now ${current.digest.slice(0, 12)}...)`,
    );
  }
  return { record, current, findings, digestChecked: typeof record.scopeDigest === "string" };
}

// The scope's OWN content, as opposed to the numbers derived from it: every crate
// under `crates/` must be named or explicitly gapped, and no glob may point at a
// runner binary or a test. `scopeProblems` is pure; this only feeds it the text
// and the directory listing. Returns `[]` (with a finding) when the config cannot
// be read, so a missing config is reported rather than silently skipped.
function configFindings() {
  const configPath = join(repoRoot, ".cargo", "mutants.toml");
  if (!existsSync(configPath)) return [`cannot read the scope config at ${configPath}`];
  const cratesDir = join(repoRoot, "crates");
  const crateDirs = existsSync(cratesDir)
    ? readdirSync(cratesDir, { withFileTypes: true })
        .filter((entry) => entry.isDirectory() && existsSync(join(cratesDir, entry.name, "Cargo.toml")))
        .map((entry) => `crates/${entry.name}`)
    : [];
  return scopeProblems(readFileSync(configPath, "utf8"), crateDirs);
}

function selfTest() {
  const problems = [];
  const dir = mkdtempSync(join(tmpdir(), "uvo-mutant-scope-"));
  try {
    const names = ["a", "b", "c"];
    const digest = summarise(names).digest;

    // A record that agrees, WITH a digest: must pass and must have checked it.
    const good = join(dir, "good.json");
    writeFileSync(good, JSON.stringify({ generated: 3, scopeDigest: digest }));
    const listFile = join(dir, "list.txt");
    writeFileSync(listFile, names.join("\n"));
    const okRun = compare(good, listFile);
    if (okRun.findings?.length !== 0) problems.push(`an agreeing record reported a finding: ${okRun.findings?.[0]}`);
    if (okRun.digestChecked !== true) problems.push("the digest in the record was not checked");

    // A record whose count is behind: must fire (this is the 1139-vs-1142 class).
    const stale = join(dir, "stale.json");
    writeFileSync(stale, JSON.stringify({ generated: 2, scopeDigest: digest }));
    const staleRun = compare(stale, listFile);
    if (!(staleRun.findings ?? []).some((finding) => finding.includes("generates 3 mutant(s) now"))) {
      problems.push("a record whose count is behind did not fire");
    }

    // Same count, different list: only the digest can catch it.
    const renamed = join(dir, "renamed.json");
    writeFileSync(renamed, JSON.stringify({ generated: 3, scopeDigest: "0".repeat(64) }));
    const renamedRun = compare(renamed, listFile);
    if (!(renamedRun.findings ?? []).some((finding) => finding.includes("count agrees"))) {
      problems.push("a same-size but different mutant list was not caught by the digest");
    }

    // A record with no digest: count only, and it must say so by not claiming to check it.
    const noDigest = join(dir, "no-digest.json");
    writeFileSync(noDigest, JSON.stringify({ generated: 3 }));
    const noDigestRun = compare(noDigest, listFile);
    if (noDigestRun.findings?.length !== 0) problems.push("a count-only record with the right count fired");
    if (noDigestRun.digestChecked !== false) problems.push("a count-only record claimed to check a digest");

    // --- the scope config itself: the crates it names, and what it must not ---
    const scopeOf = (globs, gapLines = []) =>
      ["examine_globs = [", ...globs.map((glob) => `  "${glob}",`), "]", ...gapLines].join("\n");
    const twoCrates = ["crates/uvo-format", "crates/uvo-net"];

    if (scopeProblems(scopeOf(["crates/uvo-format/src/lib.rs", "crates/uvo-net/src/lib.rs"]), twoCrates).length !== 0) {
      problems.push("a scope naming every crate reported a finding");
    }
    if (
      !scopeProblems(scopeOf(["crates/uvo-format/src/lib.rs"]), twoCrates).some((finding) =>
        finding.includes("does not name crates/uvo-net"),
      )
    ) {
      problems.push("a crate missing from the scope was not reported");
    }
    // An omission is allowed when it is STATED - that is the whole point.
    if (
      scopeProblems(scopeOf(["crates/uvo-format/src/lib.rs"], ["# scope-gap: crates/uvo-net - not built yet"]), twoCrates)
        .length !== 0
    ) {
      problems.push("a documented scope-gap was reported as a problem");
    }
    if (
      !scopeProblems(scopeOf(["crates/uvo-format/src/lib.rs", "crates/uvo-net/src/bin/runner.rs"]), twoCrates).some(
        (finding) => finding.includes("runner binary or a test is the oracle"),
      )
    ) {
      problems.push("a runner binary named by the scope was not reported");
    }
    if (!scopeProblems(scopeOf(["crates/uvo-format/src/lib.rs", "crates/uvo-net/tests/ordering.rs"]), twoCrates).some(
      (finding) => finding.includes("runner binary or a test is the oracle"),
    )) {
      problems.push("a test named by the scope was not reported");
    }

    if (problems.length === 0) {
      console.log(
        "check-mutant-scope: PASS - self-test clean (9 fixtures: agreement, a count behind, a same-size rename, a count-only record, and 5 for the scope config's own content)",
      );
      process.exit(0);
    }
    for (const problem of problems) console.error(`FAIL  self-test: ${problem}`);
    console.error(`check-mutant-scope: self-test failed (${problems.length} problem(s))`);
    process.exit(1);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

if (values["self-test"]) selfTest();

const outcome = compare(values.record, values["list-file"]);
if (outcome.error) {
  if (values.json) console.log(JSON.stringify({ error: outcome.error, stderr: outcome.stderr }, null, 2));
  else {
    console.error(`check-mutant-scope: ${outcome.error}`);
    for (const line of outcome.stderr ?? []) console.error(`  ${line}`);
  }
  process.exit(2);
}
if (!outcome.error) outcome.findings.push(...configFindings());

if (values.json) {
  console.log(
    JSON.stringify(
      {
        record: outcome.record.generated,
        current: outcome.current.count,
        digestChecked: outcome.digestChecked,
        findings: outcome.findings,
      },
      null,
      2,
    ),
  );
}

if (outcome.findings.length === 0) {
  console.log(
    `check-mutant-scope: PASS - the scope generates ${outcome.current.count} mutant(s), as the record says` +
      (outcome.digestChecked ? " (digest checked too)" : " (the record carries no digest, so the count is all that was checked)"),
  );
  process.exit(0);
}

for (const finding of outcome.findings) console.error(`FAIL  ${finding}`);
console.error(
  "check-mutant-scope: the recorded numbers no longer describe the scope. Re-run " +
    "`node scripts/check-mutants.mjs`, then record it with " +
    "`node scripts/check-mutation-doc.mjs --from-target` and transcribe the numbers.",
);
process.exit(1);
