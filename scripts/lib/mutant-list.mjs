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

export { existsSync };
