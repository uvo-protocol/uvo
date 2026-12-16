#!/usr/bin/env python3
# UVO — an INDEPENDENT implementation of the deterministic core and the
# canonical codec, written from the specification with no Rust and importing no
# `uvo-*` crate. It exists to satisfy the rule that a standard with one
# implementation is not a standard: the differential harness runs it against the
# same frozen vectors as the Rust reference and the two other independent
# implementations, and all must agree.
#
# Independence: this file imports NOTHING from the repository — only the Python
# standard library (`hashlib`, `json`, `sys`). In particular it does NOT import
# the published Python SDK `codwen_uvo`; it is written fresh from
# `conformance/README.md`, the UVO-0005 note and `docs/limitations.md`.
#
# It implements, from scratch:
#   * canonical CBOR (RFC 8949 §4.2.1) — encode and a strict decoder,
#   * the transaction identifier and every id derivation the spec fixes,
#   * the economic engine F(S, T) = S' with the same rejection codes.
#
# Convention: every identifier is a lowercase hex string in the model and is
# turned into bytes only inside the encoders. That keeps comparisons exact and
# mirrors the reference model.
#
# Usage: python run.py <vector-file>
#
# Exit code: 0 when every case passes, 1 on any failure, 2 on bad usage.

from __future__ import annotations

import hashlib
import json
import sys

# ---------------------------------------------------------------------------
# Hashing and id derivation
# ---------------------------------------------------------------------------


def _sha256(data: bytes) -> bytes:
    return hashlib.sha256(data).digest()


def _u64be(value) -> bytes:
    return int(value).to_bytes(8, "big")


def _u32be(value) -> bytes:
    return int(value).to_bytes(4, "big")


def _u128be(value) -> bytes:
    return int(value).to_bytes(16, "big")


def _minimal(value) -> bytes:
    v = int(value)
    if v <= 0:
        return b""
    out = bytearray()
    while v > 0:
        out.insert(0, v & 0xFF)
        v >>= 8
    return bytes(out)


def _as_bytes(value) -> bytes:
    "Accept bytes, a bytearray or a lowercase hex string."
    if isinstance(value, (bytes, bytearray, memoryview)):
        return bytes(value)
    return bytes.fromhex(value)


def tagged_hash(domain: str, parts) -> bytes:
    "sha256( u64be(len(domain)) || domain || for each part: u64be(len(part)) || part )."
    chunks = [_u64be(len(domain)), domain.encode("utf-8")]
    for part in parts:
        p = _as_bytes(part)
        chunks.append(_u64be(len(p)))
        chunks.append(p)
    return _sha256(b"".join(chunks))


def _hex_hash(domain: str, parts) -> str:
    return tagged_hash(domain, parts).hex()


def entity_of(name: str) -> str:
    return _sha256(f"UVO/scenario/entity/{name}".encode("utf-8")).hex()


def device_of(name: str) -> str:
    return _sha256(f"UVO/scenario/device/{name}".encode("utf-8")).hex()


def root_of(name: str) -> str:
    return _sha256(f"UVO/scenario/root/{name}".encode("utf-8")).hex()


def asset_id(symbol, decimals, issuer_hex, domain_hex) -> str:
    issuer = _as_bytes(issuer_hex) if issuer_hex else b"\x00" * 32
    return _hex_hash(
        "UVO/1.0 asset-class",
        [symbol.encode("utf-8"), bytes([int(decimals) & 0xFF]), issuer, _as_bytes(domain_hex)],
    )


def object_id(asset_hex, amount, owner_hex, created_by_hex, index) -> str:
    return _hex_hash(
        "UVO/1.0 object",
        [_as_bytes(asset_hex), _u128be(amount), _as_bytes(owner_hex), _as_bytes(created_by_hex), _u32be(index)],
    )


def lock_id_of(object_hexes, holder_hex, reason, nonce) -> str:
    parts = [_as_bytes(h) for h in object_hexes]
    parts.append(_as_bytes(holder_hex))
    parts.append(reason.encode("utf-8"))
    parts.append(_u64be(nonce))
    return _hex_hash("UVO/1.0 lock", parts)


def attestation_id_of(attester_hex, subject_hex, digest_hex) -> str:
    return _hex_hash(
        "UVO/1.0 attestation",
        [_as_bytes(attester_hex), _as_bytes(subject_hex), _as_bytes(digest_hex)],
    )


# ---------------------------------------------------------------------------
# Canonical CBOR
# ---------------------------------------------------------------------------


class Encoder:
    def __init__(self) -> None:
        self.bytes = bytearray()

    def head(self, major: int, value) -> None:
        v = int(value)
        m = int(major) << 5
        if v < 24:
            self.bytes.append(m | v)
        elif v <= 0xFF:
            self.bytes.append(m | 24)
            self.bytes.append(v)
        elif v <= 0xFFFF:
            self.bytes.append(m | 25)
            self.bytes += v.to_bytes(2, "big")
        elif v <= 0xFFFFFFFF:
            self.bytes.append(m | 26)
            self.bytes += v.to_bytes(4, "big")
        else:
            self.bytes.append(m | 27)
            self.bytes += v.to_bytes(8, "big")

    def uint(self, value) -> None:
        self.head(0, value)

    def quantity(self, value) -> None:
        v = int(value)
        if v <= 0xFFFFFFFFFFFFFFFF:
            self.uint(v)
        else:
            self.head(6, 2)
            bs = _minimal(v)
            self.head(2, len(bs))
            self.bytes += bs

    def bytes_of(self, value) -> None:
        b = _as_bytes(value)
        self.head(2, len(b))
        self.bytes += b

    def text(self, value: str) -> None:
        u = value.encode("utf-8")
        self.head(3, len(u))
        self.bytes += u

    def array(self, n: int) -> None:
        self.head(4, n)

    def map(self, n: int) -> None:
        self.head(5, n)

    def bool(self, value: bool) -> None:
        self.bytes.append(0xF5 if value else 0xF4)

    def null(self) -> None:
        self.bytes.append(0xF6)

    def out(self) -> bytes:
        return bytes(self.bytes)


class Decoder:
    def __init__(self, data: bytes) -> None:
        self.bytes = data
        self.pos = 0

    def byte(self) -> int:
        if self.pos >= len(self.bytes):
            raise ValueError("unexpected end of input")
        value = self.bytes[self.pos]
        self.pos += 1
        return value

    def _take(self, n: int) -> bytes:
        if self.pos + n > len(self.bytes):
            raise ValueError("unexpected end of input")
        out = self.bytes[self.pos:self.pos + n]
        self.pos += n
        return out

    def head(self):
        initial = self.byte()
        major = initial >> 5
        additional = initial & 0x1F
        if additional <= 23:
            value = additional
        elif additional == 24:
            value = self._take(1)[0]
            if value < 24:
                raise ValueError("non-shortest integer encoding")
        elif additional == 25:
            value = int.from_bytes(self._take(2), "big")
            if value <= 0xFF:
                raise ValueError("non-shortest integer encoding")
        elif additional == 26:
            value = int.from_bytes(self._take(4), "big")
            if value <= 0xFFFF:
                raise ValueError("non-shortest integer encoding")
        elif additional == 27:
            value = int.from_bytes(self._take(8), "big")
            if value <= 0xFFFFFFFF:
                raise ValueError("non-shortest integer encoding")
        elif 28 <= additional <= 30:
            raise ValueError("reserved additional information")
        else:
            raise ValueError("indefinite-length item")
        return major, value

    def uint(self) -> int:
        major, value = self.head()
        if major != 0:
            raise ValueError("expected an unsigned integer")
        return value

    def quantity(self) -> int:
        if (self.bytes[self.pos] >> 5) == 6:
            major, value = self.head()
            if major != 6 or value != 2:
                raise ValueError("only tag 2 is allowed")
            b = self.bytes_of()
            if len(b) == 0:
                raise ValueError("zero bignum must be a plain integer")
            if b[0] == 0:
                raise ValueError("bignum with a leading zero byte")
            if len(b) > 16:
                raise ValueError("quantity exceeds 128 bits")
            out = 0
            for byte in b:
                out = (out << 8) | byte
            if out <= 0xFFFFFFFFFFFFFFFF:
                raise ValueError("bignum used for a u64 value")
            return out
        return self.uint()

    def bytes_of(self) -> bytes:
        major, value = self.head()
        if major != 2:
            raise ValueError("expected a byte string")
        return self._take(value)

    def text(self) -> str:
        major, value = self.head()
        if major != 3:
            raise ValueError("expected a text string")
        return self._take(value).decode("utf-8")

    def array(self) -> int:
        major, value = self.head()
        if major != 4:
            raise ValueError("expected an array")
        return value

    def map(self) -> int:
        major, value = self.head()
        if major != 5:
            raise ValueError("expected a map")
        return value

    def finish(self) -> None:
        if self.pos != len(self.bytes):
            raise ValueError("trailing bytes")


def decode_value(data: bytes):
    d = Decoder(data)
    value = _decode_value_inner(d)
    d.finish()
    return value


def _decode_value_inner(d: Decoder):
    if d.pos >= len(d.bytes):
        raise ValueError("unexpected end of input")
    peek = d.bytes[d.pos]
    major = peek >> 5
    if major == 0:
        return {"t": "uint", "v": d.uint()}
    if major == 2:
        return {"t": "bytes", "v": d.bytes_of()}
    if major == 3:
        return {"t": "text", "v": d.text()}
    if major == 4:
        n = d.array()
        items = [_decode_value_inner(d) for _ in range(n)]
        return {"t": "array", "v": items}
    if major == 5:
        n = d.map()
        pairs = []
        last = None
        for _ in range(n):
            start = d.pos
            key = _decode_value_inner(d)
            key_bytes = bytes(d.bytes[start:d.pos])
            if last is not None and key_bytes <= last:
                raise ValueError("map keys are not strictly ascending")
            last = key_bytes
            pairs.append((key, _decode_value_inner(d)))
        return {"t": "map", "v": pairs}
    if major == 6:
        return {"t": "uint", "v": d.quantity()}
    if peek == 0xF4:
        d.byte()
        return {"t": "bool", "v": False}
    if peek == 0xF5:
        d.byte()
        return {"t": "bool", "v": True}
    if peek == 0xF6:
        d.byte()
        return {"t": "null"}
    raise ValueError("unsupported simple value")


# ---------------------------------------------------------------------------
# Transaction encoding (must byte-match the Rust reference: the id depends on it)
# ---------------------------------------------------------------------------

KIND = {
    "Issue": 0, "Transfer": 1, "Delegate": 2, "RevokeMandate": 3, "BindIdentity": 4,
    "Lock": 5, "Unlock": 6, "Burn": 7, "Consume": 8, "Redeem": 9, "Exchange": 10,
    "Lease": 11, "Pledge": 12, "Lend": 13, "Attest": 14, "Prove": 15,
}


def enc_recipient(e: Encoder, r) -> None:
    if r["kind"] == "any":
        e.map(1)
        e.uint(1)
        e.uint(0)
    else:
        e.map(2)
        e.uint(1)
        e.uint(1 if r["kind"] == "only" else 2)
        e.uint(2)
        e.array(len(r["list"]))
        for i in r["list"]:
            e.bytes_of(i)


def enc_mandate(e: Encoder, m) -> None:
    e.map(12)
    e.uint(1)
    e.bytes_of(m["principal"])
    e.uint(2)
    e.bytes_of(m["delegate"])
    e.uint(3)
    e.array(len(m["permissions"]))
    for p in m["permissions"]:
        e.uint(p)
    e.uint(4)
    if m["limit"] is None:
        e.null()
    else:
        e.quantity(m["limit"])
    e.uint(5)
    if m["asset"] is None:
        e.null()
    else:
        e.bytes_of(m["asset"])
    e.uint(6)
    e.bytes_of(m["domain"])
    e.uint(7)
    enc_recipient(e, m["recipients"])
    e.uint(8)
    e.uint(m["validFrom"])
    e.uint(9)
    if m["expiresAt"] is None:
        e.null()
    else:
        e.uint(m["expiresAt"])
    e.uint(10)
    e.uint(m["nonce"])
    e.uint(11)
    e.bool(m["delegatable"])
    e.uint(12)
    if m["parent"] is None:
        e.null()
    else:
        e.bytes_of(m["parent"])


def enc_tx_body(e: Encoder, body) -> None:
    kind = body["kind"]
    if kind == "Issue":
        e.map(4)
        e.uint(1)
        e.uint(KIND["Issue"])
        e.uint(2)
        e.bytes_of(body["asset"])
        e.uint(3)
        e.bytes_of(body["to"])
        e.uint(4)
        e.quantity(body["amount"])
    elif kind == "Transfer":
        e.map(4)
        e.uint(1)
        e.uint(KIND["Transfer"])
        e.uint(2)
        e.array(len(body["inputs"]))
        for i in body["inputs"]:
            e.bytes_of(i)
        e.uint(3)
        e.array(len(body["outputs"]))
        for o in body["outputs"]:
            e.map(2)
            e.uint(1)
            e.bytes_of(o["to"])
            e.uint(2)
            e.quantity(o["amount"])
        e.uint(4)
        if body["memo"] is None:
            e.null()
        else:
            e.text(body["memo"])
    elif kind == "Delegate":
        e.map(2)
        e.uint(1)
        e.uint(KIND["Delegate"])
        e.uint(2)
        enc_mandate(e, body["mandate"])
    elif kind == "RevokeMandate":
        e.map(3)
        e.uint(1)
        e.uint(KIND["RevokeMandate"])
        e.uint(2)
        e.bytes_of(body["mandate"])
        e.uint(3)
        if body["reason"] is None:
            e.null()
        else:
            e.text(body["reason"])
    elif kind == "BindIdentity":
        e.map(5)
        e.uint(1)
        e.uint(KIND["BindIdentity"])
        e.uint(2)
        e.bytes_of(body["identity"])
        e.uint(3)
        e.bytes_of(body["root"])
        e.uint(4)
        e.array(len(body["devices"]))
        for d in body["devices"]:
            e.bytes_of(d)
        e.uint(5)
        e.bool(body["viaRecovery"])
    elif kind == "Lock":
        e.map(4)
        e.uint(1)
        e.uint(KIND["Lock"])
        e.uint(2)
        e.array(len(body["objects"]))
        for i in body["objects"]:
            e.bytes_of(i)
        e.uint(3)
        e.text(body["reason"])
        e.uint(4)
        if body["expiresAt"] is None:
            e.null()
        else:
            e.uint(body["expiresAt"])
    elif kind == "Unlock":
        e.map(2)
        e.uint(1)
        e.uint(KIND["Unlock"])
        e.uint(2)
        e.bytes_of(body["lock"])
    elif kind in ("Burn", "Consume", "Redeem"):
        e.map(2)
        e.uint(1)
        e.uint(KIND[kind])
        e.uint(2)
        e.array(len(body["objects"]))
        for i in body["objects"]:
            e.bytes_of(i)
    elif kind == "Exchange":
        e.map(5)
        e.uint(1)
        e.uint(KIND["Exchange"])
        e.uint(2)
        e.array(len(body["legA"]["inputs"]))
        for i in body["legA"]["inputs"]:
            e.bytes_of(i)
        e.uint(3)
        e.array(len(body["legA"]["outputs"]))
        for o in body["legA"]["outputs"]:
            e.map(2)
            e.uint(1)
            e.bytes_of(o["to"])
            e.uint(2)
            e.quantity(o["amount"])
        e.uint(4)
        e.array(len(body["legB"]["inputs"]))
        for i in body["legB"]["inputs"]:
            e.bytes_of(i)
        e.uint(5)
        e.array(len(body["legB"]["outputs"]))
        for o in body["legB"]["outputs"]:
            e.map(2)
            e.uint(1)
            e.bytes_of(o["to"])
            e.uint(2)
            e.quantity(o["amount"])
    elif kind == "Lease":
        e.map(4)
        e.uint(1)
        e.uint(KIND["Lease"])
        e.uint(2)
        e.bytes_of(body["object"])
        e.uint(3)
        e.bytes_of(body["lessee"])
        e.uint(4)
        e.uint(body["expiresAt"])
    elif kind == "Pledge":
        e.map(3)
        e.uint(1)
        e.uint(KIND["Pledge"])
        e.uint(2)
        e.bytes_of(body["object"])
        e.uint(3)
        e.bytes_of(body["pledgee"])
    elif kind == "Lend":
        e.map(4)
        e.uint(1)
        e.uint(KIND["Lend"])
        e.uint(2)
        e.bytes_of(body["object"])
        e.uint(3)
        e.bytes_of(body["borrower"])
        e.uint(4)
        e.uint(body["due"])
    elif kind == "Attest":
        e.map(4)
        e.uint(1)
        e.uint(KIND["Attest"])
        e.uint(2)
        e.bytes_of(body["attester"])
        e.uint(3)
        e.bytes_of(body["subject"])
        e.uint(4)
        e.bytes_of(body["digest"])
    elif kind == "Prove":
        e.map(2)
        e.uint(1)
        e.uint(KIND["Prove"])
        e.uint(2)
        e.bytes_of(body["attestation"])
    else:
        raise ValueError(f"unknown body kind {kind}")


def tx_id_of(tx) -> str:
    e = Encoder()
    e.map(6)
    e.uint(1)
    e.bytes_of(tx["domain"])
    e.uint(2)
    e.bytes_of(tx["chain"])
    e.uint(3)
    e.uint(tx["timestamp"])
    e.uint(4)
    e.uint(tx["nonce"])
    e.uint(5)
    enc_tx_body(e, tx["body"])
    e.uint(6)
    e.array(len(tx["signers"]))
    for s in tx["signers"]:
        e.array(2)
        e.bytes_of(s["identity"])
        e.bytes_of(s["device"])
    return _sha256(e.out()).hex()


def mandate_id_of(m) -> str:
    e = Encoder()
    enc_mandate(e, m)
    return _sha256(e.out()).hex()


# ---------------------------------------------------------------------------
# The engine (F(S, T) = S')
# ---------------------------------------------------------------------------

PERM = {"Transfer": 0, "Issue": 1, "Delegate": 2, "RevokeMandate": 3, "BindIdentity": 4, "Lock": 5, "Unlock": 6}


class State:
    def __init__(self, domain: str) -> None:
        self.domain = domain
        self.objects = {}
        self.assets = {}
        self.identities = {}
        self.mandates = {}
        self.mandate_spent = {}
        self.revoked = set()
        self.locks = {}
        self.loans = {}
        self.attestations = {}
        self.applied = set()

    def clone(self) -> "State":
        s = State(self.domain)
        s.objects = {k: dict(v) for k, v in self.objects.items()}
        s.assets = {k: dict(v) for k, v in self.assets.items()}
        s.identities = {k: {**v, "devices": list(v["devices"])} for k, v in self.identities.items()}
        s.mandates = dict(self.mandates)
        s.mandate_spent = dict(self.mandate_spent)
        s.revoked = set(self.revoked)
        s.locks = {k: {**v, "objects": list(v["objects"])} for k, v in self.locks.items()}
        s.loans = {k: dict(v) for k, v in self.loans.items()}
        s.attestations = {k: dict(v) for k, v in self.attestations.items()}
        s.applied = set(self.applied)
        return s

    def balance_of(self, owner: str, asset: str) -> int:
        total = 0
        for o in self.objects.values():
            if o["owner"] == owner and o["asset"] == asset and o["state"] == 0:
                total += o["amount"]
        return total

    def total_supply(self, asset: str) -> int:
        total = 0
        for o in self.objects.values():
            if o["asset"] == asset and o["state"] == 0:
                total += o["amount"]
        return total


class Rejection(Exception):
    def __init__(self, code: str, detail: str) -> None:
        super().__init__(detail)
        self.code = code
        self.detail = detail


def _reject(code: str, detail: str):
    raise Rejection(code, detail)


def _trusted(state: State, identity: str, device: str) -> bool:
    snap = state.identities.get(identity)
    return bool(snap) and device in snap["devices"]


def _identity_authorised(state: State, identity: str, signers) -> bool:
    return any(s["identity"] == identity and _trusted(state, identity, s["device"]) for s in signers)


def _has_transfer(m) -> bool:
    return PERM["Transfer"] in m["permissions"]


def _evaluate(m, request, spent: int):
    if m["domain"] != request["domain"]:
        return "DomainMismatch"
    if m["principal"] != request["principal"]:
        return "PrincipalMismatch"
    if m["delegate"] != request["delegate"]:
        return "NotDelegated"
    if request["permission"] not in m["permissions"]:
        return "PermissionNotGranted"
    if request["now"] < m["validFrom"]:
        return "NotYetValid"
    if m["expiresAt"] is not None and request["now"] >= m["expiresAt"]:
        return "Expired"
    if request["amount"] > 0:
        if m["asset"] is not None and m["asset"] != request["asset"]:
            return "AssetNotAllowed"
        r = m["recipients"]
        if r["kind"] == "only" and request["recipient"] not in r["list"]:
            return "RecipientNotAllowed"
        if r["kind"] == "not" and request["recipient"] in r["list"]:
            return "RecipientNotAllowed"
        if m["limit"] is not None and spent + request["amount"] > m["limit"]:
            return "LimitExceeded"
    return None


def apply_tx(state: State, tx, auth: set) -> State:
    if tx["domain"] != state.domain:
        _reject("DomainMismatch", "domain mismatch")
    tid = tx_id_of(tx)
    if tid in state.applied:
        _reject("Replay", "already applied")
    if len(tx["signers"]) == 0:
        _reject("NoSigner", "no signers")
    for s in tx["signers"]:
        if f'{s["identity"]}:{s["device"]}' not in auth:
            _reject("SignatureMissing", f'no verified signature for {s["identity"]}::{s["device"]}')
    if tx["body"]["kind"] != "BindIdentity":
        for s in tx["signers"]:
            if s["identity"] in state.identities and not _trusted(state, s["identity"], s["device"]):
                _reject("UntrustedDevice", f'device {s["device"]} not trusted by {s["identity"]}')
    nxt = state.clone()
    handlers = {
        "Issue": _issue, "Transfer": _transfer, "Delegate": _delegate, "RevokeMandate": _revoke_mandate,
        "BindIdentity": _bind_identity, "Lock": _lock, "Unlock": _unlock, "Burn": _burn, "Consume": _consume,
        "Redeem": _redeem, "Exchange": _exchange, "Lease": _lease, "Pledge": _pledge, "Lend": _lend,
        "Attest": _attest, "Prove": _prove,
    }
    handlers[tx["body"]["kind"]](state, nxt, tx, tx["body"])
    nxt.applied.add(tid)
    return nxt


def _issue(state: State, nxt: State, tx, body) -> None:
    cls = state.assets.get(body["asset"])
    if not cls:
        _reject("UnknownAsset", f'asset {body["asset"]} unknown')
    if cls["issuer"] is None:
        _reject("UnauthorizedIssuance", "asset has no issuer")
    if not _identity_authorised(state, cls["issuer"], tx["signers"]):
        _reject("UnauthorizedIssuance", "not the issuer")
    if body["to"] not in state.identities:
        _reject("UnknownIdentity", "unknown recipient")
    if body["amount"] == 0:
        _reject("ZeroAmount", "zero amount")
    txid = tx_id_of(tx)
    oid = object_id(body["asset"], body["amount"], body["to"], txid, 0)
    nxt.objects[oid] = {
        "id": oid, "asset": body["asset"], "amount": body["amount"], "owner": body["to"],
        "lock": None, "state": 0, "createdBy": txid, "index": 0,
    }


def _transfer(state: State, nxt: State, tx, body) -> None:
    if len(body["inputs"]) == 0:
        _reject("EmptyTransfer", "no inputs")
    total_in = 0
    asset = None
    for inp in body["inputs"]:
        obj = state.objects.get(inp)
        if not obj:
            _reject("ObjectNotFound", f'object {inp} missing')
        if obj["state"] != 0:
            _reject("DoubleSpend", f'object {inp} already spent')
        if obj["lock"] is not None:
            l = state.locks.get(obj["lock"])
            active = (l is None) or (l["expiresAt"] is None) or (tx["timestamp"] < l["expiresAt"])
            if active:
                _reject("ObjectLocked", f'object {inp} locked')
        if asset is None:
            asset = obj["asset"]
        elif asset != obj["asset"]:
            _reject("AssetClassMismatch", "mixed asset classes")
        total_in += obj["amount"]
    total_out = 0
    for out in body["outputs"]:
        if out["to"] not in state.identities:
            _reject("UnknownIdentity", "unknown recipient")
        if out["amount"] == 0:
            _reject("ZeroAmount", "zero amount")
        total_out += out["amount"]
    if total_in != total_out:
        _reject("ConservationViolation", f'in {total_in} != out {total_out}')

    delegates = {s["identity"] for s in tx["signers"]}
    spent_map = dict(state.mandate_spent)
    for inp in body["inputs"]:
        obj = state.objects.get(inp)
        owner = obj["owner"]
        if _identity_authorised(state, owner, tx["signers"]):
            continue
        mandate = None
        for m in state.mandates.values():
            if m["principal"] == owner and m["delegate"] in delegates and m["id"] not in state.revoked and _has_transfer(m):
                mandate = m
                break
        if not mandate:
            _reject("NoAuthority", f'no signer is owner {owner} or a delegate')
        if not _identity_authorised(state, mandate["delegate"], tx["signers"]):
            _reject("UntrustedDevice", "delegate device not trusted")
        spent = spent_map.get(mandate["id"], 0)
        for out in body["outputs"]:
            if out["to"] == owner:
                continue
            denied = _evaluate(
                mandate,
                {"permission": PERM["Transfer"], "principal": owner, "delegate": mandate["delegate"],
                 "asset": obj["asset"], "amount": out["amount"], "recipient": out["to"],
                 "domain": tx["domain"], "now": tx["timestamp"]},
                spent,
            )
            if denied:
                _reject("MandateDenied", f"mandate denied: {denied}")
            spent += out["amount"]
        spent_map[mandate["id"]] = spent

    for inp in body["inputs"]:
        obj = nxt.objects.get(inp)
        if obj:
            obj["state"] = 1
    txid = tx_id_of(tx)
    for index, out in enumerate(body["outputs"]):
        oid = object_id(asset, out["amount"], out["to"], txid, index)
        nxt.objects[oid] = {
            "id": oid, "asset": asset, "amount": out["amount"], "owner": out["to"],
            "lock": None, "state": 0, "createdBy": txid, "index": index,
        }
    nxt.mandate_spent = spent_map

    # Discharge: a transfer that brings a loaned object home to its lender repays
    # the loan in kind. A transfer mints NEW object ids, so the repayment is
    # matched by destination and amount against the spent object.
    for loan in list(state.loans.values()):
        if loan["object"] not in body["inputs"]:
            continue
        spent_obj = state.objects.get(loan["object"])
        if not spent_obj:
            continue
        if not any(o["to"] == loan["lender"] and o["amount"] == spent_obj["amount"] for o in body["outputs"]):
            continue
        del nxt.loans[loan["object"]]


def _delegate(state: State, nxt: State, tx, body) -> None:
    m = body["mandate"]
    if not _identity_authorised(state, m["principal"], tx["signers"]):
        _reject("NoAuthority", "only the principal may grant")
    if m["parent"] is not None:
        parent = state.mandates.get(m["parent"])
        if not parent:
            _reject("MandateMissing", "parent missing")
        if parent["id"] in state.revoked:
            _reject("MandateRevoked", "parent revoked")
        if parent["delegate"] != m["principal"]:
            _reject("NoAuthority", "sub-mandate principal must be the parent delegate")
        if not parent["delegatable"]:
            _reject("NoAuthority", "parent not delegatable")
        for p in m["permissions"]:
            if p not in parent["permissions"]:
                _reject("SubMandateAmplification", "permission amplification")
        if m["limit"] is not None and (parent["limit"] is None or m["limit"] > parent["limit"]):
            _reject("SubMandateAmplification", "limit amplification")
        if parent["expiresAt"] is not None and (m["expiresAt"] is None or m["expiresAt"] > parent["expiresAt"]):
            _reject("SubMandateAmplification", "expiry amplification")
    nxt.mandates[m["id"]] = m
    if m["id"] not in nxt.mandate_spent:
        nxt.mandate_spent[m["id"]] = 0


def _revoke_mandate(state: State, nxt: State, tx, body) -> None:
    m = state.mandates.get(body["mandate"])
    if not m:
        _reject("MandateMissing", "mandate missing")
    if not _identity_authorised(state, m["principal"], tx["signers"]):
        _reject("NoAuthority", "only the principal may revoke")
    nxt.revoked.add(m["id"])


def _bind_identity(state: State, nxt: State, tx, body) -> None:
    if len(body["devices"]) == 0:
        _reject("InvalidIdentityUpdate", "no devices")
    existing = state.identities.get(body["identity"])
    if not existing:
        if not any(s["identity"] == body["identity"] and s["device"] in body["devices"] for s in tx["signers"]):
            _reject("InvalidIdentityUpdate", "founding bind not self-signed")
        nxt.identities[body["identity"]] = {"root": body["root"], "devices": list(body["devices"]), "epoch": 0}
        return
    if existing["root"] != body["root"]:
        _reject("InvalidIdentityUpdate", "root changed")
    if body["viaRecovery"]:
        authorised = any(s["identity"] == body["identity"] and s["device"] in body["devices"] for s in tx["signers"])
    else:
        authorised = any(s["identity"] == body["identity"] and s["device"] in existing["devices"] for s in tx["signers"])
    if not authorised:
        _reject("InvalidIdentityUpdate", "update not authorised")
    nxt.identities[body["identity"]] = {"root": body["root"], "devices": list(body["devices"]), "epoch": existing["epoch"] + 1}


def _lock(state: State, nxt: State, tx, body) -> None:
    if len(body["objects"]) == 0:
        _reject("ObjectNotFound", "no objects")
    holder = None
    for oid in body["objects"]:
        obj = state.objects.get(oid)
        if not obj:
            _reject("ObjectNotFound", "object missing")
        if holder is None:
            holder = obj["owner"]
        elif holder != obj["owner"]:
            _reject("NoAuthority", "mixed owners")
    if not _identity_authorised(state, holder, tx["signers"]):
        _reject("NoAuthority", "not the owner")
    lock_id = lock_id_of(body["objects"], holder, body["reason"], tx["nonce"])
    nxt.locks[lock_id] = {"objects": list(body["objects"]), "holder": holder, "reason": body["reason"], "expiresAt": body["expiresAt"]}
    for oid in body["objects"]:
        obj = nxt.objects.get(oid)
        if obj:
            obj["lock"] = lock_id


def _unlock(state: State, nxt: State, tx, body) -> None:
    l = state.locks.get(body["lock"])
    if not l:
        _reject("LockNotFound", "lock missing")
    if not _identity_authorised(state, l["holder"], tx["signers"]):
        _reject("NotLockOwner", "not the holder")
    del nxt.locks[body["lock"]]
    for oid in l["objects"]:
        obj = nxt.objects.get(oid)
        if obj and obj["lock"] == body["lock"]:
            obj["lock"] = None


def _resolve_destroyable(state: State, tx, objects):
    if len(objects) == 0:
        _reject("ObjectNotFound", "no objects")
    resolved = []
    for oid in objects:
        obj = state.objects.get(oid)
        if not obj:
            _reject("ObjectNotFound", f'object {oid} missing')
        if obj["state"] != 0:
            _reject("DoubleSpend", f'object {oid} already spent')
        if obj["lock"] is not None:
            l = state.locks.get(obj["lock"])
            active = (l is None) or (l["expiresAt"] is None) or (tx["timestamp"] < l["expiresAt"])
            if active:
                _reject("ObjectLocked", f'object {oid} locked')
        resolved.append(obj)
    return resolved


def _burn(state: State, nxt: State, tx, body) -> None:
    resolved = _resolve_destroyable(state, tx, body["objects"])
    asset = None
    for obj in resolved:
        if asset is None:
            asset = obj["asset"]
        elif asset != obj["asset"]:
            _reject("AssetClassMismatch", "a burn may only cover one asset class")
    cls = state.assets.get(asset)
    if not cls:
        _reject("UnknownAsset", f'asset {asset} unknown')
    if cls["issuer"] is None:
        _reject("UnauthorizedBurn", "asset has no issuer")
    if not _identity_authorised(state, cls["issuer"], tx["signers"]):
        _reject("UnauthorizedBurn", "not the issuer")
    for oid in body["objects"]:
        obj = nxt.objects.get(oid)
        if obj:
            obj["state"] = 1


def _consume(state: State, nxt: State, tx, body) -> None:
    resolved = _resolve_destroyable(state, tx, body["objects"])
    owner = None
    for obj in resolved:
        if owner is None:
            owner = obj["owner"]
        elif owner != obj["owner"]:
            _reject("NoAuthority", "a consume may only cover one owner")
    if not _identity_authorised(state, owner, tx["signers"]):
        _reject("NoAuthority", "only the owner may consume")
    for oid in body["objects"]:
        obj = nxt.objects.get(oid)
        if obj:
            obj["state"] = 1


def _redeem(state: State, nxt: State, tx, body) -> None:
    resolved = _resolve_destroyable(state, tx, body["objects"])
    asset = None
    owner = None
    for obj in resolved:
        if asset is None:
            asset = obj["asset"]
        elif asset != obj["asset"]:
            _reject("AssetClassMismatch", "a redemption may only cover one asset class")
        if owner is None:
            owner = obj["owner"]
        elif owner != obj["owner"]:
            _reject("UnauthorizedRedemption", "a redemption may only cover one owner")
    cls = state.assets.get(asset)
    if not cls:
        _reject("UnknownAsset", f'asset {asset} unknown')
    if cls["issuer"] is None:
        _reject("UnauthorizedRedemption", "asset has no issuer")
    if not _identity_authorised(state, owner, tx["signers"]):
        _reject("UnauthorizedRedemption", "only the owner may surrender this claim")
    if not _identity_authorised(state, cls["issuer"], tx["signers"]):
        _reject("UnauthorizedRedemption", "only the issuer may honour this claim")
    for oid in body["objects"]:
        obj = nxt.objects.get(oid)
        if obj:
            obj["state"] = 1


def _resolve_leg(state: State, tx, leg):
    total_in = 0
    asset = None
    for inp in leg["inputs"]:
        obj = state.objects.get(inp)
        if not obj:
            _reject("ObjectNotFound", f'object {inp} missing')
        if obj["state"] != 0:
            _reject("DoubleSpend", f'object {inp} already spent')
        if obj["lock"] is not None:
            l = state.locks.get(obj["lock"])
            active = (l is None) or (l["expiresAt"] is None) or (tx["timestamp"] < l["expiresAt"])
            if active:
                _reject("ObjectLocked", f'object {inp} locked')
        if asset is None:
            asset = obj["asset"]
        elif asset != obj["asset"]:
            _reject("AssetClassMismatch", "the inputs of one exchange leg belong to different asset classes")
        total_in += obj["amount"]
    total_out = 0
    for out in leg["outputs"]:
        if out["to"] not in state.identities:
            _reject("UnknownIdentity", "unknown recipient")
        if out["amount"] == 0:
            _reject("ZeroAmount", "zero amount")
        total_out += out["amount"]
    if total_in != total_out:
        _reject("ConservationViolation", f"a leg's inputs {total_in} != outputs {total_out}")
    return asset


def _authorise_leg(state: State, tx, leg, spent_map) -> None:
    delegates = {s["identity"] for s in tx["signers"]}
    for inp in leg["inputs"]:
        obj = state.objects.get(inp)
        owner = obj["owner"]
        if _identity_authorised(state, owner, tx["signers"]):
            continue
        mandate = None
        for m in state.mandates.values():
            if m["principal"] == owner and m["delegate"] in delegates and m["id"] not in state.revoked and _has_transfer(m):
                mandate = m
                break
        if not mandate:
            _reject("NoAuthority", f'no signer is owner {owner} or a delegate')
        if not _identity_authorised(state, mandate["delegate"], tx["signers"]):
            _reject("UntrustedDevice", "delegate device not trusted")
        spent = spent_map.get(mandate["id"], 0)
        for out in leg["outputs"]:
            if out["to"] == owner:
                continue
            denied = _evaluate(
                mandate,
                {"permission": PERM["Transfer"], "principal": owner, "delegate": mandate["delegate"],
                 "asset": obj["asset"], "amount": out["amount"], "recipient": out["to"],
                 "domain": tx["domain"], "now": tx["timestamp"]},
                spent,
            )
            if denied:
                _reject("MandateDenied", f"mandate denied: {denied}")
            spent += out["amount"]
        spent_map[mandate["id"]] = spent


def _add_exchange_output(nxt: State, asset, out, txid: str, index: int) -> None:
    oid = object_id(asset, out["amount"], out["to"], txid, index)
    nxt.objects[oid] = {
        "id": oid, "asset": asset, "amount": out["amount"], "owner": out["to"],
        "lock": None, "state": 0, "createdBy": txid, "index": index,
    }


def _exchange(state: State, nxt: State, tx, body) -> None:
    if len(body["legA"]["inputs"]) == 0 or len(body["legB"]["inputs"]) == 0:
        _reject("EmptyTransfer", "an exchange has two legs, each with at least one input")
    asset_a = _resolve_leg(state, tx, body["legA"])
    asset_b = _resolve_leg(state, tx, body["legB"])
    spent_map = dict(state.mandate_spent)
    _authorise_leg(state, tx, body["legA"], spent_map)
    _authorise_leg(state, tx, body["legB"], spent_map)
    for inp in list(body["legA"]["inputs"]) + list(body["legB"]["inputs"]):
        obj = nxt.objects.get(inp)
        if obj:
            obj["state"] = 1
    txid = tx_id_of(tx)
    index = 0
    for out in body["legA"]["outputs"]:
        _add_exchange_output(nxt, asset_a, out, txid, index)
        index += 1
    for out in body["legB"]["outputs"]:
        _add_exchange_output(nxt, asset_b, out, txid, index)
        index += 1
    nxt.mandate_spent = spent_map


def _lease(state: State, nxt: State, tx, body) -> None:
    oid = body["object"]
    obj = state.objects.get(oid)
    if not obj:
        _reject("ObjectNotFound", f'object {oid} missing')
    if (obj.get("domain") or state.domain) != state.domain:
        _reject("DomainMismatch", f'object {oid} belongs to another domain')
    if obj["state"] != 0:
        _reject("DoubleSpend", f'object {oid} already spent')
    if obj["lock"] is not None:
        l = state.locks.get(obj["lock"])
        active = (l is None) or (l["expiresAt"] is None) or (tx["timestamp"] < l["expiresAt"])
        if active:
            _reject("ObjectLocked", f'object {oid} already encumbered')
    owner = obj["owner"]
    if not _identity_authorised(state, owner, tx["signers"]):
        _reject("NoAuthority", "only the owner may lease its object")
    if body["lessee"] not in state.identities:
        _reject("UnknownIdentity", "unknown lessee")
    if body["lessee"] == owner:
        _reject("LeaseToOwner", "a lease must name a counterparty other than the owner")
    if body["expiresAt"] <= tx["timestamp"]:
        _reject("LeaseExpired", "a lease's term must be in the future")
    lease_id = lock_id_of([oid], body["lessee"], "lease", tx["nonce"])
    nxt.locks[lease_id] = {"id": lease_id, "objects": [oid], "holder": body["lessee"], "reason": "lease", "expiresAt": body["expiresAt"]}
    leased = nxt.objects.get(oid)
    if leased:
        leased["lock"] = lease_id


def _pledge(state: State, nxt: State, tx, body) -> None:
    oid = body["object"]
    obj = state.objects.get(oid)
    if not obj:
        _reject("ObjectNotFound", f'object {oid} missing')
    if (obj.get("domain") or state.domain) != state.domain:
        _reject("DomainMismatch", f'object {oid} belongs to another domain')
    if obj["state"] != 0:
        _reject("DoubleSpend", f'object {oid} already spent')
    if obj["lock"] is not None:
        l = state.locks.get(obj["lock"])
        active = (l is None) or (l["expiresAt"] is None) or (tx["timestamp"] < l["expiresAt"])
        if active:
            _reject("ObjectLocked", f'object {oid} already encumbered')
    owner = obj["owner"]
    if not _identity_authorised(state, owner, tx["signers"]):
        _reject("NoAuthority", "only the owner may pledge its object")
    if body["pledgee"] not in state.identities:
        _reject("UnknownIdentity", "unknown pledgee")
    if body["pledgee"] == owner:
        _reject("PledgeToOwner", "a pledge must name a counterparty other than the owner")
    pledge_id = lock_id_of([oid], body["pledgee"], "pledge", tx["nonce"])
    nxt.locks[pledge_id] = {"id": pledge_id, "objects": [oid], "holder": body["pledgee"], "reason": "pledge", "expiresAt": None}
    pledged = nxt.objects.get(oid)
    if pledged:
        pledged["lock"] = pledge_id


def _lend(state: State, nxt: State, tx, body) -> None:
    oid = body["object"]
    obj = state.objects.get(oid)
    if not obj:
        _reject("ObjectNotFound", f'object {oid} missing')
    if (obj.get("domain") or state.domain) != state.domain:
        _reject("DomainMismatch", f'object {oid} belongs to another domain')
    if obj["state"] != 0:
        _reject("DoubleSpend", f'object {oid} already spent')
    if obj["lock"] is not None:
        l = state.locks.get(obj["lock"])
        active = (l is None) or (l["expiresAt"] is None) or (tx["timestamp"] < l["expiresAt"])
        if active:
            _reject("ObjectLocked", f'object {oid} already encumbered')
    for loan in state.loans.values():
        if loan["object"] == oid:
            _reject("ObjectOnLoan", "the object is already on loan")
    owner = obj["owner"]
    if not _identity_authorised(state, owner, tx["signers"]):
        _reject("NoAuthority", "only the owner may lend its object")
    if body["borrower"] not in state.identities:
        _reject("UnknownIdentity", "unknown borrower")
    if body["borrower"] == owner:
        _reject("LendToOwner", "a loan must name a counterparty other than the owner")
    if body["due"] <= tx["timestamp"]:
        _reject("LoanDue", "a loan's due date must be in the future")
    for loan in state.loans.values():
        if loan["borrower"] == body["borrower"] and loan["due"] <= tx["timestamp"]:
            _reject("BorrowerInDefault", "the borrower has an outstanding loan past its due date")
    lent = nxt.objects.get(oid)
    if lent:
        lent["owner"] = body["borrower"]
    nxt.loans[oid] = {"id": oid, "object": oid, "lender": owner, "borrower": body["borrower"], "due": body["due"]}


def _attest(state: State, nxt: State, tx, body) -> None:
    if body["attester"] not in state.identities:
        _reject("UnknownIdentity", "unknown attester")
    if body["subject"] not in state.identities:
        _reject("UnknownIdentity", "unknown subject")
    if not _identity_authorised(state, body["attester"], tx["signers"]):
        _reject("NoAuthority", "only the attester may attest")
    attestation_id = attestation_id_of(body["attester"], body["subject"], body["digest"])
    if attestation_id in state.attestations:
        _reject("AttestationExists", "this attestation is already recorded")
    nxt.attestations[attestation_id] = {
        "id": attestation_id, "attester": body["attester"], "subject": body["subject"], "digest": body["digest"],
    }


def _prove(state: State, nxt: State, tx, body) -> None:
    record = state.attestations.get(body["attestation"])
    if not record:
        _reject("AttestationNotFound", "the attestation is not recorded")
    if not _identity_authorised(state, record["attester"], tx["signers"]):
        _reject("NoAuthority", "only the attester may prove")


# ---------------------------------------------------------------------------
# Vector runners
# ---------------------------------------------------------------------------


def node_to_cbor(node):
    t = node["t"]
    if t in ("uint", "quantity"):
        return {"t": "uint", "v": int(node["v"])}
    if t in ("hash32", "bytes"):
        return {"t": "bytes", "v": _as_bytes(node["v"])}
    if t == "text":
        return {"t": "text", "v": node["v"]}
    if t == "bool":
        return {"t": "bool", "v": node["v"]}
    if t == "null":
        return {"t": "null"}
    if t == "array":
        return {"t": "array", "v": [node_to_cbor(item) for item in node["v"]]}
    if t == "map":
        return {"t": "map", "v": [(node_to_cbor(k), node_to_cbor(v)) for k, v in node["v"]]}
    raise ValueError(f"unknown node type {t}")


def encode_node(node) -> bytes:
    e = Encoder()

    def write(n) -> None:
        t = n["t"]
        if t == "uint":
            e.quantity(n["v"])
        elif t == "bytes":
            e.bytes_of(n["v"])
        elif t == "text":
            e.text(n["v"])
        elif t == "bool":
            e.bool(n["v"])
        elif t == "null":
            e.null()
        elif t == "array":
            e.array(len(n["v"]))
            for item in n["v"]:
                write(item)
        elif t == "map":
            e.map(len(n["v"]))
            for k, v in n["v"]:
                write(k)
                write(v)
        else:
            raise ValueError("bad node")

    write(node)
    return e.out()


def run_encoding(root):
    results = []
    all_ok = True
    for c in root.get("cases", []):
        ok = True
        detail = None
        try:
            produced = encode_node(node_to_cbor(c["value"])).hex()
            if produced != c["canonical_hex"]:
                raise ValueError(f'encoded {produced}, expected {c["canonical_hex"]}')
            decode_value(_as_bytes(c["canonical_hex"]))
        except Exception as error:  # noqa: BLE001 - any error is a failed case
            ok = False
            detail = str(error)
            all_ok = False
        results.append({"id": c.get("id", ""), "ok": ok, "detail": detail})
    return {"passed": all_ok, "results": results}


def run_rejections(root):
    results = []
    all_ok = True
    for c in root.get("cases", []):
        ok = True
        detail = None
        try:
            decode_value(_as_bytes(c["canonical_hex"]))
            ok = False
            detail = "decoded, but must be refused"
            all_ok = False
        except Exception:  # noqa: BLE001 - refusal is exactly what is required
            ok = True
        results.append({"id": c.get("id", ""), "ok": ok, "detail": detail})
    return {"passed": all_ok, "results": results}


def run_scenario(root):
    results = []
    all_ok = True

    def push(cid, ok, detail=None) -> None:
        nonlocal all_ok
        if not ok:
            all_ok = False
        results.append({"id": cid, "ok": ok, "detail": detail})

    sid = root.get("id", "scenario")
    domain = _sha256(f"UVO/scenario/domain/{sid}".encode("utf-8")).hex()
    chain = _sha256(f"UVO/scenario/chain/{sid}".encode("utf-8")).hex()
    state = State(domain)
    entities = {}
    assets = {}
    for a in root.get("assets", []):
        issuer = entity_of(a["issuer"]) if a.get("issuer") else None
        class_id = asset_id(a.get("symbol") or a.get("name"), a.get("decimals", 0), issuer, domain)
        assets[a["name"]] = {"id": class_id}
        state.assets[class_id] = {"id": class_id, "issuer": issuer}

    refs = {}
    attested = {}
    locks = {}
    mandated = {}
    clock = 0

    def ensure(name):
        if name not in entities:
            entities[name] = entity_of(name)
        return entities[name]

    for op in root.get("ops", []):
        clock += 1
        op_id = op.get("id", "")
        expect = op.get("expect") or {}
        expect_ok = expect.get("ok", True)
        expect_code = expect.get("code", None)
        invalid = set(op.get("signature_invalid", []))

        body = None
        created = None
        proved_attestation = None
        lock_created = None
        mandate_created = None
        try:
            opk = op["op"]
            if opk in ("identity", "identity_update"):
                body = {
                    "kind": "BindIdentity", "identity": ensure(op["name"]), "root": root_of(op["name"]),
                    "devices": [device_of(d) for d in op.get("devices", [])],
                    "viaRecovery": op.get("via_recovery", False),
                }
            elif opk == "issue":
                asset = assets.get(op["asset"])
                if not asset:
                    raise ValueError(f'unknown asset {op["asset"]}')
                to = ensure(op["to"])
                amount = int(op["amount"])
                created = {"asset": asset["id"], "outs": [(amount, to)]}
                body = {"kind": "Issue", "asset": asset["id"], "to": to, "amount": amount}
            elif opk == "transfer":
                inputs = []
                asset = None
                for ref in op.get("inputs", []):
                    r = refs.get(ref["op"])
                    if not r:
                        raise ValueError(f'unknown op ref {ref["op"]}')
                    amount, to = r["outs"][ref["index"]]
                    asset = r["asset"]
                    inputs.append(object_id(r["asset"], amount, to, r["txId"], ref["index"]))
                outputs = [{"to": ensure(o["to"]), "amount": int(o["amount"])} for o in op.get("outputs", [])]
                created = {"asset": asset, "outs": [(o["amount"], o["to"]) for o in outputs]} if asset else None
                body = {"kind": "Transfer", "inputs": inputs, "outputs": outputs, "memo": None}
            elif opk == "delegate":
                m = {
                    "principal": ensure(op["principal"]), "delegate": ensure(op["delegate"]),
                    "permissions": [PERM[p] for p in op.get("permissions", ["Transfer"])],
                    "limit": int(op["limit"]) if op.get("limit") is not None else None,
                    "asset": assets[op["asset"]]["id"] if op.get("asset") else None,
                    "domain": domain, "recipients": {"kind": "any", "list": []}, "validFrom": 0,
                    "expiresAt": op.get("expires_at"), "nonce": clock,
                    "delegatable": op.get("delegatable", False), "parent": None,
                }
                m["id"] = mandate_id_of(m)
                mandate_created = m["id"]
                body = {"kind": "Delegate", "mandate": m}
            elif opk == "lock":
                objects = []
                holder = None
                for ref in op.get("objects", []):
                    r = refs.get(ref["op"])
                    amount, to = r["outs"][ref["index"]]
                    if holder is None:
                        holder = to
                    objects.append(object_id(r["asset"], amount, to, r["txId"], ref["index"]))
                reason = op.get("reason", "lock")
                if holder is not None:
                    lock_created = lock_id_of(objects, holder, reason, clock)
                body = {"kind": "Lock", "objects": objects, "reason": reason, "expiresAt": None}
            elif opk in ("burn", "consume", "redeem"):
                objects = []
                for ref in op.get("objects", []):
                    r = refs.get(ref["op"])
                    amount, to = r["outs"][ref["index"]]
                    objects.append(object_id(r["asset"], amount, to, r["txId"], ref["index"]))
                kind = {"burn": "Burn", "consume": "Consume", "redeem": "Redeem"}[opk]
                body = {"kind": kind, "objects": objects}
            elif opk == "exchange":
                def build_leg(spec):
                    spec = spec or {}
                    inputs = []
                    for ref in spec.get("inputs", []):
                        r = refs.get(ref["op"])
                        amount, to = r["outs"][ref["index"]]
                        inputs.append(object_id(r["asset"], amount, to, r["txId"], ref["index"]))
                    outputs = [{"to": ensure(o["to"]), "amount": int(o["amount"])} for o in spec.get("outputs", [])]
                    return {"inputs": inputs, "outputs": outputs}

                body = {"kind": "Exchange", "legA": build_leg(op.get("leg_a")), "legB": build_leg(op.get("leg_b"))}
            elif opk == "lease":
                ref = op["object"]
                r = refs.get(ref["op"])
                if not r:
                    raise ValueError(f'unknown op ref {ref["op"]}')
                amount, to = r["outs"][ref["index"]]
                object_ = object_id(r["asset"], amount, to, r["txId"], ref["index"])
                lessee = ensure(op["lessee"])
                body = {"kind": "Lease", "object": object_, "lessee": lessee, "expiresAt": op["expires_at"]}
                lock_created = lock_id_of([object_], lessee, "lease", clock)
            elif opk == "pledge":
                ref = op["object"]
                r = refs.get(ref["op"])
                if not r:
                    raise ValueError(f'unknown op ref {ref["op"]}')
                amount, to = r["outs"][ref["index"]]
                object_ = object_id(r["asset"], amount, to, r["txId"], ref["index"])
                pledgee = ensure(op["pledgee"])
                body = {"kind": "Pledge", "object": object_, "pledgee": pledgee}
                lock_created = lock_id_of([object_], pledgee, "pledge", clock)
            elif opk == "lend":
                ref = op["object"]
                r = refs.get(ref["op"])
                if not r:
                    raise ValueError(f'unknown op ref {ref["op"]}')
                amount, to = r["outs"][ref["index"]]
                object_ = object_id(r["asset"], amount, to, r["txId"], ref["index"])
                body = {"kind": "Lend", "object": object_, "borrower": ensure(op["borrower"]), "due": op["due"]}
            elif opk == "attest":
                body = {
                    "kind": "Attest", "attester": ensure(op["attester"]),
                    "subject": ensure(op["subject"]), "digest": op["digest"],
                }
                proved_attestation = attestation_id_of(body["attester"], body["subject"], body["digest"])
            elif opk == "prove":
                ref = op.get("attestation") or {}
                if isinstance(ref.get("id"), str):
                    aid = ref["id"]
                else:
                    found = attested.get(ref.get("op"))
                    if not found:
                        raise ValueError(f'unknown attestation reference {ref.get("op")}')
                    aid = found
                body = {"kind": "Prove", "attestation": aid}
            elif opk == "unlock":
                ref = op.get("lock") or {}
                if isinstance(ref.get("id"), str):
                    lid = ref["id"]
                else:
                    found = locks.get(ref.get("op"))
                    if not found:
                        raise ValueError(f'unknown lock reference {ref.get("op")}')
                    lid = found
                body = {"kind": "Unlock", "lock": lid}
            elif opk == "revoke_mandate":
                ref = op.get("mandate") or {}
                if isinstance(ref.get("id"), str):
                    mid = ref["id"]
                else:
                    found = mandated.get(ref.get("op"))
                    if not found:
                        raise ValueError(f'unknown mandate reference {ref.get("op")}')
                    mid = found
                body = {"kind": "RevokeMandate", "mandate": mid, "reason": None}
            else:
                raise ValueError(f"unknown op {opk}")
        except Exception as error:  # noqa: BLE001 - a build error is a failed op
            push(op_id, False, str(error))
            continue

        signers = [{"identity": ensure(s["identity"]), "device": device_of(s["device"])} for s in op.get("signers", [])]
        auth = set()
        for i, s in enumerate(op.get("signers", [])):
            if s["device"] not in invalid:
                auth.add(f'{signers[i]["identity"]}:{signers[i]["device"]}')

        tx = {"domain": domain, "chain": chain, "timestamp": clock, "nonce": clock, "body": body, "signers": signers}
        id32 = tx_id_of(tx)
        accepted = False
        code = None
        detail = None
        try:
            nxt = apply_tx(state, tx, auth)
            state.objects = nxt.objects
            state.assets = nxt.assets
            state.identities = nxt.identities
            state.mandates = nxt.mandates
            state.mandate_spent = nxt.mandate_spent
            state.revoked = nxt.revoked
            state.locks = nxt.locks
            state.loans = nxt.loans
            state.attestations = nxt.attestations
            state.applied = nxt.applied
            accepted = True
        except Rejection as error:
            code = error.code
            detail = error.detail
        except Exception as error:  # noqa: BLE001 - a bug, reported per op
            push(op_id, False, f"implementation error: {error}")
            continue

        if accepted and created:
            refs[op_id] = {"asset": created["asset"], "outs": created["outs"], "txId": id32}
        if accepted and proved_attestation:
            attested[op_id] = proved_attestation
        if accepted and lock_created:
            locks[op_id] = lock_created
        if accepted and mandate_created:
            mandated[op_id] = mandate_created

        if expect_ok and accepted:
            push(op_id, True)
        elif (not expect_ok) and (not accepted) and (expect_code is None or expect_code == code):
            push(op_id, True)
        elif (not expect_ok) and accepted:
            push(op_id, False, "expected a rejection but was accepted")
        else:
            got = "accept" if accepted else code
            want = "accept" if expect_ok else expect_code
            push(op_id, False, f"expected {want}, got {got}: {detail}")

    for name, expected in (root.get("expect") or {}).get("final", {}).items():
        identity = entity_of(name)
        total = sum(state.balance_of(identity, a["id"]) for a in assets.values())
        push(f"balance:{name}", total == int(expected), None if total == int(expected) else f"expected {expected}, got {total}")
    expect = root.get("expect") or {}
    if expect.get("total") is not None:
        total = sum(state.total_supply(a["id"]) for a in assets.values())
        push("supply:total", total == int(expect["total"]), None if total == int(expect["total"]) else f'expected {expect["total"]}, got {total}')

    return {"passed": all_ok, "results": results}


# ---------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------


def main(argv) -> int:
    if len(argv) < 2:
        sys.stderr.write("usage: python run.py <vector-file>\n")
        return 2
    file = argv[1]
    try:
        with open(file, "r", encoding="utf-8-sig") as fh:
            root = json.load(fh)
    except Exception as error:  # noqa: BLE001 - bad usage is exit 2
        sys.stderr.write(f"cannot read {file}: {error}\n")
        return 2
    kind = root.get("kind")
    if kind == "encoding":
        outcome = run_encoding(root)
    elif kind == "rejections":
        outcome = run_rejections(root)
    elif kind == "scenario":
        outcome = run_scenario(root)
    else:
        sys.stderr.write(f"unknown kind {kind}\n")
        return 2
    line = json.dumps(
        {"impl": "independent-python", "file": file, "kind": kind, "passed": outcome["passed"], "results": outcome["results"]},
        separators=(",", ":"),
    )
    sys.stdout.write(line + "\n")
    return 0 if outcome["passed"] else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
