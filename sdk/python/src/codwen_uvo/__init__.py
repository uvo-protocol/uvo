"""codwen-uvo: a Python SDK for the UVO protocol.

UVO (Universal Value Object) is an implementation-neutral standard for
representing, owning and transferring value across independent economic
domains. This package is a **client binding**, not a node: it implements the
deterministic core a client needs, so it can build canonical payloads,
derive the content-addressed identifiers and verify the conformance vectors.
It runs no network, holds no state and never has economic authority of its own.

Pieces:

* :mod:`codwen_uvo.cbor` — the canonical CBOR codec (encoder + strict decoder)
  from UVO-0002: the exact bytes a value maps to, and nothing else;
* :mod:`codwen_uvo.ids` — the content-derived identifiers
  (:func:`~codwen_uvo.ids.tagged_hash`, :func:`~codwen_uvo.ids.object_id`,
  :func:`~codwen_uvo.ids.asset_class_id`, :func:`~codwen_uvo.ids.lock_id`);
* :mod:`codwen_uvo.vectors` — the conformance runner over the frozen vectors.

Quick start::

    from codwen_uvo import encode, decode, Map
    from codwen_uvo import object_id, asset_class_id, verify_vectors

    encode(1_000)                                   # b'\\x19\\x03\\xe8'
    decode(b"\\x19\\x03\\xe8")                        # 1000
    ok, failures = verify_vectors(r"E:\\gh\\uvo\\conformance\\vectors")
"""

from __future__ import annotations

from .cbor import (
    CborError,
    Decoder,
    Encoder,
    Malformed,
    Map,
    NonCanonical,
    decode,
    encode,
    sha256,
)
from .ids import asset_class_id, lock_id, object_id, tagged_hash

__version__ = "0.1.0"

_LAZY_EXPORTS = frozenset({"verify_vectors", "main"})


def __getattr__(name: str):
    """Expose the conformance helpers lazily.

    Importing :mod:`codwen_uvo.vectors` eagerly here would pre-load the very
    module that ``python -m codwen_uvo.vectors`` runs as ``__main__``, which
    triggers a ``RuntimeWarning``. The PEP 562 hook keeps
    ``from codwen_uvo import verify_vectors`` working without importing the
    submodule until it is actually used.
    """

    if name in _LAZY_EXPORTS:
        from . import vectors

        return getattr(vectors, name)
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


__all__ = [
    "__version__",
    # cbor codec
    "encode",
    "decode",
    "Map",
    "Encoder",
    "Decoder",
    "sha256",
    "CborError",
    "Malformed",
    "NonCanonical",
    # content-derived ids
    "tagged_hash",
    "object_id",
    "asset_class_id",
    "lock_id",
    # conformance
    "verify_vectors",
    "main",
]
