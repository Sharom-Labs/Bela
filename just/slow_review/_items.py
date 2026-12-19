"""Rebuild a worker command line from an item id (paired pass, profiling)."""

from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT))

from just.realworld import _env  # noqa: E402

OUT = ROOT / "target/slow-review"
ENV_PYTHON = _env.python()
BENCH_REPO = OUT / "sympy_benchmarks"


def _rubi_line(ident):
    for line in (OUT / "rubi/targets.jsonl").open(encoding="utf-8"):
        row = json.loads(line)
        if row["id"] == ident:
            return row["line"]
    raise KeyError(ident)


def argv_for(ident: str, engine: str, out: Path, profile: Path | None = None):
    base = [str(ENV_PYTHON), "-B", "-W", "ignore"]
    if ident.startswith("sympy-test:"):
        rel, _, test = ident.removeprefix("sympy-test:").partition("::")
        argv = base + [str(HERE / "_test_worker.py"), engine, rel, test, str(out)]
    elif ident.startswith("sympy-bench:"):
        argv = base + [str(HERE / "_bench_worker.py"), engine, str(BENCH_REPO), "run",
                       ident.removeprefix("sympy-bench:"), str(out)]
    elif ident.startswith("rubi:"):
        argv = base + [str(HERE / "_rubi_worker.py"), engine, _rubi_line(ident), str(out)]
    elif ident.startswith(("fricas:", "reduce:")):
        safe = ident.replace("/", "_").replace(":", "_")
        argv = base + [str(HERE / "_cells_worker.py"), engine,
                       str(OUT / "problems/items" / f"{safe}.json"), str(out)]
    else:
        raise ValueError(f"no worker for {ident} (posts use the real-world runner)")
    if profile:
        argv += ["--profile", str(profile)]
    return argv


def source_of(ident: str) -> str:
    head = ident.split(":", 1)[0]
    return {
        "sympy-test": "sympy-tests",
        "sympy-bench": "sympy-benchmarks",
        "rubi": "rubi",
        "fricas": "fricas",
        "reduce": "reduce",
        "stackoverflow": "stackoverflow",
        "stack": "stack-notebooks",
        "marimo": "stack-notebooks",
    }.get(head, head)
