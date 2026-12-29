#!/usr/bin/env node
// UVO site liveness probe — the daily check that the published site is still
// reachable, still the UVO site, and still served over a valid certificate.
//
// It answers a question the repository's own gates cannot: `ci.yml` proves the
// site BUILDS, and nothing proves the deployed host still answers. The window it
// covers is real — on 2026-12-11 the host returned a TLS handshake failure for
// several minutes while its certificate was issued, and a redirect that silently
// stops working looks identical to a working one from the repository.
//
//   node scripts/check-site-live.mjs
//   node scripts/check-site-live.mjs --url https://staging.example --min-cert-days 7
//   node scripts/check-site-live.mjs --self-test     (no network: the sitemap parsing only)
//
// Exit 0 only when every check passes; exit 1 names each failed check. It is
// deliberately NOT part of `ci.yml` or the land gate: it needs the network, and
// an offline gate that reaches out to a public host is a gate that fails for
// reasons the change did not cause. It runs from its own scheduled workflow.
import { existsSync, readFileSync } from "node:fs";
import { request } from "node:https";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const repoRoot = dirname(dirname(fileURLToPath(import.meta.url)));

/** The blocks of `site/public/_headers`, in file order, or null when absent.
 * The declared policy is the expectation the live response is measured against:
 * a deployment whose cached asset still carries the PREVIOUS policy is exactly
 * how the site's search broke on 2026-12-11, and text in a file cannot notice.
 * Only the pattern shapes the file uses are supported: an exact path, or a
 * trailing `*` matching a prefix. */
function declaredEdgeHeaderBlocks() {
  const file = join(repoRoot, "site", "public", "_headers");
  if (!existsSync(file)) return null;
  const blocks = [];
  for (const line of readFileSync(file, "utf8").split(/\r?\n/)) {
    const trimmed = line.trim();
    if (trimmed === "") continue;
    if (!/^[ \t]/.test(line)) {
      blocks.push({ pattern: trimmed, set: {}, detach: [] });
      continue;
    }
    const block = blocks.at(-1);
    if (block === undefined) continue;
    if (trimmed.startsWith("!")) {
      block.detach.push(trimmed.slice(1).trim().toLowerCase());
      continue;
    }
    const at = trimmed.indexOf(":");
    if (at > 0) block.set[trimmed.slice(0, at).toLowerCase()] = trimmed.slice(at + 1).trim();
  }
  return blocks;
}

/** The headers a request to `path` should carry, merged the way Pages merges
 * them: every matching block in file order, detaches first, then sets. */
function expectedHeadersFor(blocks, path) {
  const out = {};
  for (const block of blocks) {
    const matches = block.pattern.endsWith("*")
      ? path.startsWith(block.pattern.slice(0, -1))
      : path === block.pattern;
    if (!matches) continue;
    for (const name of block.detach) delete out[name];
    Object.assign(out, block.set);
  }
  return out;
}

// The pages that must always be published. The probe visits every page the
// sitemap lists; this list is the floor, so a truncated or empty sitemap cannot
// shrink the probe to nothing.
const REQUIRED_PAGES = [
  "/",
  "/specifications/",
  "/invariants/",
  "/invariants-status/",
  "/conformance/",
  "/conformance-results/",
  "/limitations/",
  "/programmes/",
];
// A path that must NOT exist, so a server that answers 200 to everything cannot
// pass as healthy.
const MISSING_PATH = "/__liveness-probe-must-not-exist/";
const TITLE_MUST_CONTAIN = "UVO";
const SITEMAP_INDEX = "/sitemap-index.xml";

/** Every `<loc>` value of a sitemap or a sitemap index, in document order. Pure. */
function locsOf(xml) {
  const out = [];
  for (const match of xml.matchAll(/<loc>\s*([^<]*?)\s*<\/loc>/g)) {
    out.push(
      match[1]
        .replace(/&lt;/g, "<")
        .replace(/&gt;/g, ">")
        .replace(/&quot;/g, '"')
        .replace(/&apos;/g, "'")
        .replace(/&amp;/g, "&"),
    );
  }
  return out;
}

/** The path (and query) of each absolute URL, first occurrence only. Pure. The
 * host is dropped on purpose: the sitemap names the canonical address, and the
 * probe may be pointed at another host serving the same build. */
function pathsOf(locs) {
  const out = [];
  for (const loc of locs) {
    const url = new URL(loc);
    const path = `${url.pathname}${url.search}`;
    if (!out.includes(path)) out.push(path);
  }
  return out;
}

function selfTest() {
  const problems = [];
  const expect = (what, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want)) {
      problems.push(`${what}: got ${JSON.stringify(got)}, expected ${JSON.stringify(want)}`);
    }
  };
  expect(
    "an index lists its child sitemaps, whitespace trimmed",
    locsOf(
      '<?xml version="1.0"?><sitemapindex><sitemap><loc>https://a.example/sitemap-0.xml</loc></sitemap>' +
        "<sitemap>\n<loc>\n  https://a.example/sitemap-1.xml\n</loc></sitemap></sitemapindex>",
    ),
    ["https://a.example/sitemap-0.xml", "https://a.example/sitemap-1.xml"],
  );
  expect(
    "a character reference in a loc is decoded",
    locsOf("<urlset><url><loc>https://a.example/x/?a=1&amp;b=2</loc></url></urlset>"),
    ["https://a.example/x/?a=1&b=2"],
  );
  expect("a document without a loc lists nothing", locsOf("<urlset></urlset>"), []);
  expect(
    "paths drop the host, keep the order and drop duplicates",
    pathsOf(["https://a.example/", "https://b.example/x/", "https://a.example/", "https://a.example/y/?q=1"]),
    ["/", "/x/", "/y/?q=1"],
  );
  let threw = false;
  try {
    pathsOf(["not a url"]);
  } catch {
    threw = true;
  }
  if (!threw) problems.push("a loc that is not an absolute URL must throw, and did not");

  if (problems.length === 0) {
    console.log("check-site-live: self-test PASS - 5 fixture(s)");
    process.exit(0);
  }
  for (const problem of problems) console.error(`FAIL  self-test: ${problem}`);
  console.error(`check-site-live: self-test failed (${problems.length} problem(s))`);
  process.exit(2);
}

const { values } = parseArgs({
  options: {
    url: { type: "string", default: "https://uvo.apps.codwen.com" },
    "min-cert-days": { type: "string", default: "14" },
    "timeout-ms": { type: "string", default: "15000" },
    json: { type: "boolean", default: false },
    "self-test": { type: "boolean", default: false },
    help: { type: "boolean", default: false },
  },
});

if (values.help) {
  console.log(`Usage: node scripts/check-site-live.mjs [options]

  --url <url>            site root to probe (default https://uvo.apps.codwen.com)
  --min-cert-days <n>    fail when the certificate expires within n days (default 14)
  --timeout-ms <n>       per-request timeout in milliseconds (default 15000)
  --json                 print the result as JSON instead of a report
  --self-test            check the sitemap parsing against fixtures; no network
`);
  process.exit(0);
}

if (values["self-test"]) selfTest();

const root = values.url.replace(/\/+$/, "");
const rootUrl = new URL(`${root}/`);
const minCertDays = Number.parseInt(values["min-cert-days"], 10);
const timeoutMs = Number.parseInt(values["timeout-ms"], 10);
for (const [name, n] of [
  ["--min-cert-days", minCertDays],
  ["--timeout-ms", timeoutMs],
]) {
  if (!Number.isFinite(n) || n <= 0) {
    console.error(`check-site-live: ${name} must be a positive integer`);
    process.exit(2);
  }
}

/** One HTTP request; returns status, headers and body. Follows redirects by
 * default, and reports them instead when `redirect` is "manual". */
async function http(url, { redirect = "follow" } = {}) {
  const res = await fetch(url, {
    redirect,
    signal: AbortSignal.timeout(timeoutMs),
    headers: { "user-agent": "uvo-site-liveness/1.0 (+repository gate)" },
  });
  return { status: res.status, location: res.headers.get("location"), body: await res.text() };
}

/** The path of every page the published sitemap lists: the index, then each
 * sitemap it names. Throws with the reason when either level is unreadable. */
async function sitemapPaths() {
  const index = await http(`${root}${SITEMAP_INDEX}`);
  if (index.status !== 200) throw new Error(`${SITEMAP_INDEX} answered HTTP ${index.status}`);
  const pages = [];
  for (const child of pathsOf(locsOf(index.body))) {
    const res = await http(`${root}${child}`);
    if (res.status !== 200) throw new Error(`${child} answered HTTP ${res.status}`);
    for (const path of pathsOf(locsOf(res.body))) {
      if (!pages.includes(path)) pages.push(path);
    }
  }
  return pages;
}

/** The certificate the edge presents for `host:443`, or a failure reason. */
function peerCertificate(host, port = 443) {
  return new Promise((resolve) => {
    const req = request(
      { host, port, path: "/", method: "HEAD", servername: host, timeout: timeoutMs },
      () => {},
    );
    req.on("socket", (socket) => {
      socket.on("secureConnect", () => {
        const cert = socket.getPeerCertificate();
        const cipher = socket.getCipher();
        const protocol = socket.getProtocol();
        req.destroy();
        if (!cert || !cert.valid_to) {
          resolve({ ok: false, reason: "no peer certificate" });
          return;
        }
        const validTo = new Date(cert.valid_to).getTime();
        if (Number.isNaN(validTo)) {
          resolve({ ok: false, reason: `unparsable valid_to: ${cert.valid_to}` });
          return;
        }
        const days = (validTo - Date.now()) / 86_400_000;
        resolve({
          ok: true,
          days,
          validTo: new Date(validTo).toISOString(),
          subject: cert.subject?.CN ?? "",
          altNames: cert.subjectaltname ?? "",
          protocol,
          cipher: cipher?.name ?? "",
        });
      });
      socket.on("error", (err) => resolve({ ok: false, reason: err.message }));
    });
    req.on("timeout", () => {
      req.destroy();
      resolve({ ok: false, reason: `TLS handshake timed out after ${timeoutMs} ms` });
    });
    req.on("error", (err) => resolve({ ok: false, reason: err.message }));
    req.end();
  });
}

const checks = [];
function record(name, ok, detail) {
  checks.push({ name, ok, detail });
}

// 1. Every published page answers 200, and the first one is the UVO site. The
//    list is the sitemap's, on top of the pages that must always exist.
const pages = [...REQUIRED_PAGES];
try {
  const listed = await sitemapPaths();
  const absent = REQUIRED_PAGES.filter((path) => !listed.includes(path));
  record(
    "sitemap lists every required page",
    absent.length === 0,
    absent.length === 0
      ? `${listed.length} page(s) listed by ${SITEMAP_INDEX}`
      : `not listed: ${absent.join(", ")}`,
  );
  for (const path of listed) {
    if (!pages.includes(path)) pages.push(path);
  }
} catch (err) {
  record("sitemap is readable", false, err.message);
}
for (const path of pages) {
  try {
    const res = await http(`${root}${path}`);
    record(`GET ${path}`, res.status === 200, `HTTP ${res.status}`);
    if (path === "/" && res.status === 200) {
      record(
        "home page is the UVO site",
        new RegExp(`<title>[^<]*${TITLE_MUST_CONTAIN}`).test(res.body),
        `title must contain "${TITLE_MUST_CONTAIN}"`,
      );
      record(
        "home page declares the canonical address",
        res.body.includes(`rel="canonical" href="${root}/"`),
        `canonical href must be ${root}/`,
      );
    }
  } catch (err) {
    record(`GET ${path}`, false, err.message);
  }
}

// 2. A path that does not exist must 404: a host that answers 200 to everything
//    is not serving this site.
try {
  const res = await http(`${root}${MISSING_PATH}`, { redirect: "manual" });
  record("unknown path answers 404", res.status === 404, `HTTP ${res.status} (expected 404)`);
} catch (err) {
  record("unknown path answers 404", false, err.message);
}

// 3. Plain HTTP must send the reader to HTTPS on the same host and path.
try {
  const plain = new URL(root);
  plain.protocol = "http:";
  const res = await http(`${plain.origin}/`, { redirect: "manual" });
  const toHttps = (res.location ?? "").startsWith(`https://${plain.host}/`);
  record(
    "http:// redirects to https://",
    (res.status === 301 || res.status === 308) && toHttps,
    `HTTP ${res.status} -> ${res.location ?? "(no Location)"}`,
  );
} catch (err) {
  record("http:// redirects to https://", false, err.message);
}

// 4. The edge serves the headers the repository declares, per path. A deployment
//    whose asset was still cached with the previous `_headers` served two
//    different policies at once, and the stale one broke search.
const blocks = declaredEdgeHeaderBlocks();
if (blocks === null) {
  record("site/public/_headers is readable", false, "file not found; the edge policy was not checked");
} else {
  const targets = [
    ["/", "document"],
  ];
  if (existsSync(join(repoRoot, "site", "dist", "pagefind", "pagefind-worker.js"))) {
    targets.push(["/pagefind/pagefind-worker.js", "search worker"]);
  }
  for (const [path, label] of targets) {
    try {
      const res = await fetch(`${root}${path}`, {
        cache: "no-store",
        signal: AbortSignal.timeout(timeoutMs),
        headers: { "user-agent": "uvo-site-liveness/1.0 (+repository gate)" },
      });
      const expected = expectedHeadersFor(blocks, path);
      for (const name of ["content-security-policy", "x-frame-options", "referrer-policy"]) {
        const want = expected[name];
        const live = res.headers.get(name);
        record(
          `${label} serves the declared ${name}`,
          live === (want ?? null),
          want === undefined
            ? live === null
              ? "absent, as declared"
              : `should be absent (declared detached) but is: ${live.slice(0, 80)}`
            : live === want
              ? "matches"
              : live === null
                ? "(absent)"
                : `live value differs: ${live.slice(0, 120)}`,
        );
      }
    } catch (err) {
      record(`${label} headers reachable`, false, err.message);
    }
  }
}

// 5. The certificate is valid, covers the host, and is not about to expire.
if (rootUrl.protocol === "https:") {
  const cert = await peerCertificate(rootUrl.hostname, Number(rootUrl.port || 443));
  if (!cert.ok) {
    record("certificate is valid and covers the host", false, cert.reason);
  } else {
    // Exact name comparison, with a wildcard matching exactly one label: a
    // substring test would accept `*.codwen.com` for `uvo.apps.codwen.com`.
    const labels = rootUrl.hostname.split(".").length;
    const covers = cert.altNames
      .split(",")
      .map((n) => n.trim())
      .filter((n) => n.startsWith("DNS:"))
      .map((n) => n.slice(4))
      .some((dns) => {
        if (dns === rootUrl.hostname) return true;
        return dns.startsWith("*.") &&
          rootUrl.hostname.endsWith(dns.slice(1)) &&
          dns.split(".").length === labels;
      });
    record(
      "certificate is valid and covers the host",
      covers,
      `${cert.protocol} ${cert.cipher}; valid to ${cert.validTo}; names ${cert.altNames}`,
    );
    record(
      `certificate has more than ${minCertDays} days left`,
      cert.days > minCertDays,
      `${cert.days.toFixed(1)} day(s) remaining (${cert.validTo})`,
    );
  }
}

const failed = checks.filter((c) => !c.ok);
if (values.json) {
  console.log(JSON.stringify({ url: root, ok: failed.length === 0, checks }, null, 2));
} else {
  for (const c of checks) {
    console.log(`${c.ok ? "ok  " : "FAIL"}  ${c.name}  [${c.detail}]`);
  }
  console.log(
    failed.length === 0
      ? `check-site-live: PASS - ${checks.length} check(s) against ${root}`
      : `check-site-live: FAIL - ${failed.length} of ${checks.length} check(s) failed against ${root}`,
  );
}
process.exit(failed.length === 0 ? 0 : 1);
