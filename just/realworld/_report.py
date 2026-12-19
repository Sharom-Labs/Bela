"""Write report.md, summary.json and the heavy index for a run directory.

Items under 5 s on both engines appear only under correctness; the speed
section covers heavy work in absolute time (_speed.py). Times from a long
escalation or a paired pass (`report --with NAME`) supersede the screening
times. Content of non-redistributable items (Stack Overflow, CC BY-SA) never
enters report.md: they appear by id only, and their details stay in the local
JSONL files.
"""

from __future__ import annotations

import json
import math
import statistics
from collections import Counter, defaultdict
from pathlib import Path

from just.realworld import _compare, _corpus, _env, _heavy, _speed


def _jsonl(path: Path):
    if not path.is_file():
        return []
    return [json.loads(l) for l in path.read_text(encoding="utf-8").splitlines() if l.strip()]


def quantiles(values):
    if not values:
        return None
    v = sorted(values)
    pick = lambda q: v[min(len(v) - 1, max(0, round(q * (len(v) - 1))))]
    return {
        "n": len(v),
        "p05": pick(0.05),
        "p25": pick(0.25),
        "median": pick(0.5),
        "p75": pick(0.75),
        "p95": pick(0.95),
        "geomean": math.exp(statistics.fmean(math.log(x) for x in v)),
    }


def item_speed(samples):
    """Per-item paired ratios SymPy/bela (above 1: bela is faster), plus
    the A/A ratios of each engine's two runs. Only the final attempt counts."""
    last = max(s["attempt"] for s in samples)
    final = [s for s in samples if s["attempt"] == last]
    by = defaultdict(dict)
    for s in final:
        by[s["engine"]][s["repeat"]] = s
    if set(by) != {"sympy", "sympy_bela"} or any(set(by[e]) != {0, 1} for e in by):
        return None
    every = [s for e in by.values() for s in e.values()]
    if not all(s["completed"] for s in every):
        return None

    def ratio(get, a, b):
        x, y = get(a), get(b)
        return x / y if x and y else None

    program = lambda s: s["program"]["instructions"]
    total = lambda s: (s["program"]["instructions"] or 0) + (s["startup"]["instructions"] or 0)
    wall = lambda s: s["program"]["wall_ns"]
    out = {"contended": any(s.get("contended") for s in every)}
    out["background_qos"] = any((s["program"].get("background_qos_ns") or 0) > 0 for s in every)
    out["attempts"] = last + 1
    cas_instructions = lambda s: (s.get("cas") or {}).get("instructions")
    cas_wall = lambda s: (s.get("cas") or {}).get("wall_ns")
    for name, get in (("cas_instructions", cas_instructions), ("cas_wall", cas_wall),
                      ("instructions", program), ("instructions_with_import", total), ("wall", wall)):
        pairs = [ratio(get, by["sympy"][r], by["sympy_bela"][r]) for r in (0, 1)]
        if None in pairs:
            continue
        out[name] = math.sqrt(pairs[0] * pairs[1])
        out[f"aa_sympy_{name}"] = ratio(get, by["sympy"][0], by["sympy"][1])
        out[f"aa_bela_{name}"] = ratio(get, by["sympy_bela"][0], by["sympy_bela"][1])
    for engine, field in (("sympy", "sympy"), ("sympy_bela", "bela")):  # rename-bela: keep legacy key
        for name, get, divisor in (("instructions", program, 1), ("wall_s", wall, 1e9),
                                   ("cas_instructions", cas_instructions, 1), ("cas_s", cas_wall, 1e9)):
            values = [get(by[engine][r]) for r in (0, 1)]
            out[f"{field}_{name}"] = statistics.fmean(values) / divisor if None not in values else None
    peak = lambda e: max(by[e][r]["peak_footprint_bytes"] or 0 for r in (0, 1))
    out["sympy_peak_mb"] = peak("sympy") / 2**20
    out["bela_peak_mb"] = peak("sympy_bela") / 2**20
    loads = [x["load_before"][0] for x in every if x.get("load_before")]
    out["load"] = max(loads) if loads else None
    return out


def fmt(q, digits=2):
    if not q:
        return "n/a"
    return (
        f"n={q['n']}, geomean {q['geomean']:.{digits}f}, median {q['median']:.{digits}f}, "
        f"p05 {q['p05']:.{digits}f}, p25 {q['p25']:.{digits}f}, p75 {q['p75']:.{digits}f}, "
        f"p95 {q['p95']:.{digits}f}"
    )


def short(value, n=300):
    text = json.dumps(value, ensure_ascii=False) if not isinstance(value, str) else value
    return text if len(text) <= n else text[:n] + "..."


def _num(x, digits=2):
    return "n/a" if x is None else f"{x:.{digits}f}"


def _secs(row, side):
    text = _num(row[f"{side}_s"], 1)
    return f">= {text}" if row[f"{side}_bound"] and row[f"{side}_s"] is not None else text


def _hours(h):
    return f"{h:.2f} h" if abs(h) >= 0.1 else f"{h * 3600:.0f} s"


def _last_runs(runs: list) -> list:
    """The furthest run of each engine per item (the last long step)."""
    last = {}
    for r in runs:
        last[(r["id"], r["engine"])] = {**r, "repeat": 0, "attempt": 0}
    return list(last.values())


def gather(out: Path, extra=()) -> dict:
    """Classes, heavy entries and best item times for a run directory and the
    runs whose times supersede it (a long escalation, a paired pass)."""
    classes = _jsonl(out / "classes.jsonl")
    names = {c["id"]: c for c in classes}
    for d in extra:
        for c in _jsonl(d / "classes.jsonl"):
            if c["id"] in names or not classes:
                names[c["id"]] = c
    runs = _jsonl(out / "runs.jsonl")
    try:
        items = {i["id"]: i for i in _corpus.load(only=set(names))}
    except SystemExit:
        items = {}
    screened = [r for r in runs if r.get("purpose", "screen") == "screen"]
    own_paired = [r for r in runs if r.get("purpose") == "paired"]
    heavy = _heavy.build(screened or own_paired, items, out)
    klass = lambda key: names.get(key, {}).get("class")
    screen_times = {e["id"]: _speed.from_heavy(e, klass(e["id"])) for e in heavy if e["cell"] is None}
    paired, long_times, long_runs = defaultdict(list), {}, []
    for d in [out, *extra]:
        for r in _jsonl(d / "runs.jsonl"):
            if r.get("purpose") == "paired":
                paired[r["id"]].append(r)
            elif r.get("purpose") == "long":
                long_runs.append(r)
        for rec in _jsonl(d / "long-results.jsonl"):
            long_times[rec["id"]] = _speed.from_long(rec)
    paired_speed, paired_times = {}, {}
    for key, samples in paired.items():
        sp = item_speed(samples)
        if sp:
            paired_speed[key] = sp
            paired_times[key] = _speed.from_paired(key, sp, klass(key), names.get(key, {}).get("source"))
    times = _speed.merge(screen_times, paired_times, long_times)
    # Measured under the threshold on both engines after all: correctness only.
    times = {
        k: t for k, t in times.items()
        if t["sympy_bound"] or t["bela_bound"]
        or max(t["sympy_s"] or 0, t["bela_s"] or 0) >= _heavy.THRESHOLD_S
        or (t["sympy_s"] is None and t["bela_s"] is None
            and max(t["sympy_program_s"] or 0, t["bela_program_s"] or 0) >= _heavy.THRESHOLD_S)
    }
    cells = [e for e in heavy if e["cell"] is not None and e["id"] not in long_times]
    cells += [e for e in _heavy.entries(_last_runs(long_runs), items) if e["cell"] is not None]
    return {
        "classes": list(names.values()),
        "runs": runs,
        "times": times,
        "cells": cells,
        "paired_speed": paired_speed,
        "names": names,
    }


def write(out: Path, extra=()):
    extra = tuple(extra)
    got = gather(out, extra)
    classes, runs, times, names = got["classes"], got["runs"], got["times"], got["names"]
    manifests = _jsonl(out / "manifest.jsonl")
    commits = set()
    for directory in (out, *extra):
        starts = [m for m in _jsonl(directory / "manifest.jsonl") if m.get("event") == "manifest"]
        used = {m.get("versions", {}).get("bela_source_commit") for m in starts}
        used.update(r.get("bela_source_commit") for r in _jsonl(directory / "long-state.jsonl"))
        if not starts:
            used.update(r.get("bela_source_commit") for r in _jsonl(directory / "runs.jsonl"))
        commits.update(used or {None})
    builds = _env.provenance(commits)
    manifest = next((m for m in manifests if m.get("event") == "manifest"), {})
    finished = any(m.get("event") == "finished" for m in manifests)
    hidden = {c["id"] for c in classes if not c.get("redistributable", True)}
    counts = Counter(c["class"] for c in classes)
    by_source = defaultdict(Counter)
    for c in classes:
        by_source[c.get("source", "?")][c["class"]] += 1
    skips = Counter(c.get("reason") for c in classes if c["class"] == "skipped")
    head = _speed.headline(times)
    killed = sorted({r["id"] for r in runs if r["status"] in ("timeout", "memory")})
    (out / "killed-items.txt").write_text("".join(f"{i}\n" for i in killed), encoding="utf-8")
    contended = any(r.get("contended") for r in runs)
    cell_rows = [_speed.cell_row(e, names.get(e["id"], {}).get("class")) for e in got["cells"]]
    item_rows = [{**t, "cell": None, "calls": None} for t in times.values()]
    slow = _speed.slower(item_rows + cell_rows)
    aa = {
        f"{e}_{name}": quantiles([
            abs(math.log(v[f"aa_{e}_{name}"])) or 1e-12
            for v in got["paired_speed"].values() if v.get(f"aa_{e}_{name}")
        ])
        for e in ("sympy", "bela")  # rename-bela: keep legacy key
        for name in ("cas_instructions", "cas_wall", "instructions", "wall")
    }
    summary = {
        "mode": manifest.get("mode"),
        "bela_builds": builds,
        "items": len(classes),
        "classes": {k: counts.get(k, 0) for k in _compare.CLASSES},
        "by_source": {s: dict(c) for s, c in by_source.items()},
        "skip_reasons": dict(skips),
        "heavy_items": len(times),
        "heavy_cells": len(got["cells"]),
        "killed_items": len(killed),
        "measured": dict(Counter(t["measured"].split(" ")[0] for t in times.values())),
        "speed": head,
        "slower_rows": len(slow),
        "slower_items_lost_hours": sum(r["lost_s"] for r in slow if r["cell"] is None) / 3600,
        "contended": contended,
        "aa_noise_abs_log": aa,
        "elapsed_s": sum(c.get("elapsed_s", 0) for c in classes),
        "load": quantiles([r["load_before"][0] for r in runs if r.get("load_before")]),
        "finished": finished,
    }
    (out / "summary.json").write_text(json.dumps(summary, indent=1, sort_keys=True), encoding="utf-8")

    def link(key):
        c = names.get(key, {})
        o = c.get("origin", {})
        where = f"{o.get('repo')}/{o.get('path')}" if o.get("repo") else (o.get("problem") or o.get("post") or "")
        return f"`{key[:48]}` {where}" if key not in hidden else f"`{key}` (CC BY-SA, local only)"

    v = manifest.get("versions", {})
    h = head
    if not h["speedup"]:
        faster = "no comparable heavy items"
    elif h["speedup"] >= 1:
        faster = f"bela {h['speedup']:.2f}x faster, {_hours(h['saved_hours'])} saved"
    else:
        faster = f"bela {1 / h['speedup']:.2f}x slower, {_hours(-h['saved_hours'])} lost"
    lines = [
        f"# Real-world programs: SymPy vs bela ({manifest.get('mode', '?')} pass)",
        "",
        *_env.build_lines(builds),
        "",
        f"Items: {len(classes)}; SymPy {v.get('sympy')} ({v.get('ground_types')} ground types), "
        f"Python {v.get('python')}; "
        f"limit {manifest.get('timeout_s')} s; sandbox {manifest.get('sandbox')}; quiet window: "
        f"{manifest.get('quiet_window') or 'no (wall times indicative)'}; run {'finished' if finished else 'partial'}"
        + (f"; times superseded by {', '.join(d.name for d in extra)}" if extra else "")
        + ".",
        "",
        "## Correctness (all items)",
        "",
        "| class | " + " | ".join(sorted(by_source)) + " | total |",
        "| --- | " + " | ".join("---:" for _ in by_source) + " | ---: |",
        *(
            f"| {k} | " + " | ".join(str(by_source[s].get(k, 0)) for s in sorted(by_source)) + f" | {counts.get(k, 0)} |"
            for k in _compare.CLASSES
        ),
        "",
        "Skip reasons: " + (", ".join(f"{k} ({n})" for k, n in skips.most_common(25)) or "none"),
        (
            "`no-output` means no value was compared; its timing is not agreement. "
            "`unverified-error` means SymPy did not complete the cell that raised in bela. "
            "Per-item comparison counts and successful cell indices are in `classes.jsonl`."
        ),
        "",
        "## Speed on heavy work",
        "",
        f"Heavy: either engine took {_heavy.THRESHOLD_S:g} CAS seconds or more, or did not finish: "
        f"{len(times)} items, {len(got['cells'])} cells. Items under {_heavy.THRESHOLD_S:g} s on both "
        "engines appear only under correctness. Times measured by: "
        + (", ".join(f"{k} {n}" for k, n in sorted(summary["measured"].items())) or "none")
        + (" (contended: indicative only)" if contended else "")
        + ".",
        "",
        f"**Total CAS time over the {h['items']} heavy items both engines finished with matching output: "
        f"SymPy {_hours(h['sympy_hours'])}, bela {_hours(h['bela_hours'])}; {faster}.**",
        "",
        "Imports are excluded from CAS time. Older runs without attribution cannot contribute to CAS totals.",
        f"- CAS retired instructions over the same items: SymPy/bela {_num(h['speedup_instructions'])} "
        f"({h['instruction_items']} items with counts).",
        f"- bela finished where SymPy did not: {h['bela_finished_only']} items, at least "
        f"{_hours(h['saved_at_least_hours'])} saved. SymPy finished where bela did not: "
        f"{h['sympy_finished_only']} items, at least {_hours(h['lost_at_least_hours'])} lost. "
        f"Neither finished: {h['neither_finished']}.",
        f"- No comparable agreement: {h['not_comparable']} finished items "
        f"({h['no_output']} no-output), left out of the totals.",
        f"- Per-item SymPy/bela CAS time: geometric mean {_num(h['geomean'])}, "
        f"median {_num(h['median'])}.",
    ]
    if any(aa.values()):
        lines.append(
            "- A/A noise floor of the paired runs, |ln(run 1 / run 2)|: "
            + "; ".join(f"{k}: median {q['median']:.4f}, p95 {q['p95']:.4f}" for k, q in aa.items() if q)
        )
    lines.append(f"- Load average (1 min) during runs: {fmt(summary['load'])}")
    lines.append(
        f"- Killed at this run's limit: {len(killed)} (killed-items.txt). heavy-items.txt (both "
        "finished) feeds the paired pass, heavy-killed.txt the long escalation."
    )

    def table(title, rows, note=""):
        lines.extend(["", f"### {title}", ""] + ([note, ""] if note else []) + [
            "| item | cell | calls | class | SymPy CAS s | bela CAS s | bela - SymPy CAS s | bela/SymPy | SymPy program s | bela program s |",
            "| --- | ---: | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |",
        ])
        for r in rows:
            calls = ", ".join(r.get("calls") or []) if r["id"] not in hidden else "(local only)"
            s_, a_ = r["sympy_s"], r["bela_s"]
            diff = f"{a_ - s_:+.1f}" if s_ is not None and a_ is not None else "n/a"
            ratio = _num(a_ / s_) if s_ and a_ is not None else "n/a"
            if diff != "n/a" and r["bela_bound"] != r["sympy_bound"]:
                mark = ">= " if r["bela_bound"] else "<= "
                diff, ratio = mark + diff, mark + ratio
            lines.append(
                f"| {link(r['id'])} | {'all' if r['cell'] is None else r['cell']} | {calls[:80]} | "
                f"{r.get('class') or '?'} | {_secs(r, 'sympy')} | {_secs(r, 'bela')} | {diff} | {ratio} | "  # rename-bela: keep legacy key
                f"{_num(r['sympy_program_s'], 1)} | {_num(r['bela_program_s'], 1)} |"
            )

    table(
        "Slower on heavy work (priority bugs)",
        slow[:50],
        f"bela slower than SymPy by more than {_speed.SLOWER_MIN_S:g} s and more than "
        f"{_speed.SLOWER_MIN_FRACTION:.0%}, ranked by seconds lost: {len(slow)} rows. Cell rows "
        "come from a single run.",
    )
    table("Heaviest items by SymPy CAS time", sorted(item_rows, key=lambda r: -(r["sympy_s"] or 0))[:20])
    table("Heaviest cells by SymPy CAS time", sorted(cell_rows, key=lambda r: -(r["sympy_s"] or 0))[:20])

    lines += ["", "## Triage: differences and failures", ""]
    for c in classes:
        if c["class"] not in ("different", "bela-error", "both-fail", "sympy-error", "unverified-error", "corpus-error"):
            continue
        lines.append(f"### {c['class']}: {link(c['id'])} (cell {c.get('cell')})")
        if "compared_values" in c:
            lines.append(
                f"- Compared values: {c['compared_values']}; successful cells: "
                f"SymPy {c['sympy_completed_cells']}, bela {c['bela_completed_cells']}."
            )
        if c["id"] in hidden:
            lines += ["Details in classes.jsonl (non-redistributable).", ""]
            continue
        if c.get("refuted"):
            lines.append("Numerically refuted: the values differ.")
        if c.get("cell_code"):
            lines += ["", "```python", short(c["cell_code"], 600), "```"]
        detail = c.get("detail") or {}
        if "sympy" in detail and "sympy_bela" in detail:
            lines.append(f"- SymPy: {short(detail['sympy'])}")
            lines.append(f"- bela: {short(detail['sympy_bela'])}")
        else:
            lines.append(f"- {short(detail)}")
        lines.append("")
    lines += ["## Equivalent but printed differently (strict-dialect deviations)", ""]
    for c in classes:
        first = c.get("first_equivalent")
        if first and c["id"] not in hidden:
            _, a, b = first["pair"]
            lines.append(f"- {link(c['id'])} cell {first['cell']}: SymPy `{short(a, 200)}` / bela `{short(b, 200)}`")
        elif first:
            lines.append(f"- {link(c['id'])} cell {first['cell']}")
    lines.append("")
    (out / "report.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    return summary
