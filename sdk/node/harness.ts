#!/usr/bin/env node
// Conformance harness adapter for the Node/TypeScript SDK (`uvo-sdk-node`).
//
// The differential harness (`conformance/harness/run.mjs`) invokes each
// registered implementation ONCE PER VECTOR FILE and grades the LAST line of
// stdout as a single JSON object `{passed, results:[{id, ok, detail}]}`. The
// SDK's own runner (`src/index.ts`) is directory-oriented and prints
// human-readable `PASS`/`FAIL` lines, so it cannot be registered directly. This
// thin adapter re-runs the SDK codec (`encode` / `decode` from `./src/cbor.ts`)
// over one file and emits the harness contract.
//
// It is registered for the `encoding` and `rejections` kinds only: the SDK is a
// codec binding, not an engine (see `conformance/README.md`).
//
// Usage: node --experimental-strip-types sdk/node/harness.ts <vector-file>

import { readFileSync } from 'node:fs';

import { decode, encode, fromHex, toHex, type CborValue } from './src/cbor.ts';

interface JsonNode {
  t: string;
  v?: unknown;
}

interface JsonCase {
  id?: string;
  value?: JsonNode;
  canonical_hex?: string;
}

interface VectorDocument {
  kind?: string;
  cases?: JsonCase[];
}

interface CaseResult {
  id: string;
  ok: boolean;
  detail: string | null;
}

/** Convert one typed JSON vector value into the SDK's value model. */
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

function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function verifyDocument(document: VectorDocument): { passed: boolean; results: CaseResult[] } {
  const results: CaseResult[] = [];
  let allOk = true;

  if (document.kind === 'encoding') {
    for (const vector of document.cases ?? []) {
      const id = vector.id ?? '<unnamed>';
      let ok = true;
      let detail: string | null = null;
      try {
        const expected = String(vector.canonical_hex).toLowerCase();
        const value = toNode(vector.value ?? { t: 'null' });
        const produced = toHex(encode(value));
        if (produced !== expected) throw new Error(`produced ${produced}, expected ${expected}`);
        decode(fromHex(expected));
      } catch (error) {
        ok = false;
        detail = describe(error);
        allOk = false;
      }
      results.push({ id, ok, detail });
    }
  } else if (document.kind === 'rejections') {
    for (const vector of document.cases ?? []) {
      const id = vector.id ?? '<unnamed>';
      let ok = true;
      let detail: string | null = null;
      try {
        decode(fromHex(String(vector.canonical_hex)));
        ok = false;
        detail = 'decoded, but must be refused';
        allOk = false;
      } catch {
        ok = true;
      }
      results.push({ id, ok, detail });
    }
  } else {
    throw new Error(`unsupported vector kind ${document.kind}`);
  }

  return { passed: allOk, results };
}

const file = process.argv[2];
if (!file) {
  process.stderr.write('usage: node sdk/node/harness.ts <vector-file>\n');
  process.exitCode = 2;
} else {
  try {
    const document = JSON.parse(readFileSync(file, 'utf8').replace(/^\uFEFF/, '')) as VectorDocument;
    const { passed, results } = verifyDocument(document);
    process.stdout.write(
      `${JSON.stringify({ impl: 'sdk-node', file, kind: document.kind, passed, results })}\n`,
    );
    // Set the exit code and let Node flush stdout; `process.exit()` would
    // truncate the JSON when stdout is a pipe (the harness runs this under
    // spawnSync).
    process.exitCode = passed ? 0 : 1;
  } catch (error) {
    process.stderr.write(`sdk-node harness: ${describe(error)}\n`);
    process.exitCode = 2;
  }
}
