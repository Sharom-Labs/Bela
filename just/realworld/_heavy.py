"""The heavy index: where either engine takes 5 s or more, or is killed.

The threshold is in CAS seconds. Entries exist per item and per cell, from
the screening runs (repeat 0 of each engine). A kill bounds CAS time only
from completed cells. The separate program-time estimate charges the
interrupted cell with the remaining time limit. Ratios are bela / SymPy
(above 1: bela is slower).

heavy-items.txt lists the heavy items both engines finished (the paired
pass's input); heavy-killed.txt lists those either engine did not finish
within the limit, which need a separate longer-limit run.
"""

from __future__ import annotations

import json
from collections import defaultdict
from pathlib import Path

from just.realworld import _programs

THRESHOLD_S = 5.0


def _side(run):
    if run is None:
        return None
    killed = run["status"] in ("timeout", "memory")
    walls = [w / 1e9 if w else 0.0 for w in run["cell_wall_ns"]]
    instr = list(run["cell_instructions"])
    program = run["program"]["wall_ns"]
    total = program / 1e9 if program else None
    running = run.get("running_cell")
    if killed or not run["completed"]:
        spent = sum(walls) + (run["startup"]["wall_ns"] or 0) / 1e9
        rest = max(0.0, run.get("timeout_s", 0) - spent)
        if running is not None:
            while len(walls) < running:
                walls.append(0.0)
                instr.append(None)
            walls.append(rest)
            instr.append(None)
        total = sum(walls)
        if killed:
            total = max(total, run.get("timeout_s", 0) - (run["startup"]["wall_ns"] or 0) / 1e9)
    cell_cas = run.get("cell_cas", [])
    cas = run.get("cas")
    if not run["completed"] and any(c is not None for c in cell_cas):
        cas = {"wall_ns": sum(c["wall_ns"] for c in cell_cas if c is not None)}
    return {
        "cas": cas,
        "cell_cas": cell_cas,
        "status": run["status"],
        "killed": killed,
        "wall_s": total,
        "instructions": run["program"]["instructions"],
        "cell_wall_s": walls,
        "cell_instructions": instr,
        "running_cell": running if killed else None,
    }


def _cas_fields(s, a):
    fields = {}
    for side, cost in (("sympy", s), ("sympy_bela", a)):
        wall = (cost or {}).get("wall_ns")
        fields[f"{side}_cas_s"] = None if wall is None else wall / 1e9
        fields[f"{side}_cas_instructions"] = (cost or {}).get("instructions")
    return fields


def _reaches_threshold(cost, legacy_s, threshold):
    # Keep legacy runs usable for choosing items to remeasure, never as CAS times.
    return ((legacy_s or 0) if cost is None else cost["wall_ns"] / 1e9) >= threshold


def _ratio(a, b):
    return a / b if a and b else None


def build(runs: list, items: dict, out: Path, threshold: float = THRESHOLD_S) -> list:
    """The heavy entries, also written to heavy-index.jsonl and the item lists."""
    found = entries(runs, items, threshold)
    write(found, out)
    return found


def entries(runs: list, items: dict, threshold: float = THRESHOLD_S) -> list:
    """Heavy item and cell entries from the first run of each engine per item."""
    first = defaultdict(dict)
    for r in runs:
        if r.get("repeat") == 0 and r.get("attempt", 0) == 0:
            first[r["id"]].setdefault(r["engine"], r)
    entries = []
    for key, engines in first.items():
        s, a = _side(engines.get("sympy")), _side(engines.get("sympy_bela"))
        if s is None or a is None:
            continue
        item = items.get(key, {})
        cells = item.get("cells", [])
        base = {"id": key, "source": engines["sympy"]["source"]}
        heavy_item = any(r["killed"] or _reaches_threshold(r["cas"], r["wall_s"], threshold)
                         for r in (s, a))
        if heavy_item:
            entries.append(
                {
                    **base,
                    "cell": None,
                    "sympy_s": s["wall_s"],
                    "bela_s": a["wall_s"],
                    "sympy_killed": s["killed"],
                    "bela_killed": a["killed"],
                    "sympy_instructions": s["instructions"],
                    "bela_instructions": a["instructions"],
                    **_cas_fields(s["cas"], a["cas"]),
                    "ratio_wall": _ratio(a["wall_s"], s["wall_s"]),
                    "ratio_instructions": _ratio(a["instructions"], s["instructions"]),
                }
            )
        for i in range(max(len(s["cell_wall_s"]), len(a["cell_wall_s"]))):
            sw = s["cell_wall_s"][i] if i < len(s["cell_wall_s"]) else None
            aw = a["cell_wall_s"][i] if i < len(a["cell_wall_s"]) else None
            sk, ak = s["running_cell"] == i, a["running_cell"] == i
            sc = s["cell_cas"][i] if i < len(s["cell_cas"]) else None
            ac = a["cell_cas"][i] if i < len(a["cell_cas"]) else None
            if not (sk or ak or _reaches_threshold(sc, sw, threshold)
                    or _reaches_threshold(ac, aw, threshold)):
                continue
            si = s["cell_instructions"][i] if i < len(s["cell_instructions"]) else None
            ai = a["cell_instructions"][i] if i < len(a["cell_instructions"]) else None
            code = cells[i] if i < len(cells) else ""
            entries.append(
                {
                    **base,
                    "cell": i,
                    "calls": _programs.calls(code),
                    "sympy_s": sw,
                    "bela_s": aw,
                    "sympy_killed": sk,
                    "bela_killed": ak,
                    "sympy_instructions": si,
                    "bela_instructions": ai,
                    **_cas_fields(sc, ac),
                    "ratio_wall": _ratio(aw, sw),
                    "ratio_instructions": _ratio(ai, si),
                }
            )
    entries.sort(key=lambda e: -(e["sympy_cas_s"] or 0))
    return entries


def write(entries: list, out: Path):
    with (out / "heavy-index.jsonl").open("w", encoding="utf-8") as stream:
        for e in entries:
            stream.write(json.dumps(e, sort_keys=True) + "\n")
    # The paired pass can only time items both engines finish; a killed item
    # already has its bound from screening and needs a longer-limit run.
    killed = sorted(
        {e["id"] for e in entries if e["cell"] is None and (e["sympy_killed"] or e["bela_killed"])}
    )
    timed = sorted({e["id"] for e in entries} - set(killed))
    (out / "heavy-items.txt").write_text("".join(f"{i}\n" for i in timed), encoding="utf-8")
    (out / "heavy-killed.txt").write_text("".join(f"{i}\n" for i in killed), encoding="utf-8")
