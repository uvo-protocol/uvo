#!/usr/bin/env node
// UVO — an INDEPENDENT implementation of the deterministic core and the
// canonical codec, written from the specification with no Rust and importing no
// `uvo-*` crate. It exists to satisfy the rule that a standard with one
// implementation is not a standard: the differential harness runs it against
// the same frozen vectors as the Rust reference, and both must agree.
//
// It implements, from scratch:
//   * canonical CBOR (RFC 8949 §4.2.1) — encode and a strict decoder,
//   * the transaction identifier and every id derivation the spec fixes,
//   * the economic engine F(S, T) = S' with the same rejection codes.
//
// Convention: every identifier is a lowercase hex string in the model and is
// turned into bytes only inside the encoders. That keeps comparisons exact with
// `===` and avoids Buffer identity pitfalls.
//
// Usage: node run.mjs <vector-file>

import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';

const hex = (b) => Buffer.from(b).toString('hex');
const buf = (h) => Buffer.from(h, 'hex');

// --------------------------------------------------------------------------
// Hashing and id derivation
// --------------------------------------------------------------------------

const sha256 = (bytes) => createHash('sha256').update(bytes).digest();

/// sha256( u64be(len(domain)) || domain || for each part: u64be(len(part)) || part )
function taggedHash(domain, parts) {
  const chunks = [u64be(domain.length), Buffer.from(domain)];
  for (const part of parts) {
    const p = Buffer.isBuffer(part) ? part : Buffer.from(part);
    chunks.push(u64be(p.length), p);
  }
  return sha256(Buffer.concat(chunks));
}

const hexHash = (...args) => hex(taggedHash(...args));

function u64be(value) {
  const out = Buffer.alloc(8);
  out.writeBigUInt64BE(BigInt(value));
  return out;
}
function u32be(value) {
  const out = Buffer.alloc(4);
  out.writeUInt32BE(value >>> 0);
  return out;
}
function u128be(value) {
  const out = Buffer.alloc(16);
  let v = BigInt(value);
  for (let i = 15; i >= 0; i -= 1) {
    out[i] = Number(v & 0xffn);
    v >>= 8n;
  }
  return out;
}
function minimalBytes(value) {
  let v = BigInt(value);
  const bytes = [];
  while (v > 0n) {
    bytes.unshift(Number(v & 0xffn));
    v >>= 8n;
  }
  return Buffer.from(bytes);
}

const entityOf = (name) => hex(sha256(Buffer.from(`UVO/scenario/entity/${name}`, 'utf8')));
const deviceOf = (name) => hex(sha256(Buffer.from(`UVO/scenario/device/${name}`, 'utf8')));
const rootOf = (name) => hex(sha256(Buffer.from(`UVO/scenario/root/${name}`, 'utf8')));

function assetId(symbol, decimals, issuerHex, domainHex) {
  const issuer = issuerHex ? buf(issuerHex) : Buffer.alloc(32);
  return hexHash('UVO/1.0 asset-class', [
    Buffer.from(symbol, 'utf8'),
    Buffer.from([decimals]),
    issuer,
    buf(domainHex),
  ]);
}

function objectId(assetHex, amount, ownerHex, createdByHex, index) {
  return hexHash('UVO/1.0 object', [
    buf(assetHex),
    u128be(amount),
    buf(ownerHex),
    buf(createdByHex),
    u32be(index),
  ]);
}

function lockIdOf(objectHexes, holderHex, reason, nonce) {
  const parts = objectHexes.map(buf);
  parts.push(buf(holderHex), Buffer.from(reason, 'utf8'), u64be(nonce));
  return hexHash('UVO/1.0 lock', parts);
}

// Derives the attestation id from the statement it records, following the same
// tagged-hash house style as `lockIdOf`: sha256 over u64be(len(tag)) || tag then
// u64be(len(part)) || part for each part. The digest is used as its raw 32 bytes
// (the model carries it as a lowercase hex string), so the id is a pure function
// of (attester, subject, digest).
function attestationIdOf(attesterHex, subjectHex, digestHex) {
  return hexHash('UVO/1.0 attestation', [buf(attesterHex), buf(subjectHex), buf(digestHex)]);
}

// --------------------------------------------------------------------------
// Canonical CBOR
// --------------------------------------------------------------------------

class Encoder {
  constructor() {
    this.bytes = [];
  }
  head(major, value) {
    const v = BigInt(value);
    const m = BigInt(major) << 5n;
    if (v < 24n) this.bytes.push(Number(m | v));
    else if (v <= 0xffn) this.bytes.push(Number(m | 24n), Number(v));
    else if (v <= 0xffffn) {
      this.bytes.push(Number(m | 25n));
      const b = Buffer.alloc(2);
      b.writeUInt16BE(Number(v));
      this.bytes.push(...b);
    } else if (v <= 0xffffffffn) {
      this.bytes.push(Number(m | 26n));
      const b = Buffer.alloc(4);
      b.writeUInt32BE(Number(v));
      this.bytes.push(...b);
    } else {
      this.bytes.push(Number(m | 27n), ...u64be(v));
    }
  }
  uint(v) {
    this.head(0, v);
  }
  quantity(v) {
    if (BigInt(v) <= 0xffffffffffffffffn) this.uint(v);
    else {
      this.head(6, 2);
      const bytes = minimalBytes(v);
      this.head(2, bytes.length);
      this.bytes.push(...bytes);
    }
  }
  bytesOf(value) {
    const b = Buffer.isBuffer(value) ? value : buf(value);
    this.head(2, b.length);
    this.bytes.push(...b);
  }
  text(str) {
    const u8 = Buffer.from(str, 'utf8');
    this.head(3, u8.length);
    this.bytes.push(...u8);
  }
  array(n) {
    this.head(4, n);
  }
  map(n) {
    this.head(5, n);
  }
  bool(v) {
    this.bytes.push(v ? 0xf5 : 0xf4);
  }
  null() {
    this.bytes.push(0xf6);
  }
  out() {
    return Buffer.from(this.bytes);
  }
}

class Decoder {
  constructor(bytes) {
    this.bytes = bytes;
    this.pos = 0;
  }
  byte() {
    if (this.pos >= this.bytes.length) throw new Error('unexpected end of input');
    return this.bytes[this.pos++];
  }
  head() {
    const initial = this.byte();
    const major = initial >> 5;
    const additional = initial & 0x1f;
    let value;
    if (additional <= 23) value = BigInt(additional);
    else if (additional === 24) {
      value = BigInt(this.byte());
      if (value < 24n) throw new Error('non-shortest integer encoding');
    } else if (additional === 25) {
      value = BigInt(this.bytes.readUInt16BE(this.pos));
      this.pos += 2;
      if (value <= 0xffn) throw new Error('non-shortest integer encoding');
    } else if (additional === 26) {
      value = BigInt(this.bytes.readUInt32BE(this.pos));
      this.pos += 4;
      if (value <= 0xffffn) throw new Error('non-shortest integer encoding');
    } else if (additional === 27) {
      value = this.bytes.readBigUInt64BE(this.pos);
      this.pos += 8;
      if (value <= 0xffffffffn) throw new Error('non-shortest integer encoding');
    } else if (additional >= 28 && additional <= 30) {
      throw new Error('reserved additional information');
    } else {
      throw new Error('indefinite-length item');
    }
    return { major, value };
  }
  slice(n) {
    if (this.pos + n > this.bytes.length) throw new Error('unexpected end of input');
    const out = this.bytes.subarray(this.pos, this.pos + n);
    this.pos += n;
    return out;
  }
  uint() {
    const { major, value } = this.head();
    if (major !== 0) throw new Error('expected an unsigned integer');
    return value;
  }
  quantity() {
    if (this.bytes[this.pos] >> 5 === 6) {
      const { major, value } = this.head();
      if (major !== 6 || value !== 2n) throw new Error('only tag 2 is allowed');
      const b = this.bytesOf();
      if (b.length === 0) throw new Error('zero bignum must be a plain integer');
      if (b[0] === 0) throw new Error('bignum with a leading zero byte');
      if (b.length > 16) throw new Error('quantity exceeds 128 bits');
      let out = 0n;
      for (const byte of b) out = (out << 8n) | BigInt(byte);
      if (out <= 0xffffffffffffffffn) throw new Error('bignum used for a u64 value');
      return out;
    }
    return this.uint();
  }
  bytesOf() {
    const { major, value } = this.head();
    if (major !== 2) throw new Error('expected a byte string');
    return this.slice(Number(value));
  }
  text() {
    const { major, value } = this.head();
    if (major !== 3) throw new Error('expected a text string');
    return this.slice(Number(value)).toString('utf8');
  }
  array() {
    const { major, value } = this.head();
    if (major !== 4) throw new Error('expected an array');
    return Number(value);
  }
  map() {
    const { major, value } = this.head();
    if (major !== 5) throw new Error('expected a map');
    return Number(value);
  }
  finish() {
    if (this.pos !== this.bytes.length) throw new Error('trailing bytes');
  }
}

function decodeValue(bytes) {
  const d = new Decoder(bytes);
  const value = decodeValueInner(d);
  d.finish();
  return value;
}

function decodeValueInner(d) {
  const peek = d.bytes[d.pos];
  if (peek === undefined) throw new Error('unexpected end of input');
  const major = peek >> 5;
  if (major === 0) return { t: 'uint', v: d.uint() };
  if (major === 2) return { t: 'bytes', v: d.bytesOf() };
  if (major === 3) return { t: 'text', v: d.text() };
  if (major === 4) {
    const n = d.array();
    const items = [];
    for (let i = 0; i < n; i += 1) items.push(decodeValueInner(d));
    return { t: 'array', v: items };
  }
  if (major === 5) {
    const n = d.map();
    const pairs = [];
    let last = null;
    for (let i = 0; i < n; i += 1) {
      const start = d.pos;
      const key = decodeValueInner(d);
      const keyBytes = d.bytes.subarray(start, d.pos);
      if (last && Buffer.compare(keyBytes, last) <= 0) throw new Error('map keys are not strictly ascending');
      last = Buffer.from(keyBytes);
      pairs.push([key, decodeValueInner(d)]);
    }
    return { t: 'map', v: pairs };
  }
  if (major === 6) return { t: 'uint', v: d.quantity() };
  if (peek === 0xf4) {
    d.byte();
    return { t: 'bool', v: false };
  }
  if (peek === 0xf5) {
    d.byte();
    return { t: 'bool', v: true };
  }
  if (peek === 0xf6) {
    d.byte();
    return { t: 'null' };
  }
  throw new Error('unsupported simple value');
}

// --------------------------------------------------------------------------
// Transaction encoding (must byte-match the Rust reference: the id depends on it)
// --------------------------------------------------------------------------

const KIND = { Issue: 0, Transfer: 1, Delegate: 2, RevokeMandate: 3, BindIdentity: 4, Lock: 5, Unlock: 6, Burn: 7, Consume: 8, Redeem: 9, Exchange: 10, Lease: 11, Pledge: 12, Lend: 13, Attest: 14, Prove: 15 };

function encRecipient(e, r) {
  if (r.kind === 'any') {
    e.map(1);
    e.uint(1);
    e.uint(0);
  } else {
    e.map(2);
    e.uint(1);
    e.uint(r.kind === 'only' ? 1 : 2);
    e.uint(2);
    e.array(r.list.length);
    for (const id of r.list) e.bytesOf(id);
  }
}

function encMandate(e, m) {
  e.map(12);
  e.uint(1);
  e.bytesOf(m.principal);
  e.uint(2);
  e.bytesOf(m.delegate);
  e.uint(3);
  e.array(m.permissions.length);
  for (const p of m.permissions) e.uint(p);
  e.uint(4);
  if (m.limit === null) e.null();
  else e.quantity(m.limit);
  e.uint(5);
  if (m.asset === null) e.null();
  else e.bytesOf(m.asset);
  e.uint(6);
  e.bytesOf(m.domain);
  e.uint(7);
  encRecipient(e, m.recipients);
  e.uint(8);
  e.uint(m.validFrom);
  e.uint(9);
  if (m.expiresAt === null) e.null();
  else e.uint(m.expiresAt);
  e.uint(10);
  e.uint(m.nonce);
  e.uint(11);
  e.bool(m.delegatable);
  e.uint(12);
  if (m.parent === null) e.null();
  else e.bytesOf(m.parent);
}

function encTxBody(e, body) {
  switch (body.kind) {
    case 'Issue':
      e.map(4);
      e.uint(1);
      e.uint(KIND.Issue);
      e.uint(2);
      e.bytesOf(body.asset);
      e.uint(3);
      e.bytesOf(body.to);
      e.uint(4);
      e.quantity(body.amount);
      break;
    case 'Transfer':
      e.map(4);
      e.uint(1);
      e.uint(KIND.Transfer);
      e.uint(2);
      e.array(body.inputs.length);
      for (const id of body.inputs) e.bytesOf(id);
      e.uint(3);
      e.array(body.outputs.length);
      for (const o of body.outputs) {
        e.map(2);
        e.uint(1);
        e.bytesOf(o.to);
        e.uint(2);
        e.quantity(o.amount);
      }
      e.uint(4);
      if (body.memo === null || body.memo === undefined) e.null();
      else e.text(body.memo);
      break;
    case 'Delegate':
      e.map(2);
      e.uint(1);
      e.uint(KIND.Delegate);
      e.uint(2);
      encMandate(e, body.mandate);
      break;
    case 'RevokeMandate':
      e.map(3);
      e.uint(1);
      e.uint(KIND.RevokeMandate);
      e.uint(2);
      e.bytesOf(body.mandate);
      e.uint(3);
      if (body.reason === null || body.reason === undefined) e.null();
      else e.text(body.reason);
      break;
    case 'BindIdentity':
      e.map(5);
      e.uint(1);
      e.uint(KIND.BindIdentity);
      e.uint(2);
      e.bytesOf(body.identity);
      e.uint(3);
      e.bytesOf(body.root);
      e.uint(4);
      e.array(body.devices.length);
      for (const d of body.devices) e.bytesOf(d);
      e.uint(5);
      e.bool(body.viaRecovery);
      break;
    case 'Lock':
      e.map(4);
      e.uint(1);
      e.uint(KIND.Lock);
      e.uint(2);
      e.array(body.objects.length);
      for (const id of body.objects) e.bytesOf(id);
      e.uint(3);
      e.text(body.reason);
      e.uint(4);
      if (body.expiresAt === null) e.null();
      else e.uint(body.expiresAt);
      break;
    case 'Unlock':
      e.map(2);
      e.uint(1);
      e.uint(KIND.Unlock);
      e.uint(2);
      e.bytesOf(body.lock);
      break;
    case 'Burn':
    case 'Consume':
    case 'Redeem':
      e.map(2);
      e.uint(1);
      e.uint(KIND[body.kind]);
      e.uint(2);
      e.array(body.objects.length);
      for (const id of body.objects) e.bytesOf(id);
      break;
    case 'Exchange':
      e.map(5);
      e.uint(1);
      e.uint(KIND.Exchange);
      e.uint(2);
      e.array(body.legA.inputs.length);
      for (const id of body.legA.inputs) e.bytesOf(id);
      e.uint(3);
      e.array(body.legA.outputs.length);
      for (const o of body.legA.outputs) {
        e.map(2);
        e.uint(1);
        e.bytesOf(o.to);
        e.uint(2);
        e.quantity(o.amount);
      }
      e.uint(4);
      e.array(body.legB.inputs.length);
      for (const id of body.legB.inputs) e.bytesOf(id);
      e.uint(5);
      e.array(body.legB.outputs.length);
      for (const o of body.legB.outputs) {
        e.map(2);
        e.uint(1);
        e.bytesOf(o.to);
        e.uint(2);
        e.quantity(o.amount);
      }
      break;
    case 'Lease':
      e.map(4);
      e.uint(1);
      e.uint(KIND.Lease);
      e.uint(2);
      e.bytesOf(body.object);
      e.uint(3);
      e.bytesOf(body.lessee);
      e.uint(4);
      e.uint(body.expiresAt);
      break;
    case 'Pledge':
      e.map(3);
      e.uint(1);
      e.uint(KIND.Pledge);
      e.uint(2);
      e.bytesOf(body.object);
      e.uint(3);
      e.bytesOf(body.pledgee);
      break;
    case 'Lend':
      e.map(4);
      e.uint(1);
      e.uint(KIND.Lend);
      e.uint(2);
      e.bytesOf(body.object);
      e.uint(3);
      e.bytesOf(body.borrower);
      e.uint(4);
      e.uint(body.due);
      break;
    case 'Attest':
      e.map(4);
      e.uint(1);
      e.uint(KIND.Attest);
      e.uint(2);
      e.bytesOf(body.attester);
      e.uint(3);
      e.bytesOf(body.subject);
      e.uint(4);
      e.bytesOf(body.digest);
      break;
    case 'Prove':
      e.map(2);
      e.uint(1);
      e.uint(KIND.Prove);
      e.uint(2);
      e.bytesOf(body.attestation);
      break;
    default:
      throw new Error(`unknown body kind ${body.kind}`);
  }
}

/// The transaction identifier: sha256 over the canonical body.
function txIdOf(tx) {
  const e = new Encoder();
  e.map(6);
  e.uint(1);
  e.bytesOf(tx.domain);
  e.uint(2);
  e.bytesOf(tx.chain);
  e.uint(3);
  e.uint(tx.timestamp);
  e.uint(4);
  e.uint(tx.nonce);
  e.uint(5);
  encTxBody(e, tx.body);
  e.uint(6);
  e.array(tx.signers.length);
  for (const s of tx.signers) {
    e.array(2);
    e.bytesOf(s.identity);
    e.bytesOf(s.device);
  }
  return hex(sha256(e.out()));
}

function mandateIdOf(m) {
  const e = new Encoder();
  encMandate(e, m);
  return hex(sha256(e.out()));
}

// --------------------------------------------------------------------------
// The engine (F(S, T) = S')
// --------------------------------------------------------------------------

const PERM = { Transfer: 0, Issue: 1, Delegate: 2, RevokeMandate: 3, BindIdentity: 4, Lock: 5, Unlock: 6 };

class State {
  constructor(domain) {
    this.domain = domain;
    this.objects = new Map();
    this.assets = new Map();
    this.identities = new Map();
    this.mandates = new Map();
    this.mandateSpent = new Map();
    this.revoked = new Set();
    this.locks = new Map();
    this.loans = new Map();
    this.attestations = new Map();
    this.applied = new Set();
  }
  clone() {
    const s = new State(this.domain);
    for (const [k, v] of this.objects) s.objects.set(k, { ...v });
    for (const [k, v] of this.assets) s.assets.set(k, { ...v });
    for (const [k, v] of this.identities) s.identities.set(k, { ...v, devices: [...v.devices] });
    for (const [k, v] of this.mandates) s.mandates.set(k, v);
    for (const [k, v] of this.mandateSpent) s.mandateSpent.set(k, v);
    for (const k of this.revoked) s.revoked.add(k);
    for (const [k, v] of this.locks) s.locks.set(k, { ...v, objects: [...v.objects] });
    for (const [k, v] of this.loans) s.loans.set(k, { ...v });
    for (const [k, v] of this.attestations) s.attestations.set(k, { ...v });
    for (const k of this.applied) s.applied.add(k);
    return s;
  }
  balanceOf(owner, asset) {
    let total = 0n;
    for (const o of this.objects.values()) {
      if (o.owner === owner && o.asset === asset && o.state === 0) total += o.amount;
    }
    return total;
  }
  totalSupply(asset) {
    let total = 0n;
    for (const o of this.objects.values()) {
      if (o.asset === asset && o.state === 0) total += o.amount;
    }
    return total;
  }
}

class Rejection extends Error {
  constructor(code, detail) {
    super(detail);
    this.code = code;
    this.detail = detail;
  }
}
const reject = (code, detail) => {
  throw new Rejection(code, detail);
};

const trusted = (state, identity, device) => {
  const snap = state.identities.get(identity);
  return Boolean(snap) && snap.devices.includes(device);
};
const identityAuthorised = (state, identity, signers) =>
  signers.some((s) => s.identity === identity && trusted(state, identity, s.device));
const hasTransfer = (m) => m.permissions.includes(PERM.Transfer);

function evaluate(m, request, spent) {
  if (m.domain !== request.domain) return 'DomainMismatch';
  if (m.principal !== request.principal) return 'PrincipalMismatch';
  if (m.delegate !== request.delegate) return 'NotDelegated';
  if (!m.permissions.includes(request.permission)) return 'PermissionNotGranted';
  if (request.now < m.validFrom) return 'NotYetValid';
  if (m.expiresAt !== null && request.now >= m.expiresAt) return 'Expired';
  if (request.amount > 0n) {
    if (m.asset !== null && m.asset !== request.asset) return 'AssetNotAllowed';
    const r = m.recipients;
    if (r.kind === 'only' && !r.list.includes(request.recipient)) return 'RecipientNotAllowed';
    if (r.kind === 'not' && r.list.includes(request.recipient)) return 'RecipientNotAllowed';
    if (m.limit !== null && spent + request.amount > m.limit) return 'LimitExceeded';
  }
  return null;
}

function apply(state, tx, auth) {
  if (tx.domain !== state.domain) reject('DomainMismatch', 'domain mismatch');
  const id = txIdOf(tx);
  if (state.applied.has(id)) reject('Replay', 'already applied');
  if (tx.signers.length === 0) reject('NoSigner', 'no signers');
  for (const s of tx.signers) {
    if (!auth.has(`${s.identity}:${s.device}`)) reject('SignatureMissing', `no verified signature for ${s.identity}::${s.device}`);
  }
  if (tx.body.kind !== 'BindIdentity') {
    for (const s of tx.signers) {
      if (state.identities.has(s.identity) && !trusted(state, s.identity, s.device)) {
        reject('UntrustedDevice', `device ${s.device} not trusted by ${s.identity}`);
      }
    }
  }
  const next = state.clone();
  const handlers = { Issue: issue, Transfer: transfer, Delegate: delegate, RevokeMandate: revokeMandate, BindIdentity: bindIdentity, Lock: lock, Unlock: unlock, Burn: burn, Consume: consume, Redeem: redeem, Exchange: exchange, Lease: lease, Pledge: pledge, Lend: lend, Attest: attest };
  handlers.Prove = prove;
  handlers[tx.body.kind](state, next, tx, tx.body);
  next.applied.add(id);
  return next;
}

function issue(state, next, tx, body) {
  const cls = state.assets.get(body.asset);
  if (!cls) reject('UnknownAsset', `asset ${body.asset} unknown`);
  if (cls.issuer === null) reject('UnauthorizedIssuance', 'asset has no issuer');
  if (!identityAuthorised(state, cls.issuer, tx.signers)) reject('UnauthorizedIssuance', 'not the issuer');
  if (!state.identities.has(body.to)) reject('UnknownIdentity', 'unknown recipient');
  if (body.amount === 0n) reject('ZeroAmount', 'zero amount');
  const txid = txIdOf(tx);
  const oid = objectId(body.asset, body.amount, body.to, txid, 0);
  next.objects.set(oid, { id: oid, asset: body.asset, amount: body.amount, owner: body.to, lock: null, state: 0, createdBy: txid, index: 0 });
}

function transfer(state, next, tx, body) {
  if (body.inputs.length === 0) reject('EmptyTransfer', 'no inputs');
  let totalIn = 0n;
  let asset = null;
  for (const input of body.inputs) {
    const object = state.objects.get(input);
    if (!object) reject('ObjectNotFound', `object ${input} missing`);
    if (object.state !== 0) reject('DoubleSpend', `object ${input} already spent`);
    if (object.lock !== null) {
      const l = state.locks.get(object.lock);
      const active = !l || l.expiresAt === null || tx.timestamp < l.expiresAt;
      if (active) reject('ObjectLocked', `object ${input} locked`);
    }
    if (asset === null) asset = object.asset;
    else if (asset !== object.asset) reject('AssetClassMismatch', 'mixed asset classes');
    totalIn += object.amount;
  }
  let totalOut = 0n;
  for (const output of body.outputs) {
    if (!state.identities.has(output.to)) reject('UnknownIdentity', 'unknown recipient');
    if (output.amount === 0n) reject('ZeroAmount', 'zero amount');
    totalOut += output.amount;
  }
  if (totalIn !== totalOut) reject('ConservationViolation', `in ${totalIn} != out ${totalOut}`);

  const delegates = new Set(tx.signers.map((s) => s.identity));
  const spentMap = new Map(state.mandateSpent);
  for (const input of body.inputs) {
    const object = state.objects.get(input);
    const owner = object.owner;
    if (identityAuthorised(state, owner, tx.signers)) continue;
    let mandate = null;
    for (const m of state.mandates.values()) {
      if (m.principal === owner && delegates.has(m.delegate) && !state.revoked.has(m.id) && hasTransfer(m)) {
        mandate = m;
        break;
      }
    }
    if (!mandate) reject('NoAuthority', `no signer is owner ${owner} or a delegate`);
    if (!identityAuthorised(state, mandate.delegate, tx.signers)) reject('UntrustedDevice', 'delegate device not trusted');
    let spent = spentMap.get(mandate.id) ?? 0n;
    for (const output of body.outputs) {
      if (output.to === owner) continue;
      const denied = evaluate(
        mandate,
        { permission: PERM.Transfer, principal: owner, delegate: mandate.delegate, asset: object.asset, amount: output.amount, recipient: output.to, domain: tx.domain, now: tx.timestamp },
        spent,
      );
      if (denied) reject('MandateDenied', `mandate denied: ${denied}`);
      spent += output.amount;
    }
    spentMap.set(mandate.id, spent);
  }

  for (const input of body.inputs) {
    const object = next.objects.get(input);
    if (object) object.state = 1;
  }
  const txid = txIdOf(tx);
  body.outputs.forEach((output, index) => {
    const oid = objectId(asset, output.amount, output.to, txid, index);
    next.objects.set(oid, { id: oid, asset, amount: output.amount, owner: output.to, lock: null, state: 0, createdBy: txid, index });
  });
  next.mandateSpent = spentMap;

  // Discharge: a transfer that brings a loaned object home to its lender repays
  // the loan in kind. A transfer mints NEW object ids, so the repayment is matched
  // by the destination and the amount of an output against the spent object (the
  // outputs' asset class is the input asset class -- conservation has already been
  // enforced above), so comparing `to` and `amount` is enough. The repaid loan is
  // discharged: the borrower owes nothing any more. The transfer itself is
  // untouched -- the spent object stays spent and the minted object is a new one.
  for (const loan of state.loans.values()) {
    if (!body.inputs.includes(loan.object)) continue;
    const spent = state.objects.get(loan.object);
    if (!spent) continue;
    if (!body.outputs.some((o) => o.to === loan.lender && o.amount === spent.amount)) continue;
    next.loans.delete(loan.object);
  }
}

function delegate(state, next, tx, body) {
  const m = body.mandate;
  if (!identityAuthorised(state, m.principal, tx.signers)) reject('NoAuthority', 'only the principal may grant');
  if (m.parent !== null) {
    const parent = state.mandates.get(m.parent);
    if (!parent) reject('MandateMissing', 'parent missing');
    if (state.revoked.has(parent.id)) reject('MandateRevoked', 'parent revoked');
    if (parent.delegate !== m.principal) reject('NoAuthority', 'sub-mandate principal must be the parent delegate');
    if (!parent.delegatable) reject('NoAuthority', 'parent not delegatable');
    for (const p of m.permissions) if (!parent.permissions.includes(p)) reject('SubMandateAmplification', 'permission amplification');
    if (m.limit !== null && (parent.limit === null || m.limit > parent.limit)) reject('SubMandateAmplification', 'limit amplification');
    if (parent.expiresAt !== null && (m.expiresAt === null || m.expiresAt > parent.expiresAt)) reject('SubMandateAmplification', 'expiry amplification');
  }
  next.mandates.set(m.id, m);
  if (!next.mandateSpent.has(m.id)) next.mandateSpent.set(m.id, 0n);
}

function revokeMandate(state, next, tx, body) {
  const m = state.mandates.get(body.mandate);
  if (!m) reject('MandateMissing', 'mandate missing');
  if (!identityAuthorised(state, m.principal, tx.signers)) reject('NoAuthority', 'only the principal may revoke');
  next.revoked.add(m.id);
}

function bindIdentity(state, next, tx, body) {
  if (body.devices.length === 0) reject('InvalidIdentityUpdate', 'no devices');
  const existing = state.identities.get(body.identity);
  if (!existing) {
    if (!tx.signers.some((s) => s.identity === body.identity && body.devices.includes(s.device))) {
      reject('InvalidIdentityUpdate', 'founding bind not self-signed');
    }
    next.identities.set(body.identity, { root: body.root, devices: [...body.devices], epoch: 0 });
    return;
  }
  if (existing.root !== body.root) reject('InvalidIdentityUpdate', 'root changed');
  const authorised = body.viaRecovery
    ? tx.signers.some((s) => s.identity === body.identity && body.devices.includes(s.device))
    : tx.signers.some((s) => s.identity === body.identity && existing.devices.includes(s.device));
  if (!authorised) reject('InvalidIdentityUpdate', 'update not authorised');
  next.identities.set(body.identity, { root: body.root, devices: [...body.devices], epoch: existing.epoch + 1 });
}

function lock(state, next, tx, body) {
  if (body.objects.length === 0) reject('ObjectNotFound', 'no objects');
  let holder = null;
  for (const id of body.objects) {
    const object = state.objects.get(id);
    if (!object) reject('ObjectNotFound', 'object missing');
    if (holder === null) holder = object.owner;
    else if (holder !== object.owner) reject('NoAuthority', 'mixed owners');
  }
  if (!identityAuthorised(state, holder, tx.signers)) reject('NoAuthority', 'not the owner');
  const lockId = lockIdOf(body.objects, holder, body.reason, tx.nonce);
  next.locks.set(lockId, { objects: [...body.objects], holder, reason: body.reason, expiresAt: body.expiresAt });
  for (const id of body.objects) {
    const object = next.objects.get(id);
    if (object) object.lock = lockId;
  }
}

function unlock(state, next, tx, body) {
  const l = state.locks.get(body.lock);
  if (!l) reject('LockNotFound', 'lock missing');
  if (!identityAuthorised(state, l.holder, tx.signers)) reject('NotLockOwner', 'not the holder');
  next.locks.delete(body.lock);
  for (const id of l.objects) {
    const object = next.objects.get(id);
    if (object && object.lock === body.lock) object.lock = null;
  }
}

// BURN and CONSUME destroy value. BURN is the issuer's supply act (the mirror
// of ISSUE); CONSUME is the owner's act, exercising the consume right over the
// object. Both mark the covered objects spent, so totalSupply falls.
function resolveDestroyable(state, tx, objects) {
  if (objects.length === 0) reject('ObjectNotFound', 'no objects');
  const resolved = [];
  for (const id of objects) {
    const object = state.objects.get(id);
    if (!object) reject('ObjectNotFound', `object ${id} missing`);
    if (object.state !== 0) reject('DoubleSpend', `object ${id} already spent`);
    if (object.lock !== null) {
      const l = state.locks.get(object.lock);
      const active = !l || l.expiresAt === null || tx.timestamp < l.expiresAt;
      if (active) reject('ObjectLocked', `object ${id} locked`);
    }
    resolved.push(object);
  }
  return resolved;
}

function burn(state, next, tx, body) {
  const resolved = resolveDestroyable(state, tx, body.objects);
  let asset = null;
  for (const object of resolved) {
    if (asset === null) asset = object.asset;
    else if (asset !== object.asset) reject('AssetClassMismatch', 'a burn may only cover one asset class');
  }
  const cls = state.assets.get(asset);
  if (!cls) reject('UnknownAsset', `asset ${asset} unknown`);
  if (cls.issuer === null) reject('UnauthorizedBurn', 'asset has no issuer');
  if (!identityAuthorised(state, cls.issuer, tx.signers)) reject('UnauthorizedBurn', 'not the issuer');
  for (const id of body.objects) {
    const object = next.objects.get(id);
    if (object) object.state = 1;
  }
}

function consume(state, next, tx, body) {
  const resolved = resolveDestroyable(state, tx, body.objects);
  let owner = null;
  for (const object of resolved) {
    if (owner === null) owner = object.owner;
    else if (owner !== object.owner) reject('NoAuthority', 'a consume may only cover one owner');
  }
  if (!identityAuthorised(state, owner, tx.signers)) reject('NoAuthority', 'only the owner may consume');
  for (const id of body.objects) {
    const object = next.objects.get(id);
    if (object) object.state = 1;
  }
}

// REDEEM returns a claim to its issuer. It is a two-sided discharge: the holder
// surrenders (the Redeem right) and the issuer honours it, so BOTH must sign --
// the one rule that distinguishes it from BURN (issuer only) and CONSUME
// (owner only). The class must name an issuer; one class and one owner per
// redemption; the covered objects become spent, so the supply falls.
function redeem(state, next, tx, body) {
  const resolved = resolveDestroyable(state, tx, body.objects);
  let asset = null;
  let owner = null;
  for (const object of resolved) {
    if (asset === null) asset = object.asset;
    else if (asset !== object.asset) reject('AssetClassMismatch', 'a redemption may only cover one asset class');
    if (owner === null) owner = object.owner;
    else if (owner !== object.owner) reject('UnauthorizedRedemption', 'a redemption may only cover one owner');
  }
  const cls = state.assets.get(asset);
  if (!cls) reject('UnknownAsset', `asset ${asset} unknown`);
  if (cls.issuer === null) reject('UnauthorizedRedemption', 'asset has no issuer');
  if (!identityAuthorised(state, owner, tx.signers)) reject('UnauthorizedRedemption', 'only the owner may surrender this claim');
  if (!identityAuthorised(state, cls.issuer, tx.signers)) reject('UnauthorizedRedemption', 'only the issuer may honour this claim');
  for (const id of body.objects) {
    const object = next.objects.get(id);
    if (object) object.state = 1;
  }
}

// EXCHANGE atomically swaps value between two parties. Each leg conserves per
// asset class (INV-01, INV-14); every input of BOTH legs must be authorised
// (owner or Transfer mandate) -- the joint two-sided rule. Outputs are numbered
// with one global index across both legs.
function resolveLeg(state, tx, leg) {
  let totalIn = 0n;
  let asset = null;
  for (const input of leg.inputs) {
    const object = state.objects.get(input);
    if (!object) reject('ObjectNotFound', `object ${input} missing`);
    if (object.state !== 0) reject('DoubleSpend', `object ${input} already spent`);
    if (object.lock !== null) {
      const l = state.locks.get(object.lock);
      const active = !l || l.expiresAt === null || tx.timestamp < l.expiresAt;
      if (active) reject('ObjectLocked', `object ${input} locked`);
    }
    if (asset === null) asset = object.asset;
    else if (asset !== object.asset) reject('AssetClassMismatch', 'the inputs of one exchange leg belong to different asset classes');
    totalIn += object.amount;
  }
  let totalOut = 0n;
  for (const output of leg.outputs) {
    if (!state.identities.has(output.to)) reject('UnknownIdentity', 'unknown recipient');
    if (output.amount === 0n) reject('ZeroAmount', 'zero amount');
    totalOut += output.amount;
  }
  if (totalIn !== totalOut) reject('ConservationViolation', `a leg's inputs ${totalIn} != outputs ${totalOut}`);
  return asset;
}

function authoriseLeg(state, tx, leg, spentMap) {
  const delegates = new Set(tx.signers.map((s) => s.identity));
  for (const input of leg.inputs) {
    const object = state.objects.get(input);
    const owner = object.owner;
    if (identityAuthorised(state, owner, tx.signers)) continue;
    let mandate = null;
    for (const m of state.mandates.values()) {
      if (m.principal === owner && delegates.has(m.delegate) && !state.revoked.has(m.id) && hasTransfer(m)) {
        mandate = m;
        break;
      }
    }
    if (!mandate) reject('NoAuthority', `no signer is owner ${owner} or a delegate`);
    if (!identityAuthorised(state, mandate.delegate, tx.signers)) reject('UntrustedDevice', 'delegate device not trusted');
    let spent = spentMap.get(mandate.id) ?? 0n;
    for (const output of leg.outputs) {
      if (output.to === owner) continue;
      const denied = evaluate(
        mandate,
        { permission: PERM.Transfer, principal: owner, delegate: mandate.delegate, asset: object.asset, amount: output.amount, recipient: output.to, domain: tx.domain, now: tx.timestamp },
        spent,
      );
      if (denied) reject('MandateDenied', `mandate denied: ${denied}`);
      spent += output.amount;
    }
    spentMap.set(mandate.id, spent);
  }
}

function addExchangeOutput(next, asset, output, txid, index) {
  const oid = objectId(asset, output.amount, output.to, txid, index);
  next.objects.set(oid, { id: oid, asset, amount: output.amount, owner: output.to, lock: null, state: 0, createdBy: txid, index });
}

function exchange(state, next, tx, body) {
  if (body.legA.inputs.length === 0 || body.legB.inputs.length === 0) {
    reject('EmptyTransfer', 'an exchange has two legs, each with at least one input');
  }
  const assetA = resolveLeg(state, tx, body.legA);
  const assetB = resolveLeg(state, tx, body.legB);
  const spentMap = new Map(state.mandateSpent);
  authoriseLeg(state, tx, body.legA, spentMap);
  authoriseLeg(state, tx, body.legB, spentMap);
  for (const id of [...body.legA.inputs, ...body.legB.inputs]) {
    const object = next.objects.get(id);
    if (object) object.state = 1;
  }
  const txid = txIdOf(tx);
  let index = 0;
  for (const out of body.legA.outputs) {
    addExchangeOutput(next, assetA, out, txid, index);
    index += 1;
  }
  for (const out of body.legB.outputs) {
    addExchangeOutput(next, assetB, out, txid, index);
    index += 1;
  }
  next.mandateSpent = spentMap;
}

// LEASE grants a time-bounded right of use over ONE object to a lessee. It is
// the owner's act, the lessee must be a known counterparty other than the owner,
// and the term must be in the future. The engine records it as a lock whose
// holder is the lessee, so every gate that consults the object's lock refuses
// the object until the term ends or the LESSEE releases it (INV-13). Supply is
// unchanged: a lease creates no objects and spends none.
function lease(state, next, tx, body) {
  const objectIdHex = body.object;
  const object = state.objects.get(objectIdHex);
  if (!object) reject('ObjectNotFound', `object ${objectIdHex} missing`);
  // This JS model keeps objects implicit in the state's single domain; an
  // object with no recorded domain belongs to this one.
  if ((object.domain ?? state.domain) !== state.domain) {
    reject('DomainMismatch', `object ${objectIdHex} belongs to another domain`);
  }
  if (object.state !== 0) reject('DoubleSpend', `object ${objectIdHex} already spent`);
  if (object.lock !== null) {
    const l = state.locks.get(object.lock);
    const active = !l || l.expiresAt === null || tx.timestamp < l.expiresAt;
    if (active) reject('ObjectLocked', `object ${objectIdHex} already encumbered`);
  }
  const owner = object.owner;
  if (!identityAuthorised(state, owner, tx.signers)) reject('NoAuthority', 'only the owner may lease its object');
  if (!state.identities.has(body.lessee)) reject('UnknownIdentity', 'unknown lessee');
  if (body.lessee === owner) reject('LeaseToOwner', 'a lease must name a counterparty other than the owner');
  if (body.expiresAt <= tx.timestamp) reject('LeaseExpired', "a lease's term must be in the future");
  const leaseId = lockIdOf([objectIdHex], body.lessee, 'lease', tx.nonce);
  next.locks.set(leaseId, { id: leaseId, objects: [objectIdHex], holder: body.lessee, reason: 'lease', expiresAt: body.expiresAt });
  const leased = next.objects.get(objectIdHex);
  if (leased) leased.lock = leaseId;
}

// PLEDGE encumbers ONE object as collateral in favour of a pledgee. It is the
// owner's act, the pledgee must be a known counterparty other than the owner,
// and -- unlike a LEASE -- it carries NO term, so it never lapses with time.
// The engine records it as a lock whose holder is the pledgee, so every gate
// that consults the object's lock refuses the object until the pledgee releases
// it (INV-13). Supply and ownership are unchanged: a pledge creates no objects
// and spends none.
function pledge(state, next, tx, body) {
  const objectIdHex = body.object;
  const object = state.objects.get(objectIdHex);
  if (!object) reject('ObjectNotFound', `object ${objectIdHex} missing`);
  // This JS model keeps objects implicit in the state's single domain; an
  // object with no recorded domain belongs to this one.
  if ((object.domain ?? state.domain) !== state.domain) {
    reject('DomainMismatch', `object ${objectIdHex} belongs to another domain`);
  }
  if (object.state !== 0) reject('DoubleSpend', `object ${objectIdHex} already spent`);
  if (object.lock !== null) {
    const l = state.locks.get(object.lock);
    const active = !l || l.expiresAt === null || tx.timestamp < l.expiresAt;
    if (active) reject('ObjectLocked', `object ${objectIdHex} already encumbered`);
  }
  const owner = object.owner;
  if (!identityAuthorised(state, owner, tx.signers)) reject('NoAuthority', 'only the owner may pledge its object');
  if (!state.identities.has(body.pledgee)) reject('UnknownIdentity', 'unknown pledgee');
  if (body.pledgee === owner) reject('PledgeToOwner', 'a pledge must name a counterparty other than the owner');
  const pledgeId = lockIdOf([objectIdHex], body.pledgee, 'pledge', tx.nonce);
  next.locks.set(pledgeId, { id: pledgeId, objects: [objectIdHex], holder: body.pledgee, reason: 'pledge', expiresAt: null });
  const pledged = next.objects.get(objectIdHex);
  if (pledged) pledged.lock = pledgeId;
}

// LEND moves POSSESSION for a term: the owner hands the object to a borrower,
// who may spend it (unlike a LEASE, which only encumbers without moving value,
// or a PLEDGE, which does not move anything). What the engine records is the
// OBLIGATION owed to the lender -- a loan entry {id, object, lender, borrower,
// due}. It is the owner's act, the borrower must be a known counterparty other
// than the owner, and the due date must be in the future. At most one loan per
// object; a borrower with a loan past its due date may not borrow again. The
// loan is discharged when the object comes home to the lender by a transfer
// (see `transfer`). Supply is unchanged: a loan creates no objects and spends
// none, it only moves value between two balances.
function lend(state, next, tx, body) {
  const objectIdHex = body.object;
  const object = state.objects.get(objectIdHex);
  if (!object) reject('ObjectNotFound', `object ${objectIdHex} missing`);
  // This JS model keeps objects implicit in the state's single domain; an
  // object with no recorded domain belongs to this one.
  if ((object.domain ?? state.domain) !== state.domain) {
    reject('DomainMismatch', `object ${objectIdHex} belongs to another domain`);
  }
  if (object.state !== 0) reject('DoubleSpend', `object ${objectIdHex} already spent`);
  if (object.lock !== null) {
    const l = state.locks.get(object.lock);
    const active = !l || l.expiresAt === null || tx.timestamp < l.expiresAt;
    if (active) reject('ObjectLocked', `object ${objectIdHex} already encumbered`);
  }
  for (const loan of state.loans.values()) {
    if (loan.object === objectIdHex) reject('ObjectOnLoan', 'the object is already on loan');
  }
  const owner = object.owner;
  if (!identityAuthorised(state, owner, tx.signers)) reject('NoAuthority', 'only the owner may lend its object');
  if (!state.identities.has(body.borrower)) reject('UnknownIdentity', 'unknown borrower');
  if (body.borrower === owner) reject('LendToOwner', 'a loan must name a counterparty other than the owner');
  if (body.due <= tx.timestamp) reject('LoanDue', "a loan's due date must be in the future");
  for (const loan of state.loans.values()) {
    if (loan.borrower === body.borrower && loan.due <= tx.timestamp) {
      reject('BorrowerInDefault', 'the borrower has an outstanding loan past its due date');
    }
  }
  const lent = next.objects.get(objectIdHex);
  if (lent) lent.owner = body.borrower;
  next.loans.set(objectIdHex, { id: objectIdHex, object: objectIdHex, lender: owner, borrower: body.borrower, due: body.due });
}

// ATTEST records a signed STATEMENT an identity publishes about a known
// identity. The digest it carries is opaque to the engine, so an attestation is
// a statement, not a transfer: nothing here moves value, changes ownership or
// touches supply. The attester must be a known identity and one of the signers
// (the attester may attest about itself), the subject must be a known identity,
// and the same (attester, subject, digest) triple may be recorded only once. The
// record is keyed by an id DERIVED from the triple (see `attestationIdOf`).
function attest(state, next, tx, body) {
  if (!state.identities.has(body.attester)) reject('UnknownIdentity', 'unknown attester');
  if (!state.identities.has(body.subject)) reject('UnknownIdentity', 'unknown subject');
  if (!identityAuthorised(state, body.attester, tx.signers)) reject('NoAuthority', 'only the attester may attest');
  const attestationId = attestationIdOf(body.attester, body.subject, body.digest);
  if (state.attestations.has(attestationId)) reject('AttestationExists', 'this attestation is already recorded');
  next.attestations.set(attestationId, { id: attestationId, attester: body.attester, subject: body.subject, digest: body.digest });
}

// PROVE presents an attestation that is ALREADY recorded, so the presentation
// enters the signed history. It is the attester's act, and it CHANGES NOTHING:
// unlike ATTEST (which writes the registry entry), PROVE inserts nothing,
// deletes nothing and mutates no value -- it reads the registry, checks the
// presenter, and returns without touching `next`. Repeating it is therefore
// both legal and idempotent; the only trace is the transaction itself (its id
// in the applied set and the sequence number), which the runner records for
// every accepted transaction.
function prove(state, next, tx, body) {
  const record = state.attestations.get(body.attestation);
  if (!record) reject('AttestationNotFound', 'the attestation is not recorded');
  if (!identityAuthorised(state, record.attester, tx.signers)) reject('NoAuthority', 'only the attester may prove');
}

// --------------------------------------------------------------------------
// Vector runners
// --------------------------------------------------------------------------

function nodeToCbor(node) {
  switch (node.t) {
    case 'uint':
    case 'quantity':
      return { t: 'uint', v: BigInt(node.v) };
    case 'hash32':
    case 'bytes':
      return { t: 'bytes', v: buf(node.v) };
    case 'text':
      return { t: 'text', v: node.v };
    case 'bool':
      return { t: 'bool', v: node.v };
    case 'null':
      return { t: 'null' };
    case 'array':
      return { t: 'array', v: node.v.map(nodeToCbor) };
    case 'map':
      return { t: 'map', v: node.v.map(([k, v]) => [nodeToCbor(k), nodeToCbor(v)]) };
    default:
      throw new Error(`unknown node type ${node.t}`);
  }
}

function encodeNode(node) {
  const e = new Encoder();
  const write = (n) => {
    switch (n.t) {
      case 'uint':
        e.quantity(n.v);
        break;
      case 'bytes':
        e.bytesOf(n.v);
        break;
      case 'text':
        e.text(n.v);
        break;
      case 'bool':
        e.bool(n.v);
        break;
      case 'null':
        e.null();
        break;
      case 'array':
        e.array(n.v.length);
        n.v.forEach(write);
        break;
      case 'map':
        e.map(n.v.length);
        for (const [k, v] of n.v) {
          write(k);
          write(v);
        }
        break;
      default:
        throw new Error('bad node');
    }
  };
  write(node);
  return e.out();
}

function runEncoding(root) {
  const results = [];
  let allOk = true;
  for (const c of root.cases ?? []) {
    let ok = true;
    let detail = null;
    try {
      const produced = hex(encodeNode(nodeToCbor(c.value)));
      if (produced !== c.canonical_hex) throw new Error(`encoded ${produced}, expected ${c.canonical_hex}`);
      decodeValue(buf(c.canonical_hex));
    } catch (error) {
      ok = false;
      detail = error.message;
      allOk = false;
    }
    results.push({ id: c.id, ok, detail });
  }
  return { passed: allOk, results };
}

function runRejections(root) {
  const results = [];
  let allOk = true;
  for (const c of root.cases ?? []) {
    let ok = true;
    let detail = null;
    try {
      decodeValue(buf(c.canonical_hex));
      ok = false;
      detail = 'decoded, but must be refused';
      allOk = false;
    } catch {
      ok = true;
    }
    results.push({ id: c.id, ok, detail });
  }
  return { passed: allOk, results };
}

function runScenario(root) {
  const results = [];
  let allOk = true;
  const push = (id, ok, detail) => {
    if (!ok) allOk = false;
    results.push({ id, ok, detail: detail ?? null });
  };

  const id = root.id ?? 'scenario';
  const domain = hex(sha256(Buffer.from(`UVO/scenario/domain/${id}`, 'utf8')));
  const chain = hex(sha256(Buffer.from(`UVO/scenario/chain/${id}`, 'utf8')));
  const state = new State(domain);
  const entities = new Map();
  const assets = new Map();

  for (const a of root.assets ?? []) {
    const issuer = a.issuer ? entityOf(a.issuer) : null;
    const classId = assetId(a.symbol ?? a.name, a.decimals ?? 0, issuer, domain);
    assets.set(a.name, { id: classId });
    state.assets.set(classId, { id: classId, issuer });
  }

  const refs = new Map();
  const attested = new Map();
  const locks = new Map();
  const mandated = new Map();
  let clock = 0;
  const ensure = (name) => {
    if (!entities.has(name)) entities.set(name, entityOf(name));
    return entities.get(name);
  };

  for (const op of root.ops ?? []) {
    clock += 1;
    const opId = op.id ?? '';
    const expectOk = op.expect?.ok ?? true;
    const expectCode = op.expect?.code ?? null;
    const invalid = new Set(op.signature_invalid ?? []);

    let body;
    let created = null;
    let provedAttestation = null;
    let lockCreated = null;
    let mandateCreated = null;
    try {
      if (op.op === 'identity' || op.op === 'identity_update') {
        body = { kind: 'BindIdentity', identity: ensure(op.name), root: rootOf(op.name), devices: (op.devices ?? []).map(deviceOf), viaRecovery: op.via_recovery ?? false };
      } else if (op.op === 'issue') {
        const asset = assets.get(op.asset);
        if (!asset) throw new Error(`unknown asset ${op.asset}`);
        const to = ensure(op.to);
        const amount = BigInt(op.amount);
        created = { asset: asset.id, outs: [[amount, to]] };
        body = { kind: 'Issue', asset: asset.id, to, amount };
      } else if (op.op === 'transfer') {
        const inputs = [];
        let asset = null;
        for (const ref of op.inputs ?? []) {
          const r = refs.get(ref.op);
          if (!r) throw new Error(`unknown op ref ${ref.op}`);
          const [amount, to] = r.outs[ref.index];
          asset = r.asset;
          inputs.push(objectId(r.asset, amount, to, r.txId, ref.index));
        }
        const outputs = (op.outputs ?? []).map((o) => ({ to: ensure(o.to), amount: BigInt(o.amount) }));
        created = asset ? { asset, outs: outputs.map((o) => [o.amount, o.to]) } : null;
        body = { kind: 'Transfer', inputs, outputs, memo: null };
      } else if (op.op === 'delegate') {
        const m = {
          principal: ensure(op.principal),
          delegate: ensure(op.delegate),
          permissions: (op.permissions ?? ['Transfer']).map((p) => PERM[p]),
          limit: op.limit !== undefined ? BigInt(op.limit) : null,
          asset: op.asset ? assets.get(op.asset).id : null,
          domain,
          recipients: { kind: 'any', list: [] },
          validFrom: 0,
          expiresAt: op.expires_at ?? null,
          nonce: clock,
          delegatable: op.delegatable ?? false,
          parent: null,
        };
        m.id = mandateIdOf(m);
        mandateCreated = m.id;
        body = { kind: 'Delegate', mandate: m };
      } else if (op.op === 'lock') {
        let holder = null;
        const objects = (op.objects ?? []).map((ref) => {
          const r = refs.get(ref.op);
          const [amount, to] = r.outs[ref.index];
          if (holder === null) holder = to;
          return objectId(r.asset, amount, to, r.txId, ref.index);
        });
        const reason = op.reason ?? 'lock';
        if (holder !== null) lockCreated = lockIdOf(objects, holder, reason, clock);
        body = { kind: 'Lock', objects, reason, expiresAt: null };
      } else if (op.op === 'burn' || op.op === 'consume' || op.op === 'redeem') {
        const objects = (op.objects ?? []).map((ref) => {
          const r = refs.get(ref.op);
          const [amount, to] = r.outs[ref.index];
          return objectId(r.asset, amount, to, r.txId, ref.index);
        });
        const kind = op.op === 'burn' ? 'Burn' : op.op === 'consume' ? 'Consume' : 'Redeem';
        body = { kind, objects };
      } else if (op.op === 'exchange') {
        const buildLeg = (spec) => ({
          inputs: (spec && spec.inputs ? spec.inputs : []).map((ref) => {
            const r = refs.get(ref.op);
            const [amount, to] = r.outs[ref.index];
            return objectId(r.asset, amount, to, r.txId, ref.index);
          }),
          outputs: (spec && spec.outputs ? spec.outputs : []).map((o) => ({ to: ensure(o.to), amount: BigInt(o.amount) })),
        });
        body = { kind: 'Exchange', legA: buildLeg(op.leg_a), legB: buildLeg(op.leg_b) };
      } else if (op.op === 'lease') {
        const ref = op.object;
        const r = refs.get(ref.op);
        if (!r) throw new Error(`unknown op ref ${ref.op}`);
        const [amount, to] = r.outs[ref.index];
        const object = objectId(r.asset, amount, to, r.txId, ref.index);
        const lessee = ensure(op.lessee);
        body = { kind: 'Lease', object, lessee, expiresAt: op.expires_at };
        lockCreated = lockIdOf([object], lessee, 'lease', clock);
      } else if (op.op === 'pledge') {
        const ref = op.object;
        const r = refs.get(ref.op);
        if (!r) throw new Error(`unknown op ref ${ref.op}`);
        const [amount, to] = r.outs[ref.index];
        const object = objectId(r.asset, amount, to, r.txId, ref.index);
        const pledgee = ensure(op.pledgee);
        body = { kind: 'Pledge', object, pledgee };
        lockCreated = lockIdOf([object], pledgee, 'pledge', clock);
      } else if (op.op === 'lend') {
        const ref = op.object;
        const r = refs.get(ref.op);
        if (!r) throw new Error(`unknown op ref ${ref.op}`);
        const [amount, to] = r.outs[ref.index];
        const object = objectId(r.asset, amount, to, r.txId, ref.index);
        body = { kind: 'Lend', object, borrower: ensure(op.borrower), due: op.due };
      } else if (op.op === 'attest') {
        body = {
          kind: 'Attest',
          attester: ensure(op.attester),
          subject: ensure(op.subject),
          digest: op.digest,
        };
        provedAttestation = attestationIdOf(body.attester, body.subject, body.digest);
      } else if (op.op === 'prove') {
        const ref = op.attestation ?? {};
        let id;
        if (typeof ref.id === 'string') {
          id = ref.id;
        } else {
          const found = attested.get(ref.op);
          if (!found) throw new Error(`unknown attestation reference ${ref.op}`);
          id = found;
        }
        body = { kind: 'Prove', attestation: id };
      } else if (op.op === 'unlock') {
        const ref = op.lock ?? {};
        let id;
        if (typeof ref.id === 'string') {
          id = ref.id;
        } else {
          const found = locks.get(ref.op);
          if (!found) throw new Error(`unknown lock reference ${ref.op}`);
          id = found;
        }
        body = { kind: 'Unlock', lock: id };
      } else if (op.op === 'revoke_mandate') {
        const ref = op.mandate ?? {};
        let id;
        if (typeof ref.id === 'string') {
          id = ref.id;
        } else {
          const found = mandated.get(ref.op);
          if (!found) throw new Error(`unknown mandate reference ${ref.op}`);
          id = found;
        }
        body = { kind: 'RevokeMandate', mandate: id, reason: null };
      } else {
        throw new Error(`unknown op ${op.op}`);
      }
    } catch (error) {
      push(opId, false, error.message);
      continue;
    }

    const signers = (op.signers ?? []).map((s) => ({ identity: ensure(s.identity), device: deviceOf(s.device) }));
    const auth = new Set();
    (op.signers ?? []).forEach((s, i) => {
      if (!invalid.has(s.device)) auth.add(`${signers[i].identity}:${signers[i].device}`);
    });

    const tx = { domain, chain, timestamp: clock, nonce: clock, body, signers };
    const id32 = txIdOf(tx);
    let accepted = false;
    let code = null;
    let detail = null;
    try {
      const nxt = apply(state, tx, auth);
      Object.assign(state, {
        objects: nxt.objects,
        assets: nxt.assets,
        identities: nxt.identities,
        mandates: nxt.mandates,
        mandateSpent: nxt.mandateSpent,
        revoked: nxt.revoked,
        locks: nxt.locks,
        loans: nxt.loans,
        attestations: nxt.attestations,
        applied: nxt.applied,
      });
      accepted = true;
    } catch (error) {
      if (error instanceof Rejection) {
        code = error.code;
        detail = error.detail;
      } else {
        push(opId, false, `implementation error: ${error.message}`);
        continue;
      }
    }

    if (accepted && created) refs.set(opId, { asset: created.asset, outs: created.outs, txId: id32 });
    if (accepted && provedAttestation) attested.set(opId, provedAttestation);
    if (accepted && lockCreated) locks.set(opId, lockCreated);
    if (accepted && mandateCreated) mandated.set(opId, mandateCreated);

    if (expectOk && accepted) push(opId, true);
    else if (!expectOk && !accepted && (expectCode === null || expectCode === code)) push(opId, true);
    else if (!expectOk && accepted) push(opId, false, 'expected a rejection but was accepted');
    else push(opId, false, `expected ${expectOk ? 'accept' : expectCode}, got ${accepted ? 'accept' : code}: ${detail}`);
  }

  for (const [name, expected] of Object.entries(root.expect?.final ?? {})) {
    const identity = entityOf(name);
    let total = 0n;
    for (const a of assets.values()) total += state.balanceOf(identity, a.id);
    push(`balance:${name}`, total === BigInt(expected), total === BigInt(expected) ? null : `expected ${expected}, got ${total}`);
  }
  if (root.expect?.total !== undefined) {
    let total = 0n;
    for (const a of assets.values()) total += state.totalSupply(a.id);
    push('supply:total', total === BigInt(root.expect.total), total === BigInt(root.expect.total) ? null : `expected ${root.expect.total}, got ${total}`);
  }

  return { passed: allOk, results };
}

// --------------------------------------------------------------------------
// Entry point
// --------------------------------------------------------------------------

function main() {
  const file = process.argv[2];
  if (!file) {
    console.error('usage: node run.mjs <vector-file>');
    process.exitCode = 2;
    return;
  }
  const root = JSON.parse(readFileSync(file, 'utf8'));
  let outcome;
  if (root.kind === 'encoding') outcome = runEncoding(root);
  else if (root.kind === 'rejections') outcome = runRejections(root);
  else if (root.kind === 'scenario') outcome = runScenario(root);
  else {
    console.error(`unknown kind ${root.kind}`);
    process.exitCode = 2;
    return;
  }
  process.stdout.write(`${JSON.stringify({ impl: 'independent-js', file, kind: root.kind, passed: outcome.passed, results: outcome.results })}\n`);
  // Set the exit code and let Node flush stdout; `process.exit()` would truncate
  // the JSON report when stdout is a pipe (the harness runs this under spawnSync).
  process.exitCode = outcome.passed ? 0 : 1;
}

main();
