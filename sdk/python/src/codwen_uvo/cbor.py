"""Canonical CBOR codec for UVO-0002 (deterministic CBOR profile).

This is the codec a UVO signature is made over and a state commitment is taken
over, so it is strict on BOTH ends:

* the encoder can only produce the single canonical byte string for a value;
* the decoder refuses anything that is not already canonical.

It is ported from the independent implementation the differential conformance
harness runs (`conformance/implementations/independent-js/run.mjs`) and agrees
with it byte-for-byte on the frozen vectors.

Enforced rules (from spec/value/binary.md, RFC 8949 section 4.2.1):

* shortest-form integer heads; lengths are always definite;
* map keys are unique and sorted by their encoded bytes (strictly ascending);
* a large quantity is tag 2 (positive bignum) only above ``u64`` max, minimal,
  with no leading zero byte and at most 16 payload bytes;
* no floats, no negative integers, no tags other than 2, no indefinite items,
  no reserved additional-information values, no trailing bytes after the
  top-level value.

Values are represented with native Python types plus one wrapper for maps:

============================  ==================================
CBOR                          Python
============================  ==================================
unsigned integer              ``int`` (non-negative)
quantity (up to ``u128``)     ``int`` (non-negative)
byte string / ``Hash32``      ``bytes``
text string                   ``str``
array                         ``list``
map                           :class:`Map` (list of ``(key, value)``)
true / false                  ``True`` / ``False``
null                          ``None``
============================  ==================================
"""

from __future__ import annotations

import hashlib
from typing import Any, Iterable

__all__ = [
    "CborError",
    "Malformed",
    "NonCanonical",
    "Map",
    "Encoder",
    "Decoder",
    "encode",
    "decode",
    "sha256",
]

U64_MAX = 0xFFFFFFFFFFFFFFFF
U128_MAX = (1 << 128) - 1

_MAJOR_UINT = 0
_MAJOR_BYTES = 2
_MAJOR_TEXT = 3
_MAJOR_ARRAY = 4
_MAJOR_MAP = 5
_MAJOR_TAG = 6
_MAJOR_SIMPLE = 7

_TAG_POSITIVE_BIGNUM = 2
_SIMPLE_FALSE = 0xF4
_SIMPLE_TRUE = 0xF5
_SIMPLE_NULL = 0xF6

class CborError(ValueError):
    """Base class for every canonical-CBOR error raised by this module."""

class Malformed(CborError):
    """The input is not well-formed CBOR at all (truncated, reserved, ...)."""

class NonCanonical(CborError):
    """The input is well-formed CBOR but not in the canonical form UVO requires."""

def sha256(data: bytes) -> bytes:
    """Return the 32-byte SHA-256 digest of ``data`` (used by :mod:`codwen_uvo.ids`)."""

    return hashlib.sha256(data).digest()

class Map:
    """A CBOR map as an ordered list of ``(key, value)`` pairs.

    ``pairs`` is stored in the order given. The encoder re-sorts the pairs by
    their encoded key bytes (and refuses duplicates), and the decoder returns
    them already in strictly ascending order. Tuples are used so the class is
    comparable with the values the decoder produces.
    """

    __slots__ = ("pairs",)

    def __init__(self, pairs: Iterable[tuple[Any, Any]]) -> None:
        self.pairs: list[tuple[Any, Any]] = [(k, v) for k, v in pairs]

    def __eq__(self, other: object) -> bool:
        return isinstance(other, Map) and self.pairs == other.pairs

    def __ne__(self, other: object) -> bool:
        return not self.__eq__(other)

    def __repr__(self) -> str:
        return f"Map({self.pairs!r})"

def _head(major: int, value: int) -> bytes:
    """Encode a major-type header using the shortest form (rule C-1)."""

    value = int(value)
    if value < 0:
        raise ValueError("a CBOR header value must be non-negative")
    prefix = major << 5
    if value < 24:
        return bytes((prefix | value,))
    if value <= 0xFF:
        return bytes((prefix | 24, value))
    if value <= 0xFFFF:
        return bytes((prefix | 25,)) + value.to_bytes(2, "big")
    if value <= 0xFFFFFFFF:
        return bytes((prefix | 26,)) + value.to_bytes(4, "big")
    if value <= U64_MAX:
        return bytes((prefix | 27,)) + value.to_bytes(8, "big")
    raise ValueError("integer too large for a CBOR header")

def _quantity(value: int) -> bytes:
    """Encode an exact quantity: a plain uint, or a minimal tag-2 bignum above u64."""

    value = int(value)
    if value < 0:
        raise ValueError("a quantity must be non-negative")
    if value <= U64_MAX:
        return _head(_MAJOR_UINT, value)
    body = value.to_bytes((value.bit_length() + 7) // 8, "big")
    return _head(_MAJOR_TAG, _TAG_POSITIVE_BIGNUM) + _head(_MAJOR_BYTES, len(body)) + body

def _as_bytes(value: Any) -> bytes:
    if isinstance(value, (bytes, bytearray, memoryview)):
        return bytes(value)
    raise TypeError(f"expected a bytes-like value, got {type(value).__name__}")

class Encoder:
    """A growable buffer that can only write the canonical form of a value."""

    __slots__ = ("_buf",)

    def __init__(self) -> None:
        self._buf = bytearray()

    def head(self, major: int, value: int) -> None:
        self._buf += _head(major, value)

    def uint(self, value: int) -> None:
        self.head(_MAJOR_UINT, value)

    def quantity(self, value: int) -> None:
        self._buf += _quantity(value)

    def byte_string(self, value: Any) -> None:
        data = _as_bytes(value)
        self.head(_MAJOR_BYTES, len(data))
        self._buf += data

    def text(self, value: str) -> None:
        data = value.encode("utf-8")
        self.head(_MAJOR_TEXT, len(data))
        self._buf += data

    def array(self, length: int) -> None:
        self.head(_MAJOR_ARRAY, length)

    def map(self, length: int) -> None:
        self.head(_MAJOR_MAP, length)

    def boolean(self, value: bool) -> None:
        self._buf.append(_SIMPLE_TRUE if value else _SIMPLE_FALSE)

    def null(self) -> None:
        self._buf.append(_SIMPLE_NULL)

    def write_raw(self, data: bytes) -> None:
        self._buf += data

    def out(self) -> bytes:
        return bytes(self._buf)

def _write(enc: Encoder, value: Any) -> None:
    if value is None:
        enc.null()
        return
    if isinstance(value, bool):
        enc.boolean(value)
        return
    if isinstance(value, int):
        enc.quantity(value)
        return
    if isinstance(value, (bytes, bytearray, memoryview)):
        enc.byte_string(value)
        return
    if isinstance(value, str):
        enc.text(value)
        return
    if isinstance(value, Map):
        entries: list[tuple[bytes, Any]] = []
        for key, item in value.pairs:
            entries.append((encode(key), item))
        entries.sort(key=lambda pair: pair[0])
        for index in range(1, len(entries)):
            if entries[index][0] == entries[index - 1][0]:
                raise NonCanonical("duplicate map key")
        enc.map(len(entries))
        for key_bytes, item in entries:
            enc.write_raw(key_bytes)
            _write(enc, item)
        return
    if isinstance(value, (list, tuple)):
        enc.array(len(value))
        for item in value:
            _write(enc, item)
        return
    raise TypeError(f"unsupported value for CBOR encoding: {type(value).__name__}")

def encode(value: Any) -> bytes:
    """Return the single canonical byte string for ``value``."""

    enc = Encoder()
    _write(enc, value)
    return enc.out()

class Decoder:
    """A strict decoder over an immutable byte string; it never normalises."""

    __slots__ = ("data", "pos")

    def __init__(self, data: bytes) -> None:
        self.data = bytes(data)
        self.pos = 0

    def _byte(self) -> int:
        if self.pos >= len(self.data):
            raise Malformed("unexpected end of input")
        byte = self.data[self.pos]
        self.pos += 1
        return byte

    def _take(self, count: int) -> bytes:
        if self.pos + count > len(self.data):
            raise Malformed("unexpected end of input")
        chunk = self.data[self.pos : self.pos + count]
        self.pos += count
        return chunk

    def head(self) -> tuple[int, int]:
        """Read a major-type header, enforcing the shortest form (rule C-1)."""

        initial = self._byte()
        major = initial >> 5
        additional = initial & 0x1F
        if additional <= 23:
            value = additional
        elif additional == 24:
            value = self._byte()
            if value < 24:
                raise NonCanonical("non-shortest integer encoding")
        elif additional == 25:
            value = int.from_bytes(self._take(2), "big")
            if value <= 0xFF:
                raise NonCanonical("non-shortest integer encoding")
        elif additional == 26:
            value = int.from_bytes(self._take(4), "big")
            if value <= 0xFFFF:
                raise NonCanonical("non-shortest integer encoding")
        elif additional == 27:
            value = int.from_bytes(self._take(8), "big")
            if value <= 0xFFFFFFFF:
                raise NonCanonical("non-shortest integer encoding")
        elif additional <= 30:
            raise Malformed("reserved additional information")
        else:
            raise NonCanonical("indefinite-length item")
        return major, value

    def uint(self) -> int:
        major, value = self.head()
        if major != _MAJOR_UINT:
            raise Malformed("expected an unsigned integer")
        return value

    def quantity(self) -> int:
        if self.pos < len(self.data) and (self.data[self.pos] >> 5) == _MAJOR_TAG:
            major, tag = self.head()
            if major != _MAJOR_TAG or tag != _TAG_POSITIVE_BIGNUM:
                raise Malformed("only tag 2 is allowed")
            body = self.byte_string()
            if len(body) == 0:
                raise NonCanonical("zero bignum must be a plain integer")
            if body[0] == 0:
                raise NonCanonical("bignum with a leading zero byte")
            if len(body) > 16:
                raise Malformed("quantity exceeds 128 bits")
            value = int.from_bytes(body, "big")
            if value <= U64_MAX:
                raise NonCanonical("bignum used for a u64 value")
            return value
        return self.uint()

    def byte_string(self) -> bytes:
        major, value = self.head()
        if major != _MAJOR_BYTES:
            raise Malformed("expected a byte string")
        return self._take(value)

    def text(self) -> str:
        major, value = self.head()
        if major != _MAJOR_TEXT:
            raise Malformed("expected a text string")
        raw = self._take(value)
        try:
            return raw.decode("utf-8")
        except UnicodeDecodeError:
            raise Malformed("text is not valid UTF-8") from None

    def array(self) -> int:
        major, value = self.head()
        if major != _MAJOR_ARRAY:
            raise Malformed("expected an array")
        return value

    def map(self) -> int:
        major, value = self.head()
        if major != _MAJOR_MAP:
            raise Malformed("expected a map")
        return value

    def finish(self) -> None:
        if self.pos != len(self.data):
            raise NonCanonical("trailing bytes after the top-level value")

def _decode_inner(dec: Decoder) -> Any:
    if dec.pos >= len(dec.data):
        raise Malformed("unexpected end of input")
    peek = dec.data[dec.pos]
    major = peek >> 5

    if major == _MAJOR_UINT:
        return dec.uint()
    if major == 1:
        raise Malformed("negative integers are not allowed")
    if major == _MAJOR_BYTES:
        return dec.byte_string()
    if major == _MAJOR_TEXT:
        return dec.text()
    if major == _MAJOR_ARRAY:
        count = dec.array()
        return [_decode_inner(dec) for _ in range(count)]
    if major == _MAJOR_MAP:
        count = dec.map()
        pairs: list[tuple[Any, Any]] = []
        previous: bytes | None = None
        for _ in range(count):
            start = dec.pos
            key = _decode_inner(dec)
            key_bytes = dec.data[start : dec.pos]
            if previous is not None and key_bytes <= previous:
                raise NonCanonical("map keys are not strictly ascending")
            previous = key_bytes
            pairs.append((key, _decode_inner(dec)))
        return Map(pairs)
    if major == _MAJOR_TAG:
        return dec.quantity()

    if peek == _SIMPLE_FALSE:
        dec.pos += 1
        return False
    if peek == _SIMPLE_TRUE:
        dec.pos += 1
        return True
    if peek == _SIMPLE_NULL:
        dec.pos += 1
        return None
    if major == _MAJOR_SIMPLE:
        if (peek & 0x1F) in (25, 26, 27):
            raise Malformed("floats are not allowed")
        raise Malformed("unsupported simple value")
    raise Malformed("unsupported major type")

def decode(data: bytes) -> Any:
    """Strictly decode exactly one canonical CBOR value; refuse anything else."""

    dec = Decoder(data)
    value = _decode_inner(dec)
    dec.finish()
    return value
