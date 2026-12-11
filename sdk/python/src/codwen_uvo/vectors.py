"""Run the frozen UVO conformance vectors against the Python codec.

The vectors are the source of truth that two independent implementations must
agree on (`conformance/vectors/encoding.json`, `encoding-bodies.json` and
`rejections.json`):

* every **encoding** case names a typed value and the exact canonical CBOR bytes
    it must produce; the check encodes the value, compares the bytes, and reads
    them back to the same value. This covers both the value-level cases in
    ``encoding.json`` and the body-level cases in ``encoding-bodies.json`` - the
    latter pin the canonical bytes of the nine TxBody instructions of kinds 7..15
    (BURN, CONSUME, REDEEM, EXCHANGE, LEASE, PLEDGE, LEND, ATTEST, PROVE) that
    produce a transaction id in UVO-0005;
* every **rejection** case is a byte string a canonical decoder MUST refuse.

``encoding-bodies.json`` is optional: when it is absent the runner still passes
on the other two files and says so.

Run it with::

    python -m codwen_uvo.vectors E:\\gh\\uvo\\conformance\\vectors

Exit code is ``0`` when every case passes, ``1`` on any failure, ``2`` on bad
usage. The typed-value model mirrors the JSON vector format::

    {"t": "uint", "v": 0}          {"t": "quantity", "v": "18446744073709551616"}
    {"t": "bool", "v": true}       {"t": "null"}
    {"t": "text", "v": "abc"}      {"t": "bytes", "v": "deadbeef"}
    {"t": "hash32", "v": "<64 hex>"}
    {"t": "array", "v": [ ... ]}   {"t": "map", "v": [[key, value], ...]}
"""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any, Iterable, Optional

from .cbor import Map, decode, encode

__all__ = ["verify_vectors", "main"]


def _from_json_node(node: dict) -> Any:
    """Convert one typed JSON vector value into the Python representation."""

    kind = node.get("t")
    if kind in ("uint", "quantity"):
        return int(node["v"])
    if kind == "bool":
        return bool(node["v"])
    if kind == "null":
        return None
    if kind == "text":
        return str(node["v"])
    if kind in ("bytes", "hash32"):
        return bytes.fromhex(node["v"])
    if kind == "array":
        return [_from_json_node(item) for item in node["v"]]
    if kind == "map":
        return Map(
            (_from_json_node(key), _from_json_node(value)) for key, value in node["v"]
        )
    raise ValueError(f"unknown vector node type {kind!r}")


def _load_cases(path: Path) -> list[dict]:
    document = json.loads(path.read_text(encoding="utf-8"))
    return list(document.get("cases", []))


def _load_cases_or_none(path: Path) -> Optional[list[dict]]:
    """Load a vector file, or ``None`` when the file is absent."""

    if not path.exists():
        return None
    return _load_cases(path)


def _check_encoding(case: dict, failures: list[str]) -> None:
    case_id = case.get("id", "<unnamed>")
    expected_hex = str(case["canonical_hex"]).lower()
    try:
        value = _from_json_node(case["value"])
        produced = encode(value).hex()
        if produced != expected_hex:
            failures.append(
                f"encoding {case_id}: produced {produced}, expected {expected_hex}"
            )
            return
        decoded = decode(bytes.fromhex(expected_hex))
        if decoded != value:
            failures.append(
                f"encoding {case_id}: decoded {decoded!r} but the value was {value!r}"
            )
    except Exception as error:  # noqa: BLE001 - any error is a failed case
        failures.append(f"encoding {case_id}: {error}")


def _check_rejection(case: dict, failures: list[str]) -> None:
    case_id = case.get("id", "<unnamed>")
    raw = bytes.fromhex(str(case["canonical_hex"]))
    try:
        decoded = decode(raw)
    except Exception:  # noqa: BLE001 - refusal is exactly what is required
        return
    failures.append(
        f"rejection {case_id}: decoded {decoded!r} but the input must be refused"
    )


def verify_vectors(directory: "str | Path") -> tuple[bool, list[str]]:
    """Verify every encoding and rejection case in ``directory``.

    ``directory`` must contain ``encoding.json`` and ``rejections.json`` and may
    contain ``encoding-bodies.json``, whose cases are checked with the same two
    assertions as ``encoding.json`` (canonical bytes produced, and a round-trip
    back to the same value). A missing ``encoding-bodies.json`` is skipped rather
    than failing the run. Returns ``(ok, failures)`` where ``ok`` is ``True``
    only when the failure list is empty, and each entry of ``failures`` names the
    case and what went wrong.
    """

    base = Path(directory)
    failures: list[str] = []

    for case in _load_cases(base / "encoding.json"):
        _check_encoding(case, failures)
    bodies = _load_cases_or_none(base / "encoding-bodies.json")
    if bodies is not None:
        for case in bodies:
            _check_encoding(case, failures)
    for case in _load_cases(base / "rejections.json"):
        _check_rejection(case, failures)

    return (not failures, failures)


def _count_cases(directory: Path) -> tuple[int, int, int]:
    """Return ``(values, bodies, rejections)``; a missing file counts as zero."""

    values = _load_cases_or_none(directory / "encoding.json")
    bodies = _load_cases_or_none(directory / "encoding-bodies.json")
    rejections = _load_cases_or_none(directory / "rejections.json")
    return (
        len(values) if values is not None else 0,
        len(bodies) if bodies is not None else 0,
        len(rejections) if rejections is not None else 0,
    )


def main(argv: Optional[Iterable[str]] = None) -> int:
    """Command-line entry point: verify the vectors in one directory."""

    args = list(sys.argv[1:] if argv is None else argv)
    if not args:
        print("usage: python -m codwen_uvo.vectors <vectors-directory>", file=sys.stderr)
        return 2

    directory = Path(args[0])
    ok, failures = verify_vectors(directory)
    for failure in failures:
        print(f"FAIL {failure}")

    if ok:
        try:
            values, bodies, rejections = _count_cases(directory)
        except Exception:  # noqa: BLE001 - the pass line is cosmetic
            values = bodies = rejections = 0
        if not (directory / "encoding-bodies.json").exists():
            print(
                f"SKIP codwen-uvo vectors: encoding-bodies.json not present in {directory}"
            )
        total = values + bodies
        print(
            f"PASS codwen-uvo vectors: {total} encoding cases "
            f"({values} values + {bodies} bodies) and {rejections} rejections in {directory}"
        )
    else:
        print(f"FAIL codwen-uvo vectors: {len(failures)} failure(s) in {directory}")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
