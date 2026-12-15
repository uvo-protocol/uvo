// The mutant list, defined once for the two scripts that must agree on it.
//
// Why a shared module: `scripts/check-mutant-scope.mjs` compares the scope with
// the recorded digest, and `scripts/check-mutation-doc.mjs --from-target` writes
// that digest. They were written to use different sources - the scope guard read
// `cargo mutants --list` output, the recorder digested `mutants.json` rows - and
// a comment saying "kept in sync by hand" was not enough: the two digests could
// never match, and the scope guard reported a change on the very first run. One
// definition, imported by both, removes the class.
//
// The canonical source is `cargo mutants --list`: the same enumeration the gate
// itself uses, printed as one line per mutant. A report file can be digested too
// (for a run whose list was captured elsewhere), but the list is what both sides
// compare.
import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";

/** The mutant names from a list file: a JSON array, or one per line. */
export function listFromFile(path) {
  const text = readFileSync(path, "utf8");
  if (text.trimStart().startsWith("[")) {
    const raw = JSON.parse(text);
    // `cargo mutants` writes `mutants.json` as an array of per-scenario objects;
    // the mutant's own description is the `scenario` field ("Baseline" for the
    // unmutated baseline). Preferring `name`/`summary` here was the bug: neither
    // identifies a mutant, so the digest described a multiset of outcomes.
    return raw.map((row) =>
      typeof row === "string"
        ? row
        : (row.name ?? row.scenario ?? row.summary ?? JSON.stringify(row)),
    );
  }
  return text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);
}

/**
 * The mutant names the current scope would produce, from `cargo mutants --list`.
 * Returns `{ names }` or `{ error, stderr }`; it never throws, so a caller can
 * report a missing tool as a setup problem rather than as drift.
 */
export function listFromCargo(cwd, args = ["mutants", "--workspace", "--list"]) {
  const run = spawnSync("cargo", args, { cwd, encoding: "utf8", shell: false });
  if (run.error || run.status !== 0) {
    return {
      error: `cargo ${args.join(" ")} exited ${run.status ?? "?"}${run.error ? `: ${run.error.message}` : ""}`,
      stderr: (run.stderr ?? "").trim().split(/\r?\n/).slice(-3),
    };
  }
  return {
    names: (run.stdout ?? "")
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter((line) => line.length > 0),
  };
}

/** Sorted names -> a count and a digest, so a rename cannot pass as "same size". */
export function summarise(names) {
  const sorted = [...names].sort();
  return {
    count: sorted.length,
    digest: createHash("sha256").update(sorted.join("\n")).digest("hex"),
  };
}

/** Convenience for a caller that only has a path or nothing at all. */
export function summariseFromFile(path) {
  return summarise(listFromFile(path));
}

/**
 * The findings in the scope CONFIG itself, given the crate directories the
 * repository holds. Pure, so the self-test drives it with fixtures.
 *
 * The class this closes was measured on 2026-12-15: two crates had just been
 * added to `crates/`, and `.cargo/mutants.toml` did not name either of them.
 * Nothing said so - the count still matched the record, because both sides had
 * agreed to leave them out - and the repository's own sentence "mutation testing
 * covers the workspace at 100 %" was read by anyone as covering the new code.
 * An omission is defensible; a SILENT omission is not, so the config must either
 * name the crate or carry a `scope-gap: crates/<name> - <reason>` line for it.
 *
 * The second check is the other half of the same rule: no glob may point into
 * `src/bin/` or `tests/`. A test is the oracle a mutant has to satisfy, and the
 * runner binaries build the fixtures the tests read; mutating either produces
 * survivors by construction. Measured on `crates/uvo-transport`: 264 mutants with
 * its vector runner included, 240 without it - the 24 in the runner were all
 * survivors, and killing them would have meant testing the test harness.
 *
 * @param {string} configText the text of `.cargo/mutants.toml`
 * @param {string[]} crateDirs repository-relative crate directories, e.g. `crates/uvo-format`
 * @returns {string[]} one finding per problem, in a stable order
 */
export function scopeProblems(configText, crateDirs) {
  const findings = [];
  const block = /examine_globs\s*=\s*\[([\s\S]*?)\]/.exec(configText);
  if (block === null) {
    return ["the scope config carries no `examine_globs` block"];
  }
  const globs = [...block[1].matchAll(/"([^"]+)"/g)].map((match) => match[1]);
  if (globs.length === 0) {
    return ["the scope config's `examine_globs` is empty"];
  }

  for (const glob of globs) {
    if (/(^|\/)(src\/bin|tests)\//.test(glob)) {
      findings.push(
        `the scope names ${glob}: a runner binary or a test is the oracle, not a rule, so its mutants cannot be killed`,
      );
    }
  }

  const declared = new Map(
    [...configText.matchAll(/^\s*#\s*scope-gap:\s*(crates\/[\w-]+)\s*-\s*(\S.+)$/gm)].map(
      (match) => [match[1], match[2].trim()],
    ),
  );
  for (const crate of [...crateDirs].sort()) {
    if (globs.some((glob) => glob.startsWith(`${crate}/`))) continue;
    if (declared.has(crate)) continue;
    findings.push(
      `the scope does not name ${crate}, and no \`# scope-gap: ${crate} - <reason>\` line says why`,
    );
  }
  for (const [crate, reason] of declared) {
    if (reason.length === 0) findings.push(`the scope-gap line for ${crate} gives no reason`);
  }
  return findings;
}

export { existsSync };
