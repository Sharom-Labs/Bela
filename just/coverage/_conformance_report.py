"""Pure parts of just/coverage/conformance.py: the history record, the terminal
table, the delta against the last record and the slowest-relative list."""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import json

MEASURES = ("tests", "doctests", "api")


def pct(pair) -> float | None:
    return 100 * pair[0] / pair[1] if pair and pair[1] else None


def totals(per_module: dict) -> list[int]:
    return [
        sum(p for p, _ in per_module.values()),
        sum(t for _, t in per_module.values()),
    ]


def compact_speed(summary: dict | None) -> dict | None:
    if not summary or not summary.get("n"):
        return None
    keys = ("n", "median", "geomean", "total", "slower")
    return {
        k: round(v, 4) if isinstance(v, float) else v
        for k, v in summary.items()
        if k in keys
    }


def build_record(
    meta: dict, correctness: dict, speed_modules: dict, speed_total
) -> dict:
    """One history line: {meta..., "modules": {m: {...}}, "totals": {...}}."""
    names = set(speed_modules)
    for per_module in correctness.values():
        names |= set(per_module)
    modules = {}
    for m in sorted(names):
        row = {k: correctness[k].get(m) for k in MEASURES if k in correctness}
        if speed_modules:
            row["speed"] = compact_speed(speed_modules.get(m))
        modules[m] = row
    total = {k: totals(v) for k, v in correctness.items()}
    if speed_total is not None:
        total["speed"] = compact_speed(speed_total)
    return {**meta, "modules": modules, "totals": total}


def last_record(path: Path) -> dict | None:
    if not path.exists():
        return None
    lines = [
        line for line in path.read_text(encoding="utf-8").splitlines() if line.strip()
    ]
    return json.loads(lines[-1]) if lines else None


def append_record(path: Path, record: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a", encoding="utf-8") as f:
        f.write(json.dumps(record, sort_keys=True) + "\n")


def _cell_pct(pair, before) -> str:
    value = pct(pair)
    if value is None:
        return "-"
    text = f"{value:.1f}"
    old = pct(before) if before is not None else None
    if old is not None and round(value - old, 1):
        text += f" ({value - old:+.1f})"
    return text


def _cell_speed(speed, before) -> str:
    if not speed:
        return "-"
    text = f"{speed['geomean']:.2f}x/{speed['median']:.2f}x"
    if before and before.get("geomean"):
        text += f" ({speed['geomean'] / before['geomean']:.2f})"
    return text


def table(record: dict, previous: dict | None = None) -> list[str]:
    """Rows: module, tests %, doctests %, API %, speed (geomean/median)."""
    old = (previous or {}).get("modules", {})
    head = [
        "module",
        "tests %",
        "(pass/total)",
        "doctests %",
        "API %",
        "speed geo/med (n)",
    ]
    rows = []

    def row(name, values, before):
        cells = [name]
        for k in MEASURES:
            pair = values.get(k)
            cells.append(_cell_pct(pair, (before or {}).get(k)))
            if k == "tests":
                cells.append(f"{pair[0]}/{pair[1]}" if pair else "-")
        speed = values.get("speed")
        cells.append(
            _cell_speed(speed, (before or {}).get("speed"))
            + (f" ({speed['n']})" if speed else "")
        )
        return cells

    def tests_total(item):
        pair = item[1].get("tests") or [0, 0]
        return (-pair[1], item[0])

    for name, values in sorted(record["modules"].items(), key=tests_total):
        rows.append(row(name, values, old.get(name)))
    rows.append(row("TOTAL", record["totals"], (previous or {}).get("totals")))
    widths = [max(len(r[i]) for r in [head, *rows]) for i in range(len(head))]

    def fmt(cells):
        return "  ".join(
            c.ljust(w) if i == 0 else c.rjust(w)
            for i, (c, w) in enumerate(zip(cells, widths))
        )

    rule = "-" * len(fmt(head))
    return [fmt(head), rule, *map(fmt, rows[:-1]), rule, fmt(rows[-1])]


def slowest_lines(rows: list[dict]) -> list[str]:
    out = [f"{'sympy_bela ms':>10} {'sympy ms':>10} {'speedup':>8}  test"]
    for r in rows:
        out.append(
            f"{r['sympy_bela']['cpu'] * 1000:10.2f} {r['sympy']['cpu'] * 1000:10.2f} "
            f"{r['speedup']:7.3f}x  {r['file']}::{r['test']}"
        )
    return out
