/**
 * Content-derived identifiers for UVO (spec/value/objects.md).
 *
 * Every identifier is a function of content and is domain-separated by a tag, so
 * an id for one derivation can never collide with an id for another. This is the
 * same construction the independent JS implementation uses
 * (`conformance/implementations/independent-js/run.mjs`), ported exactly.
 *
 * The primitive is:
 *
 *     taggedHash(domain, parts) =
 *         sha256( u64be(len(domain)) || domain ||
 *                 for each part: u64be(len(part)) || part )
 *
 * `len` is a byte length and the length prefix is eight bytes big-endian, which
 * makes the concatenation unambiguous (a boundary can never be forged from the
 * bytes of two adjacent parts).
 *
 * The id helpers return a lowercase hex string, matching the spec's model.
 */

import { fromHex, sha256, toHex } from './cbor.ts';

const ASSET_CLASS_DOMAIN = 'UVO/1.0 asset-class';
const OBJECT_DOMAIN = 'UVO/1.0 object';

const U64_MAX = 0xffffffffffffffffn;
const U128_MAX = (1n << 128n) - 1n;
const utf8 = new TextEncoder();

/** A 32-byte id given as raw bytes or as a hex string. */
export type BytesLike = Uint8Array | string;

function asBytes(value: BytesLike): Uint8Array {
  return typeof value === 'string' ? fromHex(value) : value;
}

function concat(chunks: Uint8Array[]): Uint8Array {
  let total = 0;
  for (const chunk of chunks) total += chunk.length;
  const out = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    out.set(chunk, offset);
    offset += chunk.length;
  }
  return out;
}

function beBytes(value: bigint, size: number): Uint8Array {
  const out = new Uint8Array(size);
  let v = value;
  for (let i = size - 1; i >= 0; i -= 1) {
    out[i] = Number(v & 0xffn);
    v >>= 8n;
  }
  return out;
}

function u64be(value: number | bigint): Uint8Array {
  const v = BigInt(value);
  if (v < 0n || v > U64_MAX) throw new RangeError('value must fit in an unsigned 64-bit integer');
  return beBytes(v, 8);
}

function u32be(value: number): Uint8Array {
  const v = BigInt(value);
  if (v < 0n || v > 0xffffffffn) throw new RangeError('index must fit in an unsigned 32-bit integer');
  return beBytes(v, 4);
}

function u128be(value: bigint): Uint8Array {
  if (value < 0n || value > U128_MAX) {
    throw new RangeError('amount must fit in an unsigned 128-bit integer');
  }
  return beBytes(value, 16);
}

/**
 * `sha256( u64be(len(domain)) || domain || for each part: u64be(len(part)) || part )`.
 *
 * `domain` is a tag (a string encoded UTF-8, or raw bytes); every part is
 * length-prefixed. Returns the raw 32-byte digest.
 */
export function taggedHash(domain: string | Uint8Array, parts: Uint8Array[]): Uint8Array {
  const domainBytes = typeof domain === 'string' ? utf8.encode(domain) : domain;
  const chunks: Uint8Array[] = [u64be(domainBytes.length), domainBytes];
  for (const part of parts) chunks.push(u64be(part.length), part);
  return sha256(concat(chunks));
}

/**
 * Derive a value-object id: `taggedHash("UVO/1.0 object", ...)`.
 *
 * Parts, in order: the asset-class id (32 bytes), the `amount` as 16 bytes
 * big-endian (a full `u128`, never minimal), the owner id (32), the creating
 * transaction id (32) and the output `index` as a `u32`. Returns lowercase hex.
 */
export function objectId(
  asset: BytesLike,
  amount: bigint,
  owner: BytesLike,
  createdBy: BytesLike,
  index: number,
): string {
  const parts = [
    asBytes(asset),
    u128be(amount),
    asBytes(owner),
    asBytes(createdBy),
    u32be(index),
  ];
  return toHex(taggedHash(OBJECT_DOMAIN, parts));
}

/**
 * Derive an asset-class id: `taggedHash("UVO/1.0 asset-class", ...)`.
 *
 * Parts, in order: the symbol as UTF-8 bytes, `decimals` as a single byte, the
 * issuer id (32 bytes, or 32 zero bytes when `issuer` is `null`) and the domain
 * id (32 bytes). Returns lowercase hex.
 */
export function assetClassId(
  symbol: string,
  decimals: number,
  issuer: BytesLike | null,
  domain: BytesLike,
): string {
  if (!Number.isInteger(decimals) || decimals < 0 || decimals > 0xff) {
    throw new RangeError('decimals must fit in a single byte');
  }
  const issuerBytes = issuer === null ? new Uint8Array(32) : asBytes(issuer);
  const parts = [utf8.encode(symbol), Uint8Array.of(decimals), issuerBytes, asBytes(domain)];
  return toHex(taggedHash(ASSET_CLASS_DOMAIN, parts));
}
