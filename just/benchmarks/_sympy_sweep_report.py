"""Summarize matched upstream samples without silently dropping failures."""

from __future__ import annotations

import json
import statistics
from collections import Counter
from pathlib import Path

from just.benchmarks.sympy_ground import fastest_sympy

ROOT = Path(__file__).resolve().parents[2]
ENGINES = ("sympy", "sympy_bela")
PHASES = ("cold", "warm")
LIMIT = 1.10


def read(path):
    return json.loads(path.read_text(encoding="utf-8")) if path.is_file() else None


def artifacts(out, rel, count, mode="samples", engines=ENGINES):
    path = Path(rel).with_suffix(".json")
    return {
        engine: [read(out / mode / str(i) / engine / path) for i in range(count)]
        for engine in engines
    }


def engine_samples(files, key, warm):
    """Compare only complete samples; preserve reasons otherwise."""
    trials = []
    states = set()
    for file in files:
        if file is None:
            states.add("not measured")
            continue
        trial = file["trials"].get(key)
        if trial is None:
            if key in file["items"]:
                states.add(f"unfinished ({file['exit']})")
            elif file["collection"]:
                states.update(f"collection {r['status']}" for r in file["collection"])
            elif file["exit"] not in (0, 5):
                states.add(f"worker exit ({file['exit']})")
            else:
                states.add("not collected")
            continue
        for row in [trial["cold"], *trial["warm"]]:
            if row["status"] != "pass":
                states.add(row["status"])
        if len(trial["warm"]) != warm and not states:
            states.add("incomplete warm samples")
        trials.append(trial)
    if states:
        return None, ", ".join(sorted(states))
    return {
        phase: {
            metric: statistics.median(
                sample[metric]
                for trial in trials
                for sample in ([trial[phase]] if phase == "cold" else trial[phase])
            )
            for metric in ("wall_ns", "cpu_ns")
        }
        for phase in PHASES
    }, "pass"


def summarize(out, config):
    pairs, unpaired, counts = {}, {}, Counter()
    engines = config.get("engines", ENGINES)
    for rel in config["files"]:
        data = artifacts(out, rel, config["samples"], engines=engines)
        ids = set(config.get("targets", {}).get(rel, ()))
        for engine, files in data.items():
            for file in files:
                status = file["exit"] if file else "missing"
                counts[engine, status] += 1
                if file:
                    ids.update(file["items"])
        for key in sorted(ids):
            rows, statuses = {}, {}
            for engine, files in data.items():
                rows[engine], statuses[engine] = engine_samples(
                    files, key, config["warm"]
                )
            if all(rows.values()):
                pairs[key] = {}
                for phase in PHASES:
                    timings = {e: rows[e][phase] for e in engines}
                    winner = fastest_sympy(timings, "wall_ns") or (
                        "sympy",
                        timings["sympy"],
                    )
                    peer, sympy = winner
                    pairs[key][phase] = {
                        **timings,
                        "sympy": sympy,
                        "fastest_sympy": peer,
                        "ratio": timings["sympy_bela"]["wall_ns"] / max(1, sympy["wall_ns"]),
                        "excess_ns": timings["sympy_bela"]["wall_ns"] - sympy["wall_ns"],
                    }
            else:
                unpaired[key] = statuses
    return pairs, unpaired, counts


def qualifying_slowdowns(pairs):
    """Count distinct nodes and phase counts for the local >=1 ms filter."""
    counts = {}
    for ratio in (2, 3):
        by_phase = {
            phase: {
                key
                for key, row in pairs.items()
                if row[phase]["sympy"]["wall_ns"] >= 1_000_000
                and row[phase]["sympy_bela"]["wall_ns"]
                >= ratio * row[phase]["sympy"]["wall_ns"]
            }
            for phase in PHASES
        }
        counts[f"ge_{ratio}x"] = {
            **{phase: len(keys) for phase, keys in by_phase.items()},
            "distinct_items": len(set.union(*by_phase.values())),
        }
    return counts


def profile_phase(row):
    slower = [phase for phase in PHASES if row[phase]["ratio"] > LIMIT]
    return max(slower, key=lambda p: row[p]["excess_ns"]) if slower else None


def profile_plan(out, config):
    pairs, _, _ = summarize(out, config)
    selected = {}
    for key, row in pairs.items():
        if phase := profile_phase(row):
            selected.setdefault(key.split("::", 1)[0], {})[key] = phase
    return selected


def cell(value):
    return str(value).replace("|", "\\|").replace("\n", " ").replace("`", "'")


def profile_cell(trial, phase):
    if trial is None:
        return "not recorded"
    sample = (
        trial["cold"] if phase == "cold" else (trial["warm"] or [trial["cold"]])[-1]
    )
    if "profile" not in sample:
        return cell(sample["status"])
    entries = sample["profile"]["self"][:2]
    return "; ".join(f"`{cell(e['call'])}` {e['ms']:g} ms self" for e in entries)


def report(out):
    config = read(out / "manifest.json")
    pairs, unpaired, counts = summarize(out, config)
    selected = {
        key: phase for key, row in pairs.items() if (phase := profile_phase(row))
    }
    lines = [
        "# Installed SymPy test sweep",
        "",
        (
            f"Inventory: **{len(config['files'])} files**; **{len(pairs)} matched passes**, "
            f"**{len(unpaired)} items without complete passing pairs**; "
            f"**{len(selected)}** matched items over 1.10× cold or warm."
        ),
        "",
        "File/engine attempts: "
        + ", ".join(
            f"{e} exit {s}: {n}" for (e, s), n in sorted(counts.items(), key=str)
        )
        + ".",
        "",
        (
            "Ratios use wall medians (bela/SymPy). The displayed profile is a separate "
            "run in the phase with the greater excess wall time; `cProfile` sees Rust "
            "calls at the Python boundary. No minimum absolute time filter is applied."
        ),
        "",
        "| Test input (installed upstream node ID) | Cold × | Warm × | Excess ms | Profile phase | SymPy profile | bela profile | Allowlist |",
        "| --- | ---: | ---: | ---: | --- | --- | --- | --- |",
    ]
    qualifying = qualifying_slowdowns(pairs)
    lines[6:6] = [
        "Matched items with a local SymPy median of at least 1 ms in the qualifying phase:",
        "",
        *(
            f"- At least {ratio}×: **{values['distinct_items']}** distinct items "
            f"({values['cold']} cold, {values['warm']} warm)."
            for ratio, values in zip((2, 3), qualifying.values(), strict=True)
        ),
        "",
    ]
    allow = {}
    for line in (
        (ROOT / "tests/py/slowdown_allowlist.txt")
        .read_text(encoding="utf-8")
        .splitlines()
    ):
        key, _, reason = line.partition("#")
        if key.strip():
            allow[key.strip()] = reason.strip()
    profiles = {}
    for key in sorted(selected, key=lambda k: (-pairs[k][selected[k]]["excess_ns"], k)):
        rel = key.split("::", 1)[0]
        if rel not in profiles:
            profiles[rel] = artifacts(
                out, rel, 1, "profiles", config.get("engines", ENGINES)
            )
        phase = selected[key]
        row = pairs[key]
        descriptions = [
            profile_cell((profiles[rel][e][0] or {}).get("trials", {}).get(key), phase)
            for e in (row[phase]["fastest_sympy"], "sympy_bela")
        ]
        reason = allow.get(key, allow.get(key.split("[", 1)[0], ""))
        lines.append(
            f"| `{cell(key)}` | {row['cold']['ratio']:.3f} | {row['warm']['ratio']:.3f} | "
            f"{row[phase]['excess_ns'] / 1e6:.3f} | {phase} | {' | '.join(descriptions)} | {cell(reason)} |"
        )
    (out / "slowdowns.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    (out / "summary.json").write_text(
        json.dumps(
            {
                "matched": pairs,
                "unpaired": unpaired,
                "qualifying_slowdowns": qualifying,
            },
            sort_keys=True,
        )
        + "\n",
        encoding="utf-8",
    )
    print(lines[2])
    print(lines[4])
    print(f"Report: {out / 'slowdowns.md'}")
