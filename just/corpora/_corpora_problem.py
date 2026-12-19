"""Problems: the converters' common output.

A problem is a JSON-able dict:

    id        "<corpus>/<file>:<line>[#k]", stable across runs
    corpus    fricas | reduce | fungrim | symengine
    kind      integrate | definite | limit | value | diff | identity
    raw       the source text it came from
    symbols   {name: {assumption: True}}; code names a symbol ``s_<name>``
    expr      code (SymPy syntax) of the main expression
    var       symbol name (integrate, definite, limit, diff)
    a, b      code: definite-integral bounds
    point     code: limit point; dir: "+", "-" or "+-"
    expected  code of the expected answer, or None when the check needs
              none (an indefinite integral is checked by differentiation)
    lhs, rhs  code (identity); conditions: code of predicates on the
              symbols that sample points must satisfy (identity)
    note      free text (e.g. "xfail in FriCAS")

Code is Python source over names that SymPy and bela both export
(``_corpora_worker.namespace``).
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import json


def make(corpus, file, line, kind, raw, symbols=(), **fields) -> dict:
    p = {
        "id": f"{corpus}/{file}:{line}",
        "corpus": corpus,
        "kind": kind,
        "raw": raw,
        "symbols": {s: {} for s in sorted(symbols)}
        if not isinstance(symbols, dict)
        else symbols,
    }
    p.update(fields)
    return p


def dedupe(problems: list[dict]) -> list[dict]:
    """Drop repeats (same kind and code) and make ids unique."""
    seen, out, ids = set(), [], {}
    for p in problems:
        key = json.dumps(
            {k: v for k, v in p.items() if k not in ("id", "raw", "note")},
            sort_keys=True,
        )
        if key in seen:
            continue
        seen.add(key)
        n = ids.get(p["id"], 0)
        ids[p["id"]] = n + 1
        if n:
            p = {**p, "id": f"{p['id']}#{n}"}
        out.append(p)
    return out


def write_jsonl(path: Path, problems) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w") as f:
        for p in problems:
            f.write(json.dumps(p, sort_keys=True) + "\n")


def read_jsonl(path: Path) -> list[dict]:
    with path.open() as f:
        return [json.loads(line) for line in f if line.strip()]
