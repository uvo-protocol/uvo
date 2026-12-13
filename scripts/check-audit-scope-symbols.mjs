#!/usr/bin/env node
// UVO audit-scope gate — every path and every symbol named in
// `docs/audit-scope.md` must still exist in the tree.
//
// Why a gate: that document is what an auditor prices and executes. It names six
// in-scope components by path and a longer list of properties by symbol
// (`HybridVerifier::verify`, `StorageError::SecondWriter`, `MAX_BYTES`, …). A
// rename or a deleted file turns the scope into a scope for code that does not
// exist, and nothing else in the repository would notice: the text is prose, so
// no compiler and no test reads it. This turns that silence into a non-zero exit.
//
// What it checks, in two halves:
//
//   paths    every backticked token that looks like a repository path must exist
//            on disk. A token is a path when it carries a `/` or one of the
//            extensions below and contains no scheme.
//   symbols  every backticked token that looks like a symbol resolves. A token
//            is a symbol when it is `Type::member` / `snake_case` / `UPPER_CASE`
//            — that is, it contains `::` or `_` and no other punctuation. A
//            symbol resolves when either its whole text appears in the sources,
//            or its last segment is *defined* there (`fn`, `const`, `struct`,
//            `enum`, `trait`, `static`, `type`, `impl`).
//
// Documented limits, because they are limits and not oversights:
//
//   - It is a source-level rule. It reads text; it does not type-check, so a
//     symbol defined in a comment or a doc string counts as resolved.
//   - Prose words that happen to contain an underscore (`_R_3_`-style asides,
//     `snake_case` itself) are symbols by the rule above. They are resolved like
//     any other: if a word takes this shape and appears nowhere in the sources,
//     the gate fails and the sentence is the thing to fix.
//   - Absolute paths and URLs are skipped: the document names `ml-dsa` and the
//     EU Publications Office, and neither is in this repository.
//
//   node scripts/check-audit-scope-symbols.mjs
//   node scripts/check-audit-scope-symbols.mjs --doc docs/audit-scope.md
//   node scripts/check-audit-scope-symbols.mjs --self-test
//
// It needs no network and no install step.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const repoRoot = dirname(dirname(fileURLToPath(import.meta.url)));

const { values } = parseArgs({
  options: {
    doc: { type: "string", default: join(repoRoot, "docs", "audit-scope.md") },
    help: { type: "boolean", default: false },
    list: { type: "boolean", default: false },
    "self-test": { type: "boolean", default: false },
  },
});

if (values.help) {
  console.log(`Usage: node scripts/check-audit-scope-symbols.mjs [options]

  --doc <path>   the audit scope document (default docs/audit-scope.md)
  --list         print the tokens it checks, then exit
  --self-test    run the checker's own fixtures and the population floor
`);
  process.exit(0);
}

// ---------------------------------------------------------------------------
// The document, and the tokens in it
// ---------------------------------------------------------------------------

/** Extensions that make a backticked token a path rather than prose. */
const PATH_EXTENSIONS = [".rs", ".md", ".mdx", ".json", ".jsonl", ".toml", ".mjs", ".tla", ".cfg", ".txt", ".yml", ".yaml"];

const PATH_SHAPE = /^[A-Za-z0-9_.-]+(\/[A-Za-z0-9_.-]+)*$/;
const SYMBOL_SHAPE = /^[A-Za-z_][A-Za-z0-9_]*(::[A-Za-z_][A-Za-z0-9_]*)*$/;

function isPathToken(token) {
  if (!PATH_SHAPE.test(token)) return false;
  if (/:\/\//.test(token)) return false;
  if (token.startsWith("/") || token.startsWith(".")) return false;
  return PATH_EXTENSIONS.some((extension) => token.endsWith(extension));
}

function isSymbolToken(token) {
  if (!SYMBOL_SHAPE.test(token)) return false;
  if (token.length < 4) return false;
  return token.includes("_") || token.includes("::");
}

/** Every backticked span in the document, in order, deduplicated. */
function backticked(text) {
  const found = new Set();
  for (const match of text.matchAll(/`([^`\n]+)`/g)) found.add(match[1].trim());
  return [...found];
}

// ---------------------------------------------------------------------------
// The source corpus the symbols resolve against
// ---------------------------------------------------------------------------

/** The definition keywords that make a bare name a *defined* name. */
const DEFINITION_KEYWORDS = ["fn", "const", "struct", "enum", "trait", "static", "type", "impl", "mod"];

const SKIP_DIRECTORIES = new Set(["target", "node_modules", ".git", "dist", ".astro"]);

function collectRustSources(root) {
  const files = [];
  const walk = (directory) => {
    let entries;
    try {
      entries = readdirSync(directory, { withFileTypes: true });
    } catch {
      return;
    }
    for (const entry of entries) {
      if (entry.isDirectory()) {
        if (SKIP_DIRECTORIES.has(entry.name)) continue;
        walk(join(directory, entry.name));
      } else if (entry.isFile() && entry.name.endsWith(".rs")) {
        files.push(join(directory, entry.name));
      }
    }
  };
  for (const top of ["crates", "apps"]) {
    const directory = join(root, top);
    if (existsSync(directory)) walk(directory);
  }
  return files;
}

function readCorpus(root) {
  const files = collectRustSources(root).map((file) => ({
    file: relative(root, file).split(sep).join("/"),
    text: readFileSync(file, "utf8"),
  }));
  return {
    files,
    joined: files.map((entry) => entry.text).join("\n"),
  };
}

/** True when `name` appears as a defined name: `fn name`, `const name`, … */
function isDefined(corpus, name) {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const pattern = new RegExp(`\\b(?:${DEFINITION_KEYWORDS.join("|")})\\s+${escaped}\\b`);
  return corpus.files.some((entry) => pattern.test(entry.text));
}

/** True when `name` appears as a whole word anywhere in the sources. */
function appearsVerbatim(corpus, name) {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const pattern = new RegExp(`\\b${escaped}\\b`);
  return pattern.test(corpus.joined);
}

// ---------------------------------------------------------------------------
// The check
// ---------------------------------------------------------------------------

/**
 * Pure: given the document's text and a root, return the findings and how many
 * tokens were checked. Kept free of I/O beyond `root` so the self-test can drive
 * it with fixtures.
 */
export function check(docText, root) {
  const findings = [];
  const corpus = readCorpus(root);
  const tokens = backticked(docText);

  const paths = tokens.filter(isPathToken);
  for (const path of paths) {
    if (!existsSync(join(root, path.split("/").join(sep)))) {
      findings.push(`path ${path} is named in the scope and does not exist`);
    }
  }

  const symbols = tokens.filter(isSymbolToken);
  for (const symbol of symbols) {
    const last = symbol.split("::").at(-1);
    if (appearsVerbatim(corpus, symbol)) continue;
    if (isDefined(corpus, last)) continue;
    findings.push(`symbol ${symbol} is named in the scope and resolves nowhere in crates/ or apps/`);
  }

  return { findings, checked: { paths: paths.length, symbols: symbols.length, sources: corpus.files.length } };
}

// ---------------------------------------------------------------------------
// Self-test: the checker fails when it should, and is not vacuously empty
// ---------------------------------------------------------------------------

function selfTest() {
  const problems = [];
  const doc = readFileSync(values.doc, "utf8");

  // Arm A: the real document must be clean, and the population must be real.
  const real = check(doc, repoRoot);
  const PATH_FLOOR = 10;
  const SYMBOL_FLOOR = 15;
  if (real.findings.length !== 0) {
    problems.push(`the real document reports ${real.findings.length} finding(s): ${real.findings[0]}`);
  }
  if (real.checked.paths < PATH_FLOOR) {
    problems.push(`only ${real.checked.paths} path token(s) found (floor ${PATH_FLOOR}) - the rule may have gone deaf`);
  }
  if (real.checked.symbols < SYMBOL_FLOOR) {
    problems.push(`only ${real.checked.symbols} symbol token(s) found (floor ${SYMBOL_FLOOR}) - the rule may have gone deaf`);
  }
  if (real.checked.sources < 30) {
    problems.push(`only ${real.checked.sources} source file(s) read - the corpus walk is wrong`);
  }

  // Arm B: a missing path must fail.
  const badPath = check("In scope: `crates/uvo-hide/src/nonexistent-file.rs`.", repoRoot);
  if (!badPath.findings.some((finding) => finding.startsWith("path "))) {
    problems.push("a nonexistent path did not fail");
  }

  // Arm C: an unresolvable symbol must fail, and a resolvable one must not.
  const badSymbol = check("The property is `TotallyInventedType::nowhere_to_be_found`.", repoRoot);
  if (!badSymbol.findings.some((finding) => finding.startsWith("symbol "))) {
    problems.push("an unresolvable symbol did not fail");
  }
  const goodSymbol = check("The property is `StorageError::SecondWriter`.", repoRoot);
  if (goodSymbol.findings.length !== 0) {
    problems.push(`a resolvable symbol failed: ${goodSymbol.findings[0]}`);
  }

  // Arm D: the two token rules must discriminate.
  const shape = check("A path is `docs/limitations.md`; a symbol is `MAX_BYTES`; prose is `hello world`.", repoRoot);
  if (shape.checked.paths !== 1) problems.push(`path rule matched ${shape.checked.paths} tokens, expected 1`);
  if (shape.checked.symbols !== 1) problems.push(`symbol rule matched ${shape.checked.symbols} tokens, expected 1`);

  if (problems.length === 0) {
    console.log(
      `check-audit-scope-symbols: PASS - self-test clean, ${real.checked.paths} path(s) and ${real.checked.symbols} symbol(s) checked against ${real.checked.sources} source file(s)`,
    );
    process.exit(0);
  }
  for (const problem of problems) console.error(`FAIL  self-test: ${problem}`);
  console.error(`check-audit-scope-symbols: self-test failed (${problems.length} problem(s))`);
  process.exit(1);
}

// ---------------------------------------------------------------------------
if (values.list) {
  const tokens = backticked(readFileSync(values.doc, "utf8"));
  const paths = tokens.filter(isPathToken);
  const symbols = tokens.filter(isSymbolToken);
  console.log(`paths (${paths.length})`);
  for (const path of paths) console.log(`  ${path}`);
  console.log(`symbols (${symbols.length})`);
  for (const symbol of symbols) console.log(`  ${symbol}`);
  process.exit(0);
}

// ---------------------------------------------------------------------------
if (values["self-test"]) selfTest();

const docText = readFileSync(values.doc, "utf8");
const { findings, checked } = check(docText, repoRoot);

if (findings.length === 0) {
  console.log(
    `check-audit-scope-symbols: PASS - ${checked.paths} path(s) and ${checked.symbols} symbol(s) in docs/audit-scope.md exist (${checked.sources} source file(s) read)`,
  );
  process.exit(0);
}
for (const finding of findings) console.error(`FAIL  ${finding}`);
console.error(`check-audit-scope-symbols: ${findings.length} stale reference(s) in the audit scope`);
process.exit(1);
