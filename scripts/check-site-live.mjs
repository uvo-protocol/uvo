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

/** The `/*` block of `site/public/_headers`, lower-cased, or null when absent.
 * The declared policy is the expectation the live response is measured against:
 * a deployment whose cached asset still carries the PREVIOUS policy is exactly
 * how the site's search broke on 2026-12-11, and text in a file cannot notice. */
function declaredEdgeHeaders() {
  const file = join(repoRoot, "site", "public", "_headers");
  if (!existsSync(file)) return null;
  const out = {};
  let inBlock = false;
  for (const line of readFileSync(file, "utf8").split(/\r?\n/)) {
    const trimmed = line.trim();
    if (trimmed === "") continue;
    if (!/^[ \t]/.test(line)) {
      inBlock = trimmed === "/*";
      continue;
    }
    if (!inBlock) continue;
    const at = trimmed.indexOf(":");
    if (at <= 0) continue;
    out[trimmed.slice(0, at).toLowerCase()] = trimmed.slice(at + 1).trim();
  }
  return out;
}

const PAGES = [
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

const { values } = parseArgs({
  options: {
    url: { type: "string", default: "https://uvo.apps.codwen.com" },
    "min-cert-days": { type: "string", default: "14" },
    "timeout-ms": { type: "string", default: "15000" },
    json: { type: "boolean", default: false },
    help: { type: "boolean", default: false },
  },
});

if (values.help) {
  console.log(`Usage: node scripts/check-site-live.mjs [options]

  --url <url>            site root to probe (default https://uvo.apps.codwen.com)
  --min-cert-days <n>    fail when the certificate expires within n days (default 14)
  --timeout-ms <n>       per-request timeout in milliseconds (default 15000)
  --json                 print the result as JSON instead of a report
`);
  process.exit(0);
}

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

// 1. Every published page answers 200, and the first one is the UVO site.
for (const path of PAGES) {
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

// 4. The edge serves the headers the repository declares. A deployment whose
//    asset was still cached with the previous `_headers` served two different
//    policies at once, and the stale one broke search.
const declared = declaredEdgeHeaders();
if (declared === null) {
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
      for (const name of ["content-security-policy", "x-frame-options", "referrer-policy"]) {
        if (!declared[name]) continue;
        const live = res.headers.get(name);
        record(
          `${label} serves the declared ${name}`,
          live === declared[name],
          live === null ? "(absent)" : live === declared[name] ? "matches" : `live value differs: ${live.slice(0, 120)}`,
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
