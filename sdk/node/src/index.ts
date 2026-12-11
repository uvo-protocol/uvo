/**
 * uvo-sdk-node — a Node.js/TypeScript client binding for the UVO protocol.
 *
 * It exposes the canonical codec (`./cbor.ts`), the content-derived identifiers
 * (`./ids.ts`) and a runner for the frozen conformance vectors. It is a client
 * binding, not a node: it builds and parses canonical payloads and derives ids,
 * runs no network, holds no state and has no economic authority of its own.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { decode, encode, fromHex, toHex, type CborValue } from './cbor.ts';

export * from './cbor.ts';
export * from './ids.ts';

interface JsonNode {
  t: string;
  v?: unknown;
}

interface JsonCase {
  id?: string;
  value?: JsonNode;
  canonical_hex?: string;
}

/** How many cases of each kind a vector directory contributed. */
export interface VectorCounts {
  values: number;
  bodies: number;
  rejections: number;
}

/** The outcome of one `verifyVectors` run. */
export interface VectorReport {
  passed: boolean;
  failures: string[];
  counts: VectorCounts;
  /** Vector files that were absent and therefore skipped. */
  skipped: string[];
}

/** Convert one typed JSON vector value into the codec's value model. */
function toNode(node: JsonNode): CborValue {
  switch (node.t) {
    case 'uint':
    case 'quantity':
      return { t: 'uint', v: BigInt(node.v as string | number) };
    case 'bool':
      return { t: 'bool', v: node.v === true };
    case 'null':
      return { t: 'null' };
    case 'text':
      return { t: 'text', v: String(node.v) };
    case 'bytes':
    case 'hash32':
      return { t: 'bytes', v: fromHex(String(node.v)) };
    case 'array':
      return { t: 'array', v: (node.v as JsonNode[]).map(toNode) };
    case 'map':
      return {
        t: 'map',
        v: (node.v as [JsonNode, JsonNode][]).map(
          ([key, value]) => [toNode(key), toNode(value)] as [CborValue, CborValue],
        ),
      };
    default:
      throw new Error(`unknown vector node type ${node.t}`);
  }
}

/** A canonical, comparable rendering of a value (used to compare a round-trip). */
function nodeKey(node: CborValue): string {
  switch (node.t) {
    case 'uint':
      return `u:${node.v}`;
    case 'bytes':
      return `b:${toHex(node.v)}`;
    case 'text':
      return `s:${node.v}`;
    case 'bool':
      return `o:${node.v}`;
    case 'null':
      return 'n';
    case 'array':
      return `a[${node.v.map(nodeKey).join(',')}]`;
    case 'map':
      return `m{${node.v.map(([key, value]) => `${nodeKey(key)}=>${nodeKey(value)}`).join(',')}}`;
  }
}

function loadCases(path: string): JsonCase[] {
  const text = readFileSync(path, 'utf8').replace(/^\uFEFF/, '');
  const document = JSON.parse(text) as { cases?: JsonCase[] };
  return document.cases ?? [];
}

/**
 * Load a vector file when it exists, or `null` when it does not. Any error other
 * than "the file is absent" is rethrown so a malformed file still fails loudly.
 */
function loadOptionalCases(path: string): JsonCase[] | null {
  try {
    return loadCases(path);
  } catch (error) {
    if ((error as { code?: string } | undefined)?.code === 'ENOENT') return null;
    throw error;
  }
}

function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * Check every encoding case: it must encode to its `canonical_hex`, and decoding
 * those bytes must read back to the same value. One line per failure, and the
 * wording is identical for the value-level and the body-level files.
 */
function checkEncodingCases(cases: JsonCase[], failures: string[]): void {
  for (const vector of cases) {
    const id = vector.id ?? '<unnamed>';
    const expected = String(vector.canonical_hex).toLowerCase();
    try {
      const value = toNode(vector.value ?? { t: 'null' });
      const produced = toHex(encode(value));
      if (produced !== expected) {
        failures.push(`encoding ${id}: produced ${produced}, expected ${expected}`);
        continue;
      }
      const decoded = decode(fromHex(expected));
      if (nodeKey(decoded) !== nodeKey(value)) {
        failures.push(`encoding ${id}: decoded ${nodeKey(decoded)} but the value was ${nodeKey(value)}`);
      }
    } catch (error) {
      failures.push(`encoding ${id}: ${describe(error)}`);
    }
  }
}

/**
 * Verify every encoding and rejection case in `directory`, which must contain
 * `encoding.json` and `rejections.json` and may contain `encoding-bodies.json`.
 *
 * Each encoding case encodes to its canonical bytes (and reads back to the same
 * value); each rejection case is refused. `encoding-bodies.json` holds the same
 * case shape and pins the exact canonical bytes of the nine TxBody instructions
 * of kinds 7..15 (BURN, CONSUME, REDEEM, EXCHANGE, LEASE, PLEDGE, LEND, ATTEST,
 * PROVE) that produce a transaction id in UVO-0005; it is checked with the same
 * two assertions. A missing `encoding-bodies.json` is skipped (named in
 * `skipped`) rather than failing the run. Returns whether all passed, one line
 * per failure, the per-kind case counts, and the skipped files.
 */
export function verifyVectors(directory: string): VectorReport {
  const failures: string[] = [];
  const skipped: string[] = [];

  const values = loadCases(join(directory, 'encoding.json'));
  checkEncodingCases(values, failures);

  const bodies = loadOptionalCases(join(directory, 'encoding-bodies.json'));
  if (bodies === null) {
    skipped.push('encoding-bodies.json');
  } else {
    checkEncodingCases(bodies, failures);
  }

  const rejections = loadCases(join(directory, 'rejections.json'));
  for (const vector of rejections) {
    const id = vector.id ?? '<unnamed>';
    try {
      decode(fromHex(String(vector.canonical_hex)));
      failures.push(`rejection ${id}: decoded but the input must be refused`);
    } catch {
      // Refused, which is exactly what is required.
    }
  }

  return {
    passed: failures.length === 0,
    failures,
    counts: { values: values.length, bodies: bodies?.length ?? 0, rejections: rejections.length },
    skipped,
  };
}

const entry = process.argv[1];
if (entry !== undefined && import.meta.url === pathToFileURL(entry).href) {
  const directory = process.argv[2] ?? 'conformance/vectors';
  const { passed, failures, counts, skipped } = verifyVectors(directory);
  for (const failure of failures) console.error(`FAIL ${failure}`);
  for (const name of skipped) console.log(`SKIP uvo-sdk-node: ${name} not present in ${directory}`);
  if (passed) {
    const total = counts.values + counts.bodies;
    console.log(
      `PASS uvo-sdk-node: ${total} encoding cases (${counts.values} values + ${counts.bodies} bodies) and ${counts.rejections} rejections in ${directory}`,
    );
    process.exit(0);
  }
  console.error(`FAIL uvo-sdk-node: ${failures.length} failure(s) in ${directory}`);
  process.exit(1);
}
