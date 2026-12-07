"""Content-derived identifiers for UVO (spec/value/objects.md).

Every identifier is a function of content and is domain-separated by a tag, so
that an id for one derivation can never collide with an id for another. This is
the same construction the independent JS implementation uses
(`conformance/implementations/independent-js/run.mjs`), ported exactly.

The primitive is::

    tagged_hash(domain, parts) =
        sha256( u64_be(len(domain)) || domain ||
                for each part: u64_be(len(part)) || part )

``len`` is a byte length and the length prefix is eight bytes big-endian, which
makes the concatenation unambiguous (a boundary can never be forged from the
bytes of two adjacent parts).

Convention: the three id functions return a **lowercase hex** string, matching
the JS reference and the spec's model, while :func:`tagged_hash` returns the raw
32-byte digest.
"""

from __future__ import annotations

from typing import Iterable, Optional

from .cbor import sha256

__all__ = [
    "tagged_hash",
    "object_id",
    "asset_class_id",
    "lock_id",
]

_ASSET_CLASS_DOMAIN = "UVO/1.0 asset-class"
_OBJECT_DOMAIN = "UVO/1.0 object"
_LOCK_DOMAIN = "UVO/1.0 lock"

def _as_bytes(value: object) -> bytes:
    """Accept a ``bytes``-like value or a lowercase/uppercase hex string."""

    if isinstance(value, (bytes, bytearray, memoryview)):
        return bytes(value)
    if isinstance(value, str):
        return bytes.fromhex(value)
    raise TypeError(f"expected bytes or a hex string, got {type(value).__name__}")

def _u64be(value: int) -> bytes:
    value = int(value)
    if not 0 <= value <= 0xFFFFFFFFFFFFFFFF:
        raise ValueError("length prefix must fit in an unsigned 64-bit integer")
    return value.to_bytes(8, "big")

def tagged_hash(domain: "str | bytes", parts: Iterable[bytes]) -> bytes:
    """Return ``sha256`` of the domain-separated, length-prefixed concatenation.

    ``domain`` is a tag (``str``, encoded UTF-8, or raw ``bytes``). Each element
    of ``parts`` must be ``bytes``-like; it is prefixed by its length as a
    big-endian ``u64``. The result is the raw 32-byte digest.
    """

    if isinstance(domain, str):
        domain_bytes = domain.encode("utf-8")
    else:
        domain_bytes = bytes(domain)
    chunks = [_u64be(len(domain_bytes)), domain_bytes]
    for part in parts:
        if not isinstance(part, (bytes, bytearray, memoryview)):
            raise TypeError(
                f"each part must be bytes-like, got {type(part).__name__}"
            )
        chunk = bytes(part)
        chunks.append(_u64be(len(chunk)))
        chunks.append(chunk)
    return sha256(b"".join(chunks))

def object_id(
    asset: "str | bytes",
    amount: int,
    owner: "str | bytes",
    created_by: "str | bytes",
    index: int,
) -> str:
    """Derive a value-object id: ``tagged_hash("UVO/1.0 object", ...)``.

    Parts, in order: the 32-byte asset-class id, the amount **as 16 bytes
    big-endian** (a full ``u128``, never minimal), the 32-byte owner id, the
    32-byte creating transaction id, and the output ``index`` as a ``u32``.
    Returns a lowercase hex string.
    """

    index = int(index)
    if not 0 <= index <= 0xFFFFFFFF:
        raise ValueError("object index must fit in an unsigned 32-bit integer")
    amount = int(amount)
    if not 0 <= amount <= (1 << 128) - 1:
        raise ValueError("amount must fit in an unsigned 128-bit integer")
    parts = [
        _as_bytes(asset),
        amount.to_bytes(16, "big"),
        _as_bytes(owner),
        _as_bytes(created_by),
        index.to_bytes(4, "big"),
    ]
    return tagged_hash(_OBJECT_DOMAIN, parts).hex()

def asset_class_id(
    symbol: "str | bytes",
    decimals: int,
    issuer: Optional["str | bytes"],
    domain: "str | bytes",
) -> str:
    """Derive an asset-class id: ``tagged_hash("UVO/1.0 asset-class", ...)``.

    Parts, in order: the symbol as UTF-8 bytes, ``decimals`` as a single byte,
    the 32-byte issuer id (32 zero bytes when ``issuer`` is ``None``), and the
    32-byte domain id. Returns a lowercase hex string.
    """

    symbol_bytes = symbol.encode("utf-8") if isinstance(symbol, str) else _as_bytes(symbol)
    decimals = int(decimals)
    if not 0 <= decimals <= 0xFF:
        raise ValueError("decimals must fit in a single byte")
    issuer_bytes = _as_bytes(issuer) if issuer is not None else bytes(32)
    parts = [symbol_bytes, bytes((decimals,)), issuer_bytes, _as_bytes(domain)]
    return tagged_hash(_ASSET_CLASS_DOMAIN, parts).hex()

def lock_id(
    objects: Iterable["str | bytes"],
    holder: "str | bytes",
    reason: "str | bytes",
    nonce: int,
) -> str:
    """Derive a lock id: ``tagged_hash("UVO/1.0 lock", ...)``.

    Parts, in order: one 32-byte id per covered object, the 32-byte holder id,
    the reason as UTF-8 bytes, and ``nonce`` as a ``u64``. The per-object length
    prefix keeps a lock over ``[a, b]`` distinct from a lock over a single
    object whose bytes happen to concatenate the same way. Returns lowercase hex.
    """

    parts = [_as_bytes(obj) for obj in objects]
    parts.append(_as_bytes(holder))
    reason_bytes = reason.encode("utf-8") if isinstance(reason, str) else _as_bytes(reason)
    parts.append(reason_bytes)
    nonce = int(nonce)
    if not 0 <= nonce <= 0xFFFFFFFFFFFFFFFF:
        raise ValueError("nonce must fit in an unsigned 64-bit integer")
    parts.append(nonce.to_bytes(8, "big"))
    return tagged_hash(_LOCK_DOMAIN, parts).hex()
