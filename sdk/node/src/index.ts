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

function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * Verify every encoding and rejection case in `directory`, which must contain
 * `encoding.json` and `rejections.json`.
 *
 * Each encoding case encodes to its canonical bytes (and reads back to the same
 * value); each rejection case is refused. Returns whether all passed and one
 * line per failure.
 */
export function verifyVectors(directory: string): { passed: boolean; failures: string[] } {
  const failures: string[] = [];

  for (const vector of loadCases(join(directory, 'encoding.json'))) {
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

  for (const vector of loadCases(join(directory, 'rejections.json'))) {
    const id = vector.id ?? '<unnamed>';
    try {
      decode(fromHex(String(vector.canonical_hex)));
      failures.push(`rejection ${id}: decoded but the input must be refused`);
    } catch {
      // Refused, which is exactly what is required.
    }
  }

  return { passed: failures.length === 0, failures };
}

const entry = process.argv[1];
if (entry !== undefined && import.meta.url === pathToFileURL(entry).href) {
  const directory = process.argv[2] ?? 'conformance/vectors';
  const { passed, failures } = verifyVectors(directory);
  for (const failure of failures) console.error(`FAIL ${failure}`);
  if (passed) {
    console.log(`PASS uvo-sdk-node: vectors matched in ${directory}`);
    process.exit(0);
  }
  console.error(`FAIL uvo-sdk-node: ${failures.length} failure(s) in ${directory}`);
  process.exit(1);
}
