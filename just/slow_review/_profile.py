"""cProfile the SymPy side of items and name the hot functions.

For each item the SymPy worker runs once under cProfile (body only). The
summary keeps, per item, the top functions by exclusive time and the top
SymPy functions by inclusive time (excluding the test or benchmark frame and
generic dispatch wrappers), with module-relative paths.
"""

from __future__ import annotations

import json
import pstats
import tempfile
from pathlib import Path

import _pool
from _items import OUT, argv_for

GENERIC = ("__call__", "wrapper", "__new__", "__cacheit", "wrapped", "<module>",
           "func_wrapper", "<lambda>", "__sympifyit_wrapper", "binary_op_wrapper",
           "_func", "func", "doit")


def short(path: str) -> str:
    marker = "site-packages/"
    return path.split(marker, 1)[1] if marker in path else Path(path).name


def summarize(stats_path: Path, top=12):
    stats = pstats.Stats(str(stats_path))
    total = stats.total_tt or 1e-9
    entries = []
    for (file, line, name), (cc, nc, tt, ct, _callers) in stats.stats.items():
        entries.append({"func": f"{short(file)}:{line}({name})", "self_s": tt, "cum_s": ct,
                        "calls": nc, "sympy": "sympy/" in file and "/tests/" not in file})
    by_self = sorted(entries, key=lambda e: -e["self_s"])[:top]
    inclusive = [e for e in entries if e["sympy"] and not any(
        e["func"].endswith(f"({g})") for g in GENERIC)]
    by_cum = sorted(inclusive, key=lambda e: -e["cum_s"])[:top]

    def fmt(rows):
        return [{"func": e["func"], "self_s": round(e["self_s"], 3), "cum_s": round(e["cum_s"], 3),
                 "share_cum": round(e["cum_s"] / total, 3), "calls": e["calls"]} for e in rows]

    return {"profiled_s": round(total, 3), "top_self": fmt(by_self), "top_inclusive": fmt(by_cum)}


def profile(ids, timeout=300.0, engine="sympy"):
    directory = OUT / "profiles"
    directory.mkdir(parents=True, exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix="slow-review-prof-"))
    results = {}
    path = directory / f"{engine}-summary.json"
    if path.exists():
        results = json.loads(path.read_text(encoding="utf-8"))
    commit = _pool._env.require_checkout(_pool.ENV_PYTHON)["source_commit"]
    for ident in ids:
        if results.get(ident, {}).get("bela_source_commit") == commit:
            continue
        _pool.wait_for_quiet(print)
        safe = ident.replace("/", "_").replace(":", "_")
        stats_path = directory / f"{engine}-{safe}.pstats"
        out = scratch / "out.json"
        record = _pool.run_job(argv_for(ident, engine, out, profile=stats_path), timeout, out)
        entry = {"status": record.get("status"), "wall_s": (record.get("wall_ns") or 0) / 1e9,
                 "bela_source_commit": record["bela_source_commit"]}
        if stats_path.exists():
            entry.update(summarize(stats_path))
        results[ident] = entry
        path.write_text(json.dumps(results, indent=1) + "\n", encoding="utf-8")
        print(f"profiled {ident}: {entry['status']} {entry['wall_s']:.1f}s", flush=True)
    return results
