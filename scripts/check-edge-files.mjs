#!/usr/bin/env node
// UVO edge-file gate — validates the three files Cloudflare Pages reads out of
// the build output: `_headers`, `_redirects` and `.well-known/security.txt`.
//
// Why a gate: a malformed `_headers` or `_redirects` produces NO error anywhere.
// The edge simply ignores the rule, the site keeps answering 200, and the mistake
// is invisible until someone notices by hand — measured on 2026-12-11, when a
// block that looked correct did nothing at all. This turns that silence into a
// non-zero exit.
//
//   node scripts/check-edge-files.mjs
//   node scripts/check-edge-files.mjs --headers <path> --redirects <path> \
//     --security-txt <path> --dist <dir>
//
// It needs no network and no install step.
import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const repoRoot = dirname(dirname(fileURLToPath(import.meta.url)));

const { values } = parseArgs({
  options: {
    headers: { type: "string", default: join(repoRoot, "site", "public", "_headers") },
    redirects: { type: "string", default: join(repoRoot, "site", "public", "_redirects") },
    "security-txt": { type: "string", default: join(repoRoot, "site", "public", ".well-known", "security.txt") },
    dist: { type: "string", default: join(repoRoot, "site", "dist") },
    help: { type: "boolean", default: false },
  },
});

if (values.help) {
  console.log(`Usage: node scripts/check-edge-files.mjs [options]

  --headers <path>       _headers file (default site/public/_headers)
  --redirects <path>     _redirects file (default site/public/_redirects)
  --security-txt <path>  security.txt (default site/public/.well-known/security.txt)
  --dist <dir>           build output, used to check redirect destinations
`);
  process.exit(0);
}

// Cloudflare Pages limits, from its own documentation.
const MAX_HEADER_RULES = 100;
const MAX_LINE_CHARS = 2000;
const MAX_REDIRECT_RULES = 2100;
const REDIRECT_STATUSES = new Set([200, 301, 302, 303, 307, 308]);

const findings = [];
const notes = [];
function fail(where, message) {
  findings.push(`${where}: ${message}`);
}

function linesOf(file) {
  return readFileSync(file, "utf8").split(/\r?\n/);
}

// ---------------------------------------------------------------------------
// _headers
// ---------------------------------------------------------------------------
const headersFile = values.headers;
if (!existsSync(headersFile)) {
  fail("_headers", "file not found");
} else {
  const lines = linesOf(headersFile);
  let blocks = 0;
  let currentPattern = null;
  for (const [index, raw] of lines.entries()) {
    const at = `_headers:${index + 1}`;
    const line = raw.replace(/\s+$/, "");
    if (line.trim() === "" || line.trimStart().startsWith("#")) continue;
    if (raw.length > MAX_LINE_CHARS) fail(at, `line is ${raw.length} characters (limit ${MAX_LINE_CHARS})`);
    if (!/^[ \t]/.test(line)) {
      blocks += 1;
      currentPattern = line.trim();
      if (!/^(\/|https:\/\/)/.test(currentPattern)) {
        fail(at, `rule pattern ${JSON.stringify(currentPattern)} must start with "/" or "https://"`);
      }
      continue;
    }
    if (currentPattern === null) {
      fail(at, "indented line before any rule pattern");
      continue;
    }
    const trimmed = line.trim();
    if (trimmed.startsWith("!")) {
      if (!/^[A-Za-z][A-Za-z0-9-]*$/.test(trimmed.slice(1).trim())) {
        fail(at, `detach ${JSON.stringify(trimmed)} must name one header, as "! Header-Name"`);
      }
      continue;
    }
    if (!/^[A-Za-z][A-Za-z0-9-]*:\s?\S/.test(trimmed)) {
      fail(at, `expected "Name: value" or "! Name", got ${JSON.stringify(trimmed)}`);
    }
  }
  if (blocks === 0) fail("_headers", "no rule blocks");
  if (blocks > MAX_HEADER_RULES) fail("_headers", `${blocks} rule blocks (limit ${MAX_HEADER_RULES})`);
  if (findings.length === 0) notes.push(`_headers: ${blocks} rule block(s) parse`);
}

// ---------------------------------------------------------------------------
// _redirects
// ---------------------------------------------------------------------------
const redirectsFile = values.redirects;
if (!existsSync(redirectsFile)) {
  fail("_redirects", "file not found");
} else {
  const lines = linesOf(redirectsFile);
  const seen = new Map();
  let rules = 0;
  for (const [index, raw] of lines.entries()) {
    const at = `_redirects:${index + 1}`;
    const line = raw.trim();
    if (line === "" || line.startsWith("#")) continue;
    rules += 1;
    const fields = line.split(/\s+/);
    if (fields.length < 2 || fields.length > 3) {
      fail(at, `expected "<source> <destination> [status]", got ${JSON.stringify(line)}`);
      continue;
    }
    const [source, destination, status] = fields;
    if (!source.startsWith("/")) fail(at, `source ${JSON.stringify(source)} must start with "/"`);
    if (!/^(\/|https:\/\/)/.test(destination)) {
      fail(at, `destination ${JSON.stringify(destination)} must start with "/" or "https://"`);
    }
    if (status !== undefined && !REDIRECT_STATUSES.has(Number(status))) {
      fail(at, `status ${JSON.stringify(status)} is not one of ${[...REDIRECT_STATUSES].join(", ")}`);
    }
    if ((source.match(/\*/g) ?? []).length > 1) fail(at, `source ${JSON.stringify(source)} has more than one splat`);
    if (seen.has(source)) fail(at, `source ${JSON.stringify(source)} is duplicated (first at line ${seen.get(source)})`);
    seen.set(source, index + 1);

    // A redirect to a page the build does not produce is worse than no redirect:
    // it turns a 404 into a 404 one hop later. Checked only when a build exists.
    if (destination.startsWith("/") && !destination.includes(":") && existsSync(values.dist)) {
      const target = join(values.dist, destination.replace(/^\//, ""));
      const ok = existsSync(target) && (statSync(target).isDirectory() ? existsSync(join(target, "index.html")) : true);
      if (!ok) fail(at, `destination ${destination} does not exist in ${values.dist}`);
    }
  }
  if (rules === 0) fail("_redirects", "no rules");
  if (rules > MAX_REDIRECT_RULES) fail("_redirects", `${rules} rules (limit ${MAX_REDIRECT_RULES})`);
  if (rules > 0 && !existsSync(values.dist)) {
    notes.push("_redirects: destinations not checked (no build output present)");
  }
}

// ---------------------------------------------------------------------------
// .well-known/security.txt (RFC 9116)
// ---------------------------------------------------------------------------
const securityFile = values["security-txt"];
if (!existsSync(securityFile)) {
  fail("security.txt", "file not found");
} else {
  const text = readFileSync(securityFile, "utf8");
  const fields = new Map();
  for (const line of text.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (trimmed === "" || trimmed.startsWith("#")) continue;
    const at = trimmed.indexOf(":");
    if (at > 0) fields.set(trimmed.slice(0, at).toLowerCase(), trimmed.slice(at + 1).trim());
  }
  const contact = fields.get("contact");
  if (!contact) {
    fail("security.txt", "no Contact field");
  } else if (!/^(mailto:|https:\/\/)/.test(contact)) {
    fail("security.txt", `Contact ${JSON.stringify(contact)} must be a mailto: or https: URI`);
  }
  const expires = fields.get("expires");
  if (!expires) {
    fail("security.txt", "no Expires field");
  } else {
    const when = new Date(expires).getTime();
    if (Number.isNaN(when)) {
      fail("security.txt", `Expires ${JSON.stringify(expires)} is not a date`);
    } else if (when <= Date.now()) {
      fail("security.txt", `Expires ${expires} is in the past`);
    } else if (when - Date.now() > 366 * 86_400_000) {
      fail("security.txt", `Expires ${expires} is more than a year away (RFC 9116)`);
    }
  }
  for (const required of ["canonical", "policy"]) {
    if (!fields.has(required)) notes.push(`security.txt: no ${required} field`);
  }
}

// ---------------------------------------------------------------------------
if (findings.length === 0) {
  for (const note of notes) console.log(`note  ${note}`);
  console.log(`check-edge-files: PASS - _headers, _redirects and security.txt are well formed`);
  process.exit(0);
}
for (const finding of findings) console.error(`FAIL  ${finding}`);
console.error(`check-edge-files: ${findings.length} problem(s)`);
process.exit(1);
