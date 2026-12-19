"""Speed on heavy work, in absolute time.

A person does not notice 1 s against 1.1 s, but does notice 1 hour against
1.1 hours. So the headline compares total CAS time across heavy items
(either engine 5 CAS s or more, or killed) and reports hours saved. The
per-item geometric mean is secondary.

Item times come from the best measurement available: the long escalation
(final step), then the paired pass (mean of two runs per engine), then the
screening run. Completed cells are a lower bound for an unfinished engine.
"""

from __future__ import annotations

import math
import statistics

COMPARABLE = {"identical", "equivalent"}
SLOWER_MIN_S = 1.0
SLOWER_MIN_FRACTION = 0.05


def from_heavy(entry: dict, klass: str | None) -> dict:
    """An item time from a screening heavy-index item entry."""
    return {
        "id": entry["id"],
        "source": entry.get("source"),
        "class": klass,
        "measured": "screen",
        "sympy_s": entry.get("sympy_cas_s"),
        "bela_s": entry.get("bela_cas_s"),
        "sympy_program_s": entry["sympy_s"],
        "bela_program_s": entry["bela_s"],
        "sympy_bound": bool(entry["sympy_killed"]),
        "bela_bound": bool(entry["bela_killed"]),
        "sympy_instructions": entry.get("sympy_cas_instructions"),
        "bela_instructions": entry.get("bela_cas_instructions"),
    }


def from_paired(key: str, speed: dict, klass: str | None, source: str | None) -> dict:
    return {
        "id": key,
        "source": source,
        "class": klass,
        "measured": "paired",
        "sympy_s": speed.get("sympy_cas_s"),
        "sympy_program_s": speed["sympy_wall_s"],
        "bela_s": speed.get("bela_cas_s"),
        "bela_program_s": speed["bela_wall_s"],
        "sympy_bound": False,
        "bela_bound": False,
        "sympy_instructions": speed.get("sympy_cas_instructions"),
        "bela_instructions": speed.get("bela_cas_instructions"),
    }


def from_long(record: dict) -> dict:
    out = {"id": record["id"], "source": record.get("source"), "class": record.get("class"),
           "measured": f"long ({record['limit_s']:g} s)"}
    for field, engine in (("sympy", "sympy"), ("bela", "sympy_bela")):  # rename-bela: keep legacy key
        r = record.get(engine) or record[field]
        out[f"{field}_s"] = r.get("cas_s")
        out[f"{field}_program_s"] = r["wall_s"] if r["finished"] else r["bound_s"]
        out[f"{field}_bound"] = not r["finished"]
        out[f"{field}_instructions"] = r.get("cas_instructions")
    return out


def merge(screen: dict, paired: dict, long: dict) -> dict:
    """Prefer CAS measurements, breaking ties long > paired > screening."""
    result = {}
    for table in (screen, paired, long):
        for key, row in table.items():
            score = lambda r: sum(r.get(f"{e}_s") is not None for e in ("sympy", "bela"))  # rename-bela: keep legacy key
            if key not in result or score(row) >= score(result[key]):
                result[key] = row
    return result


def headline(times: dict) -> dict:
    both = [t for t in times.values()
            if t["class"] in COMPARABLE and not t["sympy_bound"] and not t["bela_bound"]
            and t["sympy_s"] and t["bela_s"]]
    total_s = sum(t["sympy_s"] for t in both)
    total_a = sum(t["bela_s"] for t in both)
    with_instr = [t for t in both if t["sympy_instructions"] and t["bela_instructions"]]
    instr_s = sum(t["sympy_instructions"] for t in with_instr)
    instr_a = sum(t["bela_instructions"] for t in with_instr)
    ratios = [t["sympy_s"] / t["bela_s"] for t in both]
    # One engine unfinished: the difference is at least the bound minus the
    # other engine's time. Only when the outputs agreed as far as both got
    # (class sympy-error or bela-error): a fast crash saves nothing.
    sympy_only = [t for t in times.values() if t["class"] == "sympy-error"
                  and t["sympy_bound"] and not t["bela_bound"] and t["bela_s"] is not None
                  and t["sympy_s"] is not None]
    bela_only = [t for t in times.values() if t["class"] == "bela-error"
                   and t["bela_bound"] and not t["sympy_bound"] and t["sympy_s"] is not None
                   and t["bela_s"] is not None]
    return {
        "items": len(both),
        "sympy_hours": total_s / 3600,
        "bela_hours": total_a / 3600,
        "speedup": total_s / total_a if total_a else None,
        "saved_hours": (total_s - total_a) / 3600,
        "speedup_instructions": instr_s / instr_a if instr_a else None,
        "instruction_items": len(with_instr),
        "geomean": math.exp(statistics.fmean(math.log(r) for r in ratios)) if ratios else None,
        "median": statistics.median(ratios) if ratios else None,
        "bela_finished_only": len(sympy_only),
        "saved_at_least_hours": sum(max(0, t["sympy_s"] - t["bela_s"]) for t in sympy_only) / 3600,
        "sympy_finished_only": len(bela_only),
        "lost_at_least_hours": sum(max(0, t["bela_s"] - t["sympy_s"]) for t in bela_only) / 3600,
        "neither_finished": sum(1 for t in times.values() if t["sympy_bound"] and t["bela_bound"]),
        "no_output": sum(t["class"] == "no-output" for t in times.values()),
        "not_comparable": sum(
            1 for t in times.values()
            if t["class"] not in COMPARABLE and not (t["sympy_bound"] or t["bela_bound"])
        ),
    }


def slower(rows: list, min_s: float = SLOWER_MIN_S, min_fraction: float = SLOWER_MIN_FRACTION) -> list:
    """Heavy items and cells where bela takes longer than SymPy by both more
    than `min_s` and more than `min_fraction`, ranked by seconds lost. An
    unfinished bela counts with its lower bound; an unfinished SymPy says
    nothing about bela being slower, so it is left out."""
    found = []
    for r in rows:
        s, a = r.get("sympy_s"), r.get("bela_s")
        if s is None or a is None or r.get("sympy_bound"):
            continue
        lost = a - s
        if lost > min_s and a > (1 + min_fraction) * s:
            found.append({**r, "lost_s": lost})
    return sorted(found, key=lambda r: -r["lost_s"])


def cell_row(entry: dict, klass: str | None) -> dict:
    """A heavy-index cell entry in the shape `slower` takes."""
    return {
        "id": entry["id"],
        "cell": entry["cell"],
        "calls": entry.get("calls"),
        "class": klass,
        "sympy_s": entry.get("sympy_cas_s"),
        "bela_s": entry.get("bela_cas_s"),
        "sympy_program_s": entry["sympy_s"],
        "bela_program_s": entry["bela_s"],
        "sympy_bound": bool(entry["sympy_killed"]),
        "bela_bound": bool(entry["bela_killed"]),
    }
