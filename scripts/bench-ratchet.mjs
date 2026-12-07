#!/usr/bin/env node
// UVO benchmark ratchet.
//
// Runs the benchmark harness (`benchmarks/`), parses the numbers it prints, and
// compares them against a committed baseline (`benchmarks/baseline.json`). It
// exits non-zero when a metric regresses past a stated tolerance, so a
// performance regression becomes a visible failure instead of a silent drift.
//
// Why a ratchet and not a hard threshold: the benchmark is a LOCAL, single
// process, in-memory microbenchmark (see benchmarks/README.md). Timing depends
// on the CPU, memory, OS, compiler version and load at the moment of the run.
//
//   * On ONE machine, a timing regression is real and worth catching - so the
//     timing metrics carry a GENEROUS tolerance (default 40%). A flaky gate is
//     worse than no gate: tighten it only once the numbers have proven stable.
//   * Some metrics are DETERMINISTIC and machine-independent: the canonical
//     state-growth byte counts and the large-quantity canonical size are a pure
//     function of the encoding, not of the machine. Those are exact (tolerance
//     0) and are the only metrics safe to enforce on a shared CI runner - hence
//     `--deterministic-only`, which is what CI uses.
//
// Usage:
//   node scripts/bench-ratchet.mjs                     # compare vs baseline, fail on regression
//   node scripts/bench-ratchet.mjs --write-baseline    # record the current run as the baseline
//   node scripts/bench-ratchet.mjs --deterministic-only
//   node scripts/bench-ratchet.mjs --report-only       # never fail; just report
//   node scripts/bench-ratchet.mjs --runs 3            # median of 3 whole-program runs
//   node scripts/bench-ratchet.mjs --tolerance 60      # override the default timing tolerance (%)
//   node scripts/bench-ratchet.mjs --json              # print the report as one JSON line
//   node scripts/bench-ratchet.mjs --summary FILE      # append a Markdown table to FILE
//   node scripts/bench-ratchet.mjs --out FILE          # write the JSON report to FILE
//   node scripts/bench-ratchet.mjs --simulate-regression throughput.issue.N100=0.5
//                                                      # self-test aid: scale a measured value before comparing
//
// Set UVO_BENCH_BIN to a prebuilt `uvo-benchmarks` binary to skip the build.

import { spawnSync } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { arch, cpus, hostname, platform, release, totalmem } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, '..');
const defaultBaselinePath = join(repoRoot, 'benchmarks', 'baseline.json');
const benchManifest = join(repoRoot, 'benchmarks', 'Cargo.toml');
const benchBinary = join(
  repoRoot,
  'benchmarks',
  'target',
  'release',
  platform() === 'win32' ? 'uvo-benchmarks.exe' : 'uvo-benchmarks',
);

// The tolerance applied to a metric that does not state its own. Timing is
// noisy across runs on one machine and incomparable across machines; 40% is
// deliberately loose so the gate flags a real regression, not jitter.
// Measured on a shared, loaded workstation (5 back-to-back runs): the state
// byte counts were bit-identical every time, while the throughput rows swung by
// up to ~40% between runs (and Issue/N1000 produced a rare 2.7x outlier). 60%
// therefore flags only a regression larger than the observed jitter; the
// deterministic byte metrics below carry tolerance 0 and are the reliable gate.
const DEFAULT_TOLERANCE_PCT = 60;

// The metric catalog. This is the source of truth for every metric's identity,
// unit, direction and tolerance; the baseline stores values, not policy.
//   higherIsBetter  - throughput grows, cost falls.
//   tolerancePct    - omitted => use DEFAULT_TOLERANCE_PCT (or --tolerance).
//   minAbsDelta     - ignore changes smaller than this absolute amount (a floor
//                     so a sub-microsecond timing cannot trip on timer noise).
//   deterministic   - machine-independent (a pure function of the encoding);
//                     must match exactly, and the only metrics CI enforces.
const METRIC_CATALOG = [
  { id: 'throughput.issue.N100', unit: 'tx/s', higherIsBetter: true },
  { id: 'throughput.issue.N1000', unit: 'tx/s', higherIsBetter: true },
  { id: 'throughput.issue.N10000', unit: 'tx/s', higherIsBetter: true },
  { id: 'throughput.transfer.N100', unit: 'tx/s', higherIsBetter: true },
  { id: 'throughput.transfer.N1000', unit: 'tx/s', higherIsBetter: true },
  { id: 'throughput.transfer.N10000', unit: 'tx/s', higherIsBetter: true },
  { id: 'latency.tx_id_us', unit: 'us', higherIsBetter: false, minAbsDelta: 0.5 },
  { id: 'latency.to_canonical_us', unit: 'us', higherIsBetter: false, minAbsDelta: 0.3 },
  { id: 'latency.from_canonical_us', unit: 'us', higherIsBetter: false, minAbsDelta: 0.3 },
  { id: 'state_growth.bytes.N100', unit: 'bytes', higherIsBetter: false, tolerancePct: 0, deterministic: true },
  { id: 'state_growth.bytes.N1000', unit: 'bytes', higherIsBetter: false, tolerancePct: 0, deterministic: true },
  { id: 'state_growth.bytes.N10000', unit: 'bytes', higherIsBetter: false, tolerancePct: 0, deterministic: true },
  { id: 'codec.large_quantity.size_bytes', unit: 'bytes', higherIsBetter: false, tolerancePct: 0, deterministic: true },
  { id: 'codec.large_quantity.encode_us', unit: 'us', higherIsBetter: false, minAbsDelta: 0.3 },
  { id: 'codec.large_quantity.decode_us', unit: 'us', higherIsBetter: false, minAbsDelta: 0.3 },
];

// ---------------------------------------------------------------------------
// Argument parsing.
// ---------------------------------------------------------------------------

const argv = process.argv.slice(2);
const has = (name) => argv.includes(name);
function valueOf(name) {
  const i = argv.indexOf(name);
  return i >= 0 ? argv[i + 1] : undefined;
}

const writeBaseline = has('--write-baseline');
const reportOnly = has('--report-only');
const deterministicOnly = has('--deterministic-only');
const emitJson = has('--json');
const showHelp = has('--help') || has('-h');
const baselinePath = resolve(valueOf('--baseline') ?? defaultBaselinePath);
const outPath = valueOf('--out');
const summaryPath = valueOf('--summary');
const runsRaw = Number(valueOf('--runs') ?? '1');
const toleranceRaw = valueOf('--tolerance');
const simulateSpec = valueOf('--simulate-regression');

if (showHelp) {
  process.stdout.write(readFileSync(fileURLToPath(import.meta.url), 'utf8').split('\n').slice(1, 34).join('\n') + '\n');
  process.exit(0);
}

const runs = Number.isInteger(runsRaw) && runsRaw > 0 ? runsRaw : 1;
const defaultTolerancePct = (() => {
  if (toleranceRaw === undefined) return DEFAULT_TOLERANCE_PCT;
  const n = Number(toleranceRaw);
  if (!Number.isFinite(n) || n < 0) fail(`--tolerance must be a non-negative number, got '${toleranceRaw}'`);
  return n;
})();

const enforcement = reportOnly ? 'none' : deterministicOnly ? 'deterministic' : 'all';

const simulate = (() => {
  if (simulateSpec === undefined) return null;
  const eq = simulateSpec.lastIndexOf('=');
  if (eq < 0) fail(`--simulate-regression expects 'metric=multiplier', got '${simulateSpec}'`);
  const id = simulateSpec.slice(0, eq);
  const mul = Number(simulateSpec.slice(eq + 1));
  if (!Number.isFinite(mul)) fail(`--simulate-regression multiplier must be a number, got '${simulateSpec.slice(eq + 1)}'`);
  return { id, mul };
})();

function fail(message) {
  process.stderr.write(`bench-ratchet: ${message}\n`);
  process.exit(2);
}

// ---------------------------------------------------------------------------
// Running the benchmark.
// ---------------------------------------------------------------------------

function resolveBinary() {
  if (process.env.UVO_BENCH_BIN) {
    const p = resolve(process.env.UVO_BENCH_BIN);
    if (!existsSync(p)) fail(`UVO_BENCH_BIN points at '${p}', which does not exist`);
    return p;
  }
  if (existsSync(benchBinary)) return benchBinary;
  process.stderr.write(`bench-ratchet: ${benchBinary} is missing; building it (cargo build --release)\n`);
  const build = spawnSync('cargo', ['build', '--release', '--manifest-path', benchManifest], {
    cwd: repoRoot,
    stdio: 'inherit',
  });
  if (build.error) fail(`failed to run cargo: ${build.error.message}`);
  if (build.status !== 0) fail(`cargo build failed with exit code ${build.status}`);
  if (!existsSync(benchBinary)) fail(`build reported success but ${benchBinary} is still missing`);
  return benchBinary;
}

function runBenchmarkOnce(binary) {
  const result = spawnSync(binary, [], { cwd: repoRoot, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  if (result.error) fail(`failed to run ${binary}: ${result.error.message}`);
  if (result.status !== 0) fail(`benchmark exited with code ${result.status}\n${(result.stderr ?? '').slice(-2000)}`);
  return result.stdout ?? '';
}

// ---------------------------------------------------------------------------
// Parsing the harness output (see benchmarks/src/main.rs for the exact format).
// ---------------------------------------------------------------------------

function parseMetrics(text) {
  const metrics = new Map();
  let section = '';
  for (const rawLine of text.split(/\r?\n/)) {
    const line = rawLine.trimEnd();
    const heading = line.match(/^==\s+(.*?)\s+==$/);
    if (heading) {
      section = heading[1];
      continue;
    }
    if (line.trim() === '') continue;

    let m;
    if (section.startsWith('apply throughput')) {
      // Header "N objects  Issue tx/s  Transfer tx/s" does not start with digits.
      if ((m = line.match(/^(\d+)\s+([\d.]+)\s+([\d.]+)$/))) {
        metrics.set(`throughput.issue.N${m[1]}`, Number(m[2]));
        metrics.set(`throughput.transfer.N${m[1]}`, Number(m[3]));
      }
    } else if (section.startsWith('latency')) {
      if ((m = line.match(/^(.+?)\s+([\d.]+)$/))) {
        const label = m[1].trim();
        const value = Number(m[2]);
        if (label === 'Transaction::id()') metrics.set('latency.tx_id_us', value);
        else if (label === 'to_canonical(transfer)') metrics.set('latency.to_canonical_us', value);
        else if (label === 'from_canonical(transfer)') metrics.set('latency.from_canonical_us', value);
      }
    } else if (section.startsWith('state growth')) {
      if ((m = line.match(/^(\d+)\s+(\d+)\s+[\d.]+$/))) {
        metrics.set(`state_growth.bytes.N${m[1]}`, Number(m[2]));
      }
    } else if (section.startsWith('canonical codec of a large quantity')) {
      if ((m = line.match(/^canonical size\s+(\d+)\s+bytes$/))) metrics.set('codec.large_quantity.size_bytes', Number(m[1]));
      else if ((m = line.match(/^to_canonical\(quantity\)\s+([\d.]+)/))) metrics.set('codec.large_quantity.encode_us', Number(m[1]));
      else if ((m = line.match(/^from_canonical\(quantity\)\s+([\d.]+)/))) metrics.set('codec.large_quantity.decode_us', Number(m[1]));
    }
  }
  return metrics;
}

function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const n = sorted.length;
  if (n === 0) return NaN;
  return n % 2 === 1 ? sorted[(n - 1) / 2] : (sorted[n / 2 - 1] + sorted[n / 2]) / 2;
}

function measure() {
  const binary = resolveBinary();
  const perRun = [];
  for (let i = 0; i < runs; i += 1) perRun.push(parseMetrics(runBenchmarkOnce(binary)));

  const ids = new Set();
  for (const run of perRun) for (const id of run.keys()) ids.add(id);
  const measured = new Map();
  for (const id of ids) {
    const values = perRun.map((run) => run.get(id)).filter((v) => typeof v === 'number' && Number.isFinite(v));
    if (values.length === perRun.length) measured.set(id, median(values));
  }
  return measured;
}

// ---------------------------------------------------------------------------
// Machine record (so a reader can judge the baseline).
// ---------------------------------------------------------------------------

function machineInfo() {
  const cpu = cpus()[0];
  const rustc = spawnSync('rustc', ['--version'], { encoding: 'utf8' });
  return {
    hostname: hostname(),
    platform: platform(),
    release: release(),
    arch: arch(),
    cpu: cpu ? cpu.model.trim() : 'unknown',
    cores: cpus().length,
    totalMemoryMB: Math.round(totalmem() / 1048576),
    node: process.version,
    rustc: rustc.status === 0 ? rustc.stdout.trim() : 'unknown',
  };
}

// ---------------------------------------------------------------------------
// Comparison.
// ---------------------------------------------------------------------------

function catalogEntry(id) {
  return METRIC_CATALOG.find((entry) => entry.id === id);
}

function evaluate(entry, baselineValue, currentValue) {
  const tolerancePct = entry.tolerancePct !== undefined ? entry.tolerancePct : defaultTolerancePct;
  const higherIsBetter = entry.higherIsBetter === true;
  const minAbsDelta = entry.minAbsDelta ?? 0;
  const delta = currentValue - baselineValue;
  const deltaPct = baselineValue !== 0 ? (delta / baselineValue) * 100 : currentValue === 0 ? 0 : Infinity;
  const allowedLow = baselineValue * (1 - tolerancePct / 100);
  const allowedHigh = baselineValue * (1 + tolerancePct / 100);
  let regressed = false;
  if (higherIsBetter) {
    regressed = currentValue < allowedLow && baselineValue - currentValue >= minAbsDelta;
  } else {
    regressed = currentValue > allowedHigh && currentValue - baselineValue >= minAbsDelta;
  }
  return { tolerancePct, higherIsBetter, deltaPct, regressed };
}

function formatNumber(value) {
  if (!Number.isFinite(value)) return String(value);
  if (Math.abs(value) >= 1000) return value.toFixed(0);
  return value.toFixed(3);
}

function formatDelta(pct) {
  if (!Number.isFinite(pct)) return 'n/a';
  const sign = pct > 0 ? '+' : '';
  return `${sign}${pct.toFixed(1)}%`;
}

// ---------------------------------------------------------------------------
// Main.
// ---------------------------------------------------------------------------

const measured = measure();

if (simulate) {
  if (!measured.has(simulate.id)) fail(`--simulate-regression names '${simulate.id}', which the benchmark did not emit`);
  measured.set(simulate.id, measured.get(simulate.id) * simulate.mul);
}

const missingFromRun = METRIC_CATALOG.filter((entry) => !measured.has(entry.id)).map((entry) => entry.id);
if (missingFromRun.length > 0) {
  fail(`the benchmark did not emit these catalog metrics (harness output changed?): ${missingFromRun.join(', ')}`);
}

const extraFromRun = [...measured.keys()].filter((id) => !catalogEntry(id));

if (writeBaseline) {
  const metrics = {};
  for (const id of measured.keys()) {
    const entry = catalogEntry(id);
    metrics[id] = {
      value: measured.get(id),
      unit: entry ? entry.unit : 'unknown',
      higherIsBetter: entry ? entry.higherIsBetter === true : null,
    };
  }
  const baseline = {
    schema: 'uvo.bench-baseline/v1',
    recordedAt: new Date().toISOString(),
    runCount: runs,
    note: 'MEASURED on the machine below. Timing metrics are machine-dependent and use a generous tolerance; the deterministic byte metrics must match exactly. Regenerate with: node scripts/bench-ratchet.mjs --write-baseline',
    machine: machineInfo(),
    metrics,
  };
  mkdirSync(dirname(baselinePath), { recursive: true });
  writeFileSync(baselinePath, `${JSON.stringify(baseline, null, 2)}\n`, 'utf8');
  process.stdout.write(`bench-ratchet: wrote baseline (${runs} run(s)) to ${baselinePath}\n`);
  for (const [id, value] of measured) process.stdout.write(`  ${id} = ${formatNumber(value)}\n`);
  process.exit(0);
}

if (!existsSync(baselinePath)) {
  fail(`no baseline at ${baselinePath}. Record one with: node scripts/bench-ratchet.mjs --write-baseline`);
}

const baseline = JSON.parse(readFileSync(baselinePath, 'utf8'));
if (!baseline.metrics || baseline.schema !== 'uvo.bench-baseline/v1') {
  fail(`baseline at ${baselinePath} is not a uvo.bench-baseline/v1 file`);
}

const rows = [];
const regressions = [];
for (const entry of METRIC_CATALOG) {
  const base = baseline.metrics[entry.id];
  if (!base || typeof base.value !== 'number') {
    fail(`baseline is missing a value for '${entry.id}'`);
  }
  const current = measured.get(entry.id);
  const verdict = evaluate(entry, base.value, current);
  const enforced = enforcement !== 'none' && (enforcement === 'all' || entry.deterministic === true);
  const row = {
    id: entry.id,
    unit: entry.unit,
    baseline: base.value,
    current,
    deltaPct: verdict.deltaPct,
    tolerancePct: verdict.tolerancePct,
    deterministic: entry.deterministic === true,
    regressed: verdict.regressed,
    enforced,
    status: verdict.regressed ? (enforced ? 'REGRESSION' : 'regression (advisory)') : 'ok',
  };
  rows.push(row);
  if (verdict.regressed && enforced) regressions.push(row);
}

// Human-readable table.
const header = `${'metric'.padEnd(38)} ${'baseline'.padStart(12)} ${'current'.padStart(12)} ${'delta'.padStart(9)} ${'tol'.padStart(6)}  status`;
const lines = [header, '-'.repeat(header.length)];
for (const row of rows) {
  lines.push(
    `${row.id.padEnd(38)} ${formatNumber(row.baseline).padStart(12)} ${formatNumber(row.current).padStart(12)} ${formatDelta(row.deltaPct).padStart(9)} ${`${row.tolerancePct}%`.padStart(6)}  ${row.status}`,
  );
}
const modeLabel = { none: 'report-only', deterministic: 'deterministic-only', all: 'all metrics' }[enforcement];
lines.push('');
lines.push(`mode: ${modeLabel}; baseline: ${baselinePath}`);
if (baseline.machine) lines.push(`baseline machine: ${baseline.machine.cpu} (${baseline.machine.cores} cores, ${baseline.machine.platform}/${baseline.machine.arch}) @ ${baseline.recordedAt}`);
if (extraFromRun.length > 0) lines.push(`note: benchmark emitted metrics not in the catalog (ignored): ${extraFromRun.join(', ')}`);

if (!emitJson) process.stdout.write(`${lines.join('\n')}\n`);

if (outPath) {
  mkdirSync(dirname(resolve(outPath)), { recursive: true });
  writeFileSync(
    resolve(outPath),
    `${JSON.stringify({ schema: 'uvo.bench-ratchet-report/v1', mode: enforcement, baseline: baselinePath, rows, regressions: regressions.map((r) => r.id) }, null, 2)}\n`,
    'utf8',
  );
}

if (summaryPath) {
  const md = ['', '### UVO benchmark ratchet', '', `Mode: \`${modeLabel}\`. Baseline machine: ${baseline.machine ? `${baseline.machine.cpu} (${baseline.machine.cores} cores)` : 'unknown'}, recorded ${baseline.recordedAt}.`, '', '> Timing metrics are machine-dependent; on a shared runner they are advisory. Only the deterministic byte metrics are enforced.', '', '| metric | baseline | current | delta | tolerance | status |', '| --- | ---: | ---: | ---: | ---: | --- |'];
  for (const row of rows) {
    md.push(`| ${row.id} | ${formatNumber(row.baseline)} | ${formatNumber(row.current)} | ${formatDelta(row.deltaPct)} | ${row.tolerancePct}% | ${row.status} |`);
  }
  md.push('');
  appendFileSync(resolve(summaryPath), `${md.join('\n')}\n`, 'utf8');
}

if (emitJson) {
  process.stdout.write(
    `${JSON.stringify({ ok: regressions.length === 0, mode: enforcement, rows, regressions: regressions.map((r) => r.id) })}\n`,
  );
}

if (regressions.length > 0) {
  process.stderr.write(
    `bench-ratchet: ${regressions.length} metric(s) regressed beyond tolerance: ${regressions.map((r) => r.id).join(', ')}\n`,
  );
  process.exit(1);
}

process.exit(0);
