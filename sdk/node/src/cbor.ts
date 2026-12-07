/**
 * Canonical CBOR codec for UVO (the deterministic CBOR profile of UVO-0002).
 *
 * A UVO signature is taken over these bytes and a state commitment is derived
 * from them, so the codec is strict on BOTH ends: the encoder can only produce
 * the single canonical byte string for a value, and the decoder refuses
 * anything that is not already canonical.
 *
 * It is a faithful port of the independent implementation the differential
 * conformance harness runs
 * (`conformance/implementations/independent-js/run.mjs`) and agrees with it
 * byte-for-byte on the frozen vectors.
 *
 * Enforced rules (RFC 8949 section 4.2.1): shortest-form integer heads, definite
 * lengths only, map keys unique and sorted by their encoded bytes (strictly
 * ascending), a large quantity as tag 2 (positive bignum) only above `u64` max,
 * minimal and with no leading zero byte and at most 16 payload bytes, no floats,
 * no negative integers, no tags other than 2, no indefinite items, no reserved
 * additional-information values and no trailing bytes after the top-level value.
 */

import { createHash } from 'node:crypto';

/** The largest value a single CBOR unsigned-integer head can hold. */
export const U64_MAX = 0xffffffffffffffffn;
/** The largest exact quantity UVO supports. */
export const U128_MAX = (1n << 128n) - 1n;

/** Base class for every canonical-CBOR error raised by this module. */
export class CborError extends Error {}
/** The input is not well-formed CBOR at all (truncated, reserved, ...). */
export class Malformed extends CborError {}
/** The input is well-formed CBOR but not in the canonical form UVO requires. */
export class NonCanonical extends CborError {}

/**
 * The value model: a tagged union that mirrors the conformance vectors. Integers
 * are `bigint` (never `number`), byte strings are `Uint8Array`, and a map is an
 * ordered list of key/value pairs so that non-text keys round-trip.
 */
export type CborValue =
  | { t: 'uint'; v: bigint }
  | { t: 'bytes'; v: Uint8Array }
  | { t: 'text'; v: string }
  | { t: 'bool'; v: boolean }
  | { t: 'null' }
  | { t: 'array'; v: CborValue[] }
  | { t: 'map'; v: Array<[CborValue, CborValue]> };

const MAJOR_UINT = 0;
const MAJOR_BYTES = 2;
const MAJOR_TEXT = 3;
const MAJOR_ARRAY = 4;
const MAJOR_MAP = 5;
const MAJOR_TAG = 6;
const TAG_POSITIVE_BIGNUM = 2;
const SIMPLE_FALSE = 0xf4;
const SIMPLE_TRUE = 0xf5;
const SIMPLE_NULL = 0xf6;

const utf8 = new TextDecoder('utf-8', { fatal: true });

/** Return the 32-byte SHA-256 digest of `data`. */
export function sha256(data: Uint8Array): Uint8Array {
  return new Uint8Array(createHash('sha256').update(data).digest());
}

/** Encode `bytes` as a lowercase hex string. */
export function toHex(bytes: Uint8Array): string {
  let out = '';
  for (const byte of bytes) out += byte.toString(16).padStart(2, '0');
  return out;
}

/** Decode a hex string (either case) into bytes. */
export function fromHex(hex: string): Uint8Array {
  const clean = hex.trim();
  if (clean.length % 2 !== 0) throw new CborError(`hex string has an odd length (${clean.length})`);
  const out = new Uint8Array(clean.length / 2);
  for (let i = 0; i < out.length; i += 1) {
    const byte = Number.parseInt(clean.slice(i * 2, i * 2 + 2), 16);
    if (Number.isNaN(byte)) throw new CborError(`invalid hex at offset ${i * 2}`);
    out[i] = byte;
  }
  return out;
}

/** The minimal big-endian byte string for a positive integer (no leading zero). */
function minimalBytes(value: bigint): Uint8Array {
  let v = value;
  const out: number[] = [];
  while (v > 0n) {
    out.unshift(Number(v & 0xffn));
    v >>= 8n;
  }
  return Uint8Array.from(out);
}

/** Compare two byte strings in unsigned lexicographic order. */
function compareBytes(a: Uint8Array, b: Uint8Array): number {
  const shared = Math.min(a.length, b.length);
  for (let i = 0; i < shared; i += 1) {
    if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
  }
  if (a.length === b.length) return 0;
  return a.length < b.length ? -1 : 1;
}

/** A growable buffer that can only write the canonical form of a value. */
export class Encoder {
  private bytes: number[] = [];

  /** Write a major-type header using the shortest form. */
  head(major: number, value: number | bigint): void {
    const v = BigInt(value);
    if (v < 0n) throw new CborError('a CBOR header value must be non-negative');
    const prefix = BigInt(major) << 5n;
    if (v < 24n) this.bytes.push(Number(prefix | v));
    else if (v <= 0xffn) this.bytes.push(Number(prefix | 24n), Number(v));
    else if (v <= 0xffffn) {
      this.bytes.push(Number(prefix | 25n));
      this.pushUint(v, 2);
    } else if (v <= 0xffffffffn) {
      this.bytes.push(Number(prefix | 26n));
      this.pushUint(v, 4);
    } else if (v <= U64_MAX) {
      this.bytes.push(Number(prefix | 27n));
      this.pushUint(v, 8);
    } else {
      throw new CborError('integer too large for a CBOR header');
    }
  }

  /** Write an unsigned integer (major type 0). */
  uint(value: number | bigint): void {
    this.head(MAJOR_UINT, value);
  }

  /** Write a quantity: a plain integer, or a minimal tag-2 bignum above `u64`. */
  quantity(value: number | bigint): void {
    const v = BigInt(value);
    if (v < 0n) throw new CborError('a quantity must be non-negative');
    if (v <= U64_MAX) {
      this.uint(v);
      return;
    }
    this.head(MAJOR_TAG, TAG_POSITIVE_BIGNUM);
    const body = minimalBytes(v);
    this.head(MAJOR_BYTES, body.length);
    for (const byte of body) this.bytes.push(byte);
  }

  /** Write a byte string (major type 2). */
  bytesOf(value: Uint8Array): void {
    this.head(MAJOR_BYTES, value.length);
    for (const byte of value) this.bytes.push(byte);
  }

  /** Write a UTF-8 text string (major type 3). */
  text(value: string): void {
    const data = new TextEncoder().encode(value);
    this.head(MAJOR_TEXT, data.length);
    for (const byte of data) this.bytes.push(byte);
  }

  /** Write an array header (major type 4) for `length` items. */
  array(length: number): void {
    this.head(MAJOR_ARRAY, length);
  }

  /** Write a map header (major type 5) for `length` pairs. */
  map(length: number): void {
    this.head(MAJOR_MAP, length);
  }

  /** Write `false` / `true`. */
  bool(value: boolean): void {
    this.bytes.push(value ? SIMPLE_TRUE : SIMPLE_FALSE);
  }

  /** Write `null`. */
  null(): void {
    this.bytes.push(SIMPLE_NULL);
  }

  /** Append already-encoded bytes verbatim (used to place a sorted map key). */
  writeRaw(data: Uint8Array): void {
    for (const byte of data) this.bytes.push(byte);
  }

  /** Return the encoded bytes. */
  out(): Uint8Array {
    return Uint8Array.from(this.bytes);
  }

  private pushUint(value: bigint, size: number): void {
    for (let i = size - 1; i >= 0; i -= 1) {
      this.bytes.push(Number((value >> BigInt(8 * i)) & 0xffn));
    }
  }
}

/** A strict decoder over an immutable byte string; it never normalises. */
export class Decoder {
  pos = 0;
  readonly data: Uint8Array;

  constructor(data: Uint8Array) {
    this.data = data;
  }

  private byte(): number {
    if (this.pos >= this.data.length) throw new Malformed('unexpected end of input');
    return this.data[this.pos++];
  }

  private take(count: number): Uint8Array {
    if (this.pos + count > this.data.length) throw new Malformed('unexpected end of input');
    const out = this.data.subarray(this.pos, this.pos + count);
    this.pos += count;
    return out;
  }

  private readUint(size: number): bigint {
    let out = 0n;
    for (const byte of this.take(size)) out = (out << 8n) | BigInt(byte);
    return out;
  }

  /** Read a major-type header, enforcing the shortest form. */
  head(): { major: number; value: bigint } {
    const initial = this.byte();
    const major = initial >> 5;
    const additional = initial & 0x1f;
    let value: bigint;
    if (additional <= 23) {
      value = BigInt(additional);
    } else if (additional === 24) {
      value = BigInt(this.byte());
      if (value < 24n) throw new NonCanonical('non-shortest integer encoding');
    } else if (additional === 25) {
      value = this.readUint(2);
      if (value <= 0xffn) throw new NonCanonical('non-shortest integer encoding');
    } else if (additional === 26) {
      value = this.readUint(4);
      if (value <= 0xffffn) throw new NonCanonical('non-shortest integer encoding');
    } else if (additional === 27) {
      value = this.readUint(8);
      if (value <= 0xffffffffn) throw new NonCanonical('non-shortest integer encoding');
    } else if (additional <= 30) {
      throw new Malformed('reserved additional information');
    } else {
      throw new NonCanonical('indefinite-length item');
    }
    return { major, value };
  }

  /** Read an unsigned integer (major type 0). */
  uint(): bigint {
    const { major, value } = this.head();
    if (major !== MAJOR_UINT) throw new Malformed('expected an unsigned integer');
    return value;
  }

  /** Read a quantity: a plain integer, or a canonical tag-2 bignum above `u64`. */
  quantity(): bigint {
    if (this.pos < this.data.length && (this.data[this.pos] >> 5) === MAJOR_TAG) {
      const { major, value } = this.head();
      if (major !== MAJOR_TAG || value !== BigInt(TAG_POSITIVE_BIGNUM)) {
        throw new Malformed('only tag 2 is allowed');
      }
      const body = this.bytesOf();
      if (body.length === 0) throw new NonCanonical('zero bignum must be a plain integer');
      if (body[0] === 0) throw new NonCanonical('bignum with a leading zero byte');
      if (body.length > 16) throw new Malformed('quantity exceeds 128 bits');
      let out = 0n;
      for (const byte of body) out = (out << 8n) | BigInt(byte);
      if (out <= U64_MAX) throw new NonCanonical('bignum used for a u64 value');
      return out;
    }
    return this.uint();
  }

  /** Read a byte string (major type 2). */
  bytesOf(): Uint8Array {
    const { major, value } = this.head();
    if (major !== MAJOR_BYTES) throw new Malformed('expected a byte string');
    return this.take(Number(value));
  }

  /** Read a UTF-8 text string (major type 3). */
  text(): string {
    const { major, value } = this.head();
    if (major !== MAJOR_TEXT) throw new Malformed('expected a text string');
    try {
      return utf8.decode(this.take(Number(value)));
    } catch {
      throw new Malformed('text is not valid UTF-8');
    }
  }

  /** Read an array header (major type 4); returns the item count. */
  array(): number {
    const { major, value } = this.head();
    if (major !== MAJOR_ARRAY) throw new Malformed('expected an array');
    return Number(value);
  }

  /** Read a map header (major type 5); returns the pair count. */
  map(): number {
    const { major, value } = this.head();
    if (major !== MAJOR_MAP) throw new Malformed('expected a map');
    return Number(value);
  }

  /** Refuse any bytes left after the top-level value. */
  finish(): void {
    if (this.pos !== this.data.length) {
      throw new NonCanonical('trailing bytes after the top-level value');
    }
  }
}

function decodeInner(d: Decoder): CborValue {
  if (d.pos >= d.data.length) throw new Malformed('unexpected end of input');
  const peek = d.data[d.pos];
  const major = peek >> 5;

  if (major === MAJOR_UINT) return { t: 'uint', v: d.uint() };
  if (major === 1) throw new Malformed('negative integers are not allowed');
  if (major === MAJOR_BYTES) return { t: 'bytes', v: d.bytesOf() };
  if (major === MAJOR_TEXT) return { t: 'text', v: d.text() };
  if (major === MAJOR_ARRAY) {
    const count = d.array();
    const items: CborValue[] = [];
    for (let i = 0; i < count; i += 1) items.push(decodeInner(d));
    return { t: 'array', v: items };
  }
  if (major === MAJOR_MAP) {
    const count = d.map();
    const pairs: Array<[CborValue, CborValue]> = [];
    let previous: Uint8Array | null = null;
    for (let i = 0; i < count; i += 1) {
      const start = d.pos;
      const key = decodeInner(d);
      const keyBytes = d.data.subarray(start, d.pos);
      if (previous !== null && compareBytes(keyBytes, previous) <= 0) {
        throw new NonCanonical('map keys are not strictly ascending');
      }
      previous = keyBytes;
      pairs.push([key, decodeInner(d)]);
    }
    return { t: 'map', v: pairs };
  }
  if (major === MAJOR_TAG) return { t: 'uint', v: d.quantity() };

  if (peek === SIMPLE_FALSE) {
    d.pos += 1;
    return { t: 'bool', v: false };
  }
  if (peek === SIMPLE_TRUE) {
    d.pos += 1;
    return { t: 'bool', v: true };
  }
  if (peek === SIMPLE_NULL) {
    d.pos += 1;
    return { t: 'null' };
  }
  throw new Malformed('unsupported simple value');
}

/** Strictly decode exactly one canonical CBOR value; refuse anything else. */
export function decode(data: Uint8Array): CborValue {
  const decoder = new Decoder(data);
  const value = decodeInner(decoder);
  decoder.finish();
  return value;
}

function write(encoder: Encoder, node: CborValue): void {
  switch (node.t) {
    case 'uint':
      encoder.quantity(node.v);
      return;
    case 'bytes':
      encoder.bytesOf(node.v);
      return;
    case 'text':
      encoder.text(node.v);
      return;
    case 'bool':
      encoder.bool(node.v);
      return;
    case 'null':
      encoder.null();
      return;
    case 'array':
      encoder.array(node.v.length);
      for (const item of node.v) write(encoder, item);
      return;
    case 'map': {
      const entries = node.v.map(
        ([key, value]) => [encode(key), value] as [Uint8Array, CborValue],
      );
      entries.sort((a, b) => compareBytes(a[0], b[0]));
      for (let i = 1; i < entries.length; i += 1) {
        if (compareBytes(entries[i][0], entries[i - 1][0]) === 0) {
          throw new NonCanonical('duplicate map key');
        }
      }
      encoder.map(entries.length);
      for (const [keyBytes, value] of entries) {
        encoder.writeRaw(keyBytes);
        write(encoder, value);
      }
      return;
    }
  }
}

/** Return the single canonical byte string for `value`. */
export function encode(value: CborValue): Uint8Array {
  const encoder = new Encoder();
  write(encoder, value);
  return encoder.out();
}
