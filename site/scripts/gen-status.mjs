#!/usr/bin/env node
// Generate two UVO documentation pages from the repository's own sources, so
// the published tables cannot drift from what the repository actually says.
//
//   site/src/content/docs/invariants-status.mdx    <- docs/invariants-status.md
//   site/src/content/docs/conformance-results.mdx  <- conformance/harness/run.mjs --json
//
// Determinism: the same inputs produce byte-identical output. There is no
// clock and no random source, every collection iterated is sorted, and every
// page is pure ASCII with LF line endings. A page that changed on every run
// could not be diffed, so nobody would trust it.
//
// Fail-closed: a missing source, or a table row that cannot be parsed, is a
// hard error (exit 1) rather than a silently empty page. If the differential
// harness produces no verdict, the conformance page SAYS SO instead of implying
// success, and the generator still exits 1.
//
// Usage:
//   node site/scripts/gen-status.mjs        (or: pnpm gen-status, run from site/)
//
// Environment overrides (used by the negative test):
//   UVO_INVARIANTS_SOURCE  path to docs/invariants-status.md
//   UVO_HARNESS            path to conformance/harness/run.mjs
//   UVO_OUT_DIR            output directory (default site/src/content/docs)
//   UVO_CLI_BIN            honoured by the harness: a prebuilt `uvo` binary,
//                          avoiding a Rust recompile

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, '..', '..');

const invariantsSource = process.env.UVO_INVARIANTS_SOURCE
  ? resolve(process.env.UVO_INVARIANTS_SOURCE)
  : join(repoRoot, 'docs', 'invariants-status.md');
const harness = process.env.UVO_HARNESS
  ? resolve(process.env.UVO_HARNESS)
  : join(repoRoot, 'conformance', 'harness', 'run.mjs');
const outDir = process.env.UVO_OUT_DIR
  ? resolve(process.env.UVO_OUT_DIR)
  : join(repoRoot, 'site', 'src', 'content', 'docs');

function fail(message) {
  process.stderr.write(`gen-status: ${message}\n`);
  process.exit(1);
}

// --- ASCII / LF invariant --------------------------------------------------
// The published pages are ASCII with LF endings. The source markdown is not
// pure ASCII (it uses an em dash and two mathematical symbols), so transliterate
// a fixed set and refuse anything else rather than emit a byte the site cannot
// guarantee.
const ASCII_MAP = new Map([
  ['\u2014', '--'],  // em dash
  ['\u2013', '-'],   // en dash
  ['\u2018', "'"],   // left single quotation mark
  ['\u2019', "'"],   // right single quotation mark
  ['\u201c', '"'],   // left double quotation mark
  ['\u201d', '"'],   // right double quotation mark
  ['\u2026', '...'], // horizontal ellipsis
  ['\u21d2', '=>'],  // rightwards double arrow
  ['\u2264', '<='],  // less-than or equal to
  ['\u2265', '>='],  // greater-than or equal to
  ['\u03a3', 'Sum'], // Greek capital letter sigma
  ['\u00d7', 'x'],   // multiplication sign
  ['\u00a0', ' '],   // no-break space
]);

function toAscii(text) {
  let out = text;
  for (const [from, to] of ASCII_MAP) out = out.split(from).join(to);
  const bad = out.match(/[^\x09\x0a\x20-\x7e]/);
  if (bad) {
    const code = bad[0].codePointAt(0).toString(16).toUpperCase();
    fail(`character U+${code} has no ASCII mapping; add one to ASCII_MAP`);
  }
  return out;
}

// Make a value safe to drop into an MDX table cell: no cell-breaking pipes, no
// MDX-significant braces or angle brackets, no backticks, no control or
// non-ASCII bytes, single-spaced.
function mdxInline(value) {
  return String(value)
    .replace(/\|/g, '\\|')
    .replace(/[{}]/g, (c) => (c === '{' ? '(' : ')'))
    .replace(/[<>]/g, (c) => (c === '<' ? '[' : ']'))
    .replace(/`/g, "'")
    .replace(/[^\x20-\x7e]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

// A value from the trusted source table: keep its inline-code backticks and
// punctuation, collapse whitespace and newlines, and escape only the pipe that
// would otherwise split the markdown cell. Non-ASCII is transliterated later,
// page-wide, by `toAscii`.
function mdxCell(value) {
  return String(value)
    .replace(/\r\n?/g, ' ')
    .replace(/\n/g, ' ')
    .replace(/\|/g, '\\|')
    .replace(/\s+/g, ' ')
    .trim();
  }

// --- Source 1: docs/invariants-status.md -----------------------------------

function readInvariants() {
  if (!existsSync(invariantsSource)) fail(`invariants source not found: ${invariantsSource}`);
  try {
    return readFileSync(invariantsSource, 'utf8');
  } catch (error) {
    fail(`cannot read ${invariantsSource}: ${error.message}`);
    return '';
  }
}

function parseInvariants(markdown) {
  const lines = markdown.replace(/\r\n?/g, '\n').split('\n');
  const headerIndex = lines.findIndex((line) => /^\|\s*ID\s*\|\s*Property\s*\|/.test(line));
  if (headerIndex < 0) {
    fail(`no invariant table header (| ID | Property | ...) found in ${invariantsSource}`);
  }
  const separator = (lines[headerIndex + 1] ?? '').trim();
  if (!/^\|[\s|:-]+\|$/.test(separator) || !separator.includes('-')) {
    fail(`invariant table separator missing after the header in ${invariantsSource}`);
  }

  const rows = [];
  for (let i = headerIndex + 2; i < lines.length; i += 1) {
    const line = lines[i];
    if (line.trim() === '' || !line.trim().startsWith('|')) break;
    const cells = line.split('|').slice(1, -1).map((cell) => cell.trim());
    if (cells.length !== 6) {
      fail(`invariant row ${i + 1} has ${cells.length} columns, expected 6: ${line.trim()}`);
    }
    const [id, property, enforced, positive, negative, status] = cells;
    if (!/^INV-\d{2}$/.test(id)) fail(`invariant row ${i + 1} has an unexpected id: ${id}`);
    if (!property || !enforced || !positive || !negative || !status) {
      fail(`invariant ${id} has an empty column`);
    }
    rows.push({ id, property, enforced, positive, negative, status });
  }

  if (rows.length === 0) fail(`no invariant rows parsed from ${invariantsSource}`);
  const seen = new Set();
  for (const row of rows) {
    if (seen.has(row.id)) fail(`duplicate invariant id ${row.id}`);
    seen.add(row.id);
  }
  return rows;
}

function renderInvariantsPage(rows) {
  const counts = new Map();
  for (const row of rows) counts.set(row.status, (counts.get(row.status) ?? 0) + 1);
  const statuses = [...counts.keys()].sort();

  const table = rows
    .map(
      (row) =>
        `| ${row.id} | ${mdxCell(row.property)} | ${mdxCell(row.enforced)} | ${mdxCell(row.positive)} | ${mdxCell(row.negative)} | ${mdxCell(row.status)} |`,
    )
    .join('\n');

  const summary = statuses.map((status) => `| ${mdxCell(status)} | ${counts.get(status)} |`).join('\n');

  return toAscii(`---
title: Invariant status
description: Generated from docs/invariants-status.md -- where each of the twenty invariants is enforced and whether it has a positive and a negative test.
---

> **Generated page.** This table is produced by \`site/scripts/gen-status.mjs\`
> from \`docs/invariants-status.md\`; it is never hand-edited. Regenerate it with
> \`pnpm gen-status\`. A status that moves backwards is a finding, not an edit.

The twenty invariants are the real specification. Each is enforced in code, and
each has a **positive** test (the rule holds) and a **negative** test (breaking
the rule is refused). The status column is deliberately conservative.

Where a test lives:

- \`crates/uvo-execution/tests/invariants.rs\` -- the economic ones,
- \`crates/uvo-format/tests/properties.rs\` -- the encoding ones,
- \`conformance/\` -- the same rules reproduced by a second implementation.

| ID | Property | Enforced in | Positive test | Negative test | Status |
|---|---|---|---|---|---|
${table}

## Status summary

| Status | Invariants |
|---|---|
${summary}

## What "tested" means, and what it does not

- **tested** -- a named test exercises the rule, and a single-byte mutation or a
  code change that breaks the rule makes that test fail. The relationship
  between a rule and its failure state is checked by the negative test and by
  the mutation suite (see [Limitations](/limitations/) for the exact coverage).
- **proven** -- nobody has produced a machine-checked proof (\`formal/tla/\`
  holds the model of the transition function, not a proof of its refinement). No
  invariant is marked *proven*.
- **not demonstrated** -- see [Limitations](/limitations/). Several restrictions
  a reader might assume are present (cross-domain finality proofs, a
  transparency service, a networked consensus) are genuinely absent and are
  listed there.

_Source of truth: \`docs/invariants-status.md\`. Changing an invariant, its
enforcement or either of its tests requires updating that file in the same
commit; this page then follows on the next \`pnpm gen-status\`._
`);
}

// --- Source 2: conformance/harness/run.mjs ---------------------------------

function runHarness() {
  if (!existsSync(harness)) fail(`conformance harness not found: ${harness}`);
  const result = spawnSync(process.execPath, [harness, '--json'], {
    cwd: repoRoot,
    encoding: 'utf8',
    env: process.env,
    maxBuffer: 64 * 1024 * 1024,
    timeout: 15 * 60 * 1000,
  });
  if (result.error) {
    return {
      ok: false,
      reason: `the harness process failed to start (${result.error.code ?? result.error.message})`,
    };
  }
  const stdout = result.stdout ?? '';
  const lastLine = stdout
    .trim()
    .split('\n')
    .filter((line) => line.trim() !== '')
    .pop();
  if (!lastLine) {
    const stderrLine = (result.stderr ?? '').trim().split('\n').filter(Boolean).pop() ?? '';
    return {
      ok: false,
      reason: `the harness produced no JSON verdict (exit ${result.status})${stderrLine ? `: ${stderrLine}` : ''}`,
    };
  }
  let verdict;
  try {
    verdict = JSON.parse(lastLine);
  } catch {
    return { ok: false, reason: `the harness stdout ended with a non-JSON line (exit ${result.status})` };
  }
  if (verdict === null || typeof verdict !== 'object' || !Array.isArray(verdict.implementations) || typeof verdict.vectors !== 'number') {
    return { ok: false, reason: 'the harness JSON verdict is missing its expected fields' };
  }
  const wellFormed = verdict.implementations.every(
    (impl) => impl && typeof impl.id === 'string' && typeof impl.passed === 'number',
  );
  if (!wellFormed) {
    return { ok: false, reason: 'the harness JSON verdict has malformed implementation entries' };
  }
  return { ok: true, verdict };
}

function renderConformancePage(result) {
  const command = 'node conformance/harness/run.mjs --json';

  if (!result.ok) {
    return toAscii(`---
title: Conformance results
description: Generated from conformance/harness/run.mjs -- but no verdict was obtained for this build.
---

> **This page records no conformance result.** The generator could not obtain a
> verdict from the differential harness; **nothing on this page implies that
> conformance passed.**
>
> Reason recorded by the generator: ${mdxInline(result.reason)}

The differential harness runs every frozen vector against every registered
implementation and requires that they all agree. Its machine-readable verdict
could not be produced in the environment where this page was generated, so it
is not shown here.

## Run it yourself

From the repository root:

\`\`\`
node conformance/harness/run.mjs --json
node conformance/harness/run.mjs --require-complete
\`\`\`

Set the \`UVO_CLI_BIN\` environment variable to a prebuilt \`uvo\` binary to skip
recompiling the Rust reference implementation, then regenerate this page with
\`pnpm gen-status\` from \`site/\`.

_Source of truth: \`conformance/harness/run.mjs\`. Live conformance output is
injected only when the harness produces a JSON verdict._
`);
  }

  const verdict = result.verdict;
  const vectors = verdict.vectors;
  const implementations = [...verdict.implementations].sort((a, b) => a.id.localeCompare(b.id));
  const failures = [...(verdict.failures ?? [])].sort((a, b) =>
    `${a?.impl ?? ''}\u0000${a?.file ?? ''}\u0000${a?.reason ?? ''}`.localeCompare(
      `${b?.impl ?? ''}\u0000${b?.file ?? ''}\u0000${b?.reason ?? ''}`,
    ),
  );
  const fullyPassing = implementations.filter((impl) => impl.passed === vectors).length;

  const rows = implementations
    .map((impl) => {
      const failed = vectors - impl.passed;
      const pct = vectors > 0 ? Math.round((impl.passed / vectors) * 100) : 0;
      return `| ${mdxInline(impl.id)} | ${impl.passed} | ${failed} | ${vectors} | ${pct}% |`;
    })
    .join('\n');

  const failuresSection =
    failures.length === 0
      ? 'None: every registered implementation passed every frozen vector.'
      : [
          '| Implementation | Vector file | Reason |',
          '|---|---|---|',
          ...failures.map(
            (failure) => `| ${mdxInline(failure.impl)} | ${mdxInline(failure.file)} | ${mdxInline(failure.reason)} |`,
          ),
        ].join('\n');

  return toAscii(`---
title: Conformance results
description: Generated from conformance/harness/run.mjs -- which registered implementations pass the frozen conformance vectors.
---

> **Generated page.** Produced by \`site/scripts/gen-status.mjs\` from the live
> machine-readable verdict of the differential harness; it is never hand-edited.
> Regenerate it with \`pnpm gen-status\` from \`site/\`.

Conformance is a **differential** check: every frozen vector is run against
*every* registered implementation, and they must all agree. A single
implementation passing its own tests proves nothing about a standard -- it
proves only that one program agrees with itself.

## Summary

| Field | Value |
|---|---|
| Result | ${verdict.ok ? 'OK' : 'FAILED'} |
| Vector files | ${vectors} |
| Implementations | ${implementations.length} |
| Implementations passing in full | ${fullyPassing} |
| Failures | ${failures.length} |

## Per-implementation results

| Implementation | Vectors passed | Vectors failed | Vectors total | Pass rate |
|---|---|---|---|---|
${rows}

## Failures

${failuresSection}

## How this page was generated

\`\`\`
${command}
\`\`\`

Set the \`UVO_CLI_BIN\` environment variable to a prebuilt \`uvo\` binary to skip
recompiling the Rust reference implementation; without it the harness falls back
to \`cargo run\`. The independent implementation deliberately does not
re-implement cryptography -- see [Limitations](/limitations/) for its exact
scope.

_Source of truth: \`conformance/harness/run.mjs\` (its \`--json\` verdict).
Re-run \`pnpm gen-status\` after any change to the vectors, the implementations
or the harness._
`);
}

// --- Write -----------------------------------------------------------------

function writePage(name, content) {
  const normalized = content.replace(/\r\n?/g, '\n');
  if (/[^\x09\x0a\x20-\x7e]/.test(normalized)) fail(`refusing to write ${name}: non-ASCII byte present`);
  const path = join(outDir, name);
  mkdirSync(outDir, { recursive: true });
  writeFileSync(path, normalized.endsWith('\n') ? normalized : `${normalized}\n`, 'utf8');
  return path;
}

function main() {
  const rows = parseInvariants(readInvariants());
  const invariantsPath = writePage('invariants-status.mdx', renderInvariantsPage(rows));
  process.stdout.write(`gen-status: wrote ${invariantsPath}\n`);

  const harnessResult = runHarness();
  const conformancePath = writePage('conformance-results.mdx', renderConformancePage(harnessResult));
  process.stdout.write(`gen-status: wrote ${conformancePath}\n`);

  if (!harnessResult.ok) {
    process.stderr.write(`gen-status: conformance page written with NO verdict: ${harnessResult.reason}\n`);
    process.exit(1);
  }

  const verdict = harnessResult.verdict;
  process.stdout.write(
    `gen-status: conformance ${verdict.ok ? 'OK' : 'FAILED'} ` +
      `(${verdict.implementations.length} implementation(s), ${verdict.vectors} vector file(s), ` +
      `${(verdict.failures ?? []).length} failure(s))\n`,
  );
}

main();
