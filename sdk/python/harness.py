#!/usr/bin/env python3
"""Conformance harness adapter for the Python SDK (`codwen_uvo`).

The differential harness (`conformance/harness/run.mjs`) invokes each registered
implementation ONCE PER VECTOR FILE and grades the LAST line of stdout as a
single JSON object ``{passed, results:[{id, ok, detail}]}``. The SDK's own runner
(``codwen_uvo.vectors``) is directory-oriented and prints human-readable
``PASS``/``FAIL`` lines, so it cannot be registered directly. This thin adapter
re-runs the SDK codec (``encode`` / ``decode`` from ``codwen_uvo``) over one file
and emits the harness contract.

It is registered for the ``encoding`` and ``rejections`` kinds only: the SDK is a
codec binding, not an engine (see ``conformance/README.md``). It makes
``codwen_uvo`` importable by prepending the package's ``src`` directory to
``sys.path``, so it runs from the repository root with no ``PYTHONPATH`` set.

Usage: python sdk/python/harness.py <vector-file>
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

_SRC = Path(__file__).resolve().parent / "src"
if str(_SRC) not in sys.path:
    sys.path.insert(0, str(_SRC))

from codwen_uvo import Map, decode, encode  # noqa: E402


def _from_json_node(node: dict):
    """Convert one typed JSON vector value into the SDK's value model."""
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
        return Map((_from_json_node(key), _from_json_node(value)) for key, value in node["v"])
    raise ValueError(f"unknown vector node type {kind!r}")


def verify_document(document: dict):
    """Return ``(passed, results)`` for one vector document."""
    kind = document.get("kind")
    results: list[dict] = []
    all_ok = True

    if kind == "encoding":
        for case in document.get("cases", []):
            case_id = case.get("id", "<unnamed>")
            ok = True
            detail = None
            try:
                expected = str(case["canonical_hex"]).lower()
                value = _from_json_node(case["value"])
                produced = encode(value).hex()
                if produced != expected:
                    raise ValueError(f"produced {produced}, expected {expected}")
                decode(bytes.fromhex(expected))
            except Exception as error:  # noqa: BLE001 - any error is a failed case
                ok = False
                detail = str(error)
                all_ok = False
            results.append({"id": case_id, "ok": ok, "detail": detail})
    elif kind == "rejections":
        for case in document.get("cases", []):
            case_id = case.get("id", "<unnamed>")
            ok = True
            detail = None
            try:
                decode(bytes.fromhex(str(case["canonical_hex"])))
                ok = False
                detail = "decoded, but must be refused"
                all_ok = False
            except Exception:  # noqa: BLE001 - refusal is exactly what is required
                ok = True
            results.append({"id": case_id, "ok": ok, "detail": detail})
    else:
        raise ValueError(f"unsupported vector kind {kind!r}")

    return all_ok, results


def main(argv) -> int:
    if len(argv) < 2:
        sys.stderr.write("usage: python sdk/python/harness.py <vector-file>\n")
        return 2
    file = argv[1]
    try:
        document = json.loads(Path(file).read_text(encoding="utf-8-sig"))
    except Exception as error:  # noqa: BLE001 - bad usage is exit 2
        sys.stderr.write(f"sdk-python harness: cannot read {file}: {error}\n")
        return 2
    try:
        passed, results = verify_document(document)
    except Exception as error:  # noqa: BLE001 - an unsupported kind is exit 2
        sys.stderr.write(f"sdk-python harness: {error}\n")
        return 2
    line = json.dumps(
        {"impl": "sdk-python", "file": file, "kind": document.get("kind"), "passed": passed, "results": results},
        separators=(",", ":"),
    )
    sys.stdout.write(line + "\n")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
