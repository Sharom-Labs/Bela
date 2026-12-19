# /// script
# requires-python = ">=3.12"
# ///
"""Export release benchmark measurements for per-item speedup histograms."""

from __future__ import annotations

import argparse
import csv
import hashlib
import itertools
import json
import statistics
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

import slots

from just.benchmarks.speed_report import inputs, per_item
from just.benchmarks.speed_worker import CONFIGS

# Wall clock readings from the concurrent-lane instruction run are not
# measurements of idle-machine wall time and must not feed those histograms.
METRICS = {"instructions": ("instructions", "cycles"), "wall": ("wall_ns",)}
RATIO_COLUMNS = (
    "corpus",
    "id",
    "mode",
    "phase",
    "metric",
    "baseline",
    "candidate",
    "paired_repeats",
    "speedup_median",
    "speedup_min",
    "speedup_q1",
    "speedup_q3",
    "speedup_max",
)


def keys(plan):
    items = {
        (row["corpus"], row["id"]): ("cold", "warm", "end_to_end")
        for row in plan["rows"]
    }
    if len(items) != len(plan["rows"]):
        raise ValueError("duplicate corpus item id in the saved plan")
    # The append-only guard roster can list a test again after a correction.
    # The guard runs each selected test once; export that same identity once.
    items.update(
        (("sympy-suite", f"{file}::{name}"), ("cold",))
        for file, tests in plan["suite"].items()
        for name in tests
    )
    return items


def mode_inputs(folder, mode, sha):
    manifest, rows, finished = inputs(folder / f"{mode}.jsonl")
    if manifest is None:
        return manifest, rows, finished
    if manifest["mode"] != mode or manifest["plan_sha256"] != sha:
        raise ValueError(f"{mode} measurements do not match the saved plan")
    if mode == "wall":
        rerun, more, rerun_finished = inputs(folder / "wall-rerun.jsonl")
        if rerun and rerun_finished:
            for field in (
                "mode",
                "plan_sha256",
                "harness_sha256",
                "python",
                "warm_calls",
                "repeats",
                "compiled",
            ):
                if rerun[field] != manifest[field]:
                    raise ValueError(f"IPC replay changed {field}")
            attempted = {(r["corpus"], r["id"]) for r in more}
            rows = [r for r in rows if (r["corpus"], r["id"]) not in attempted] + more
    return manifest, rows, finished


def repeat_medians(samples, metrics):
    repeats = defaultdict(list)
    for sample in samples:
        repeats[sample["repeat"]].append(sample)
    costs = {}
    for metric in metrics:
        costs[metric] = {}
        for repeat, values in repeats.items():
            points = [v.get(metric) for v in values]
            if all(v is not None for v in points):
                costs[metric][repeat] = statistics.median(points)
    return costs


def ratio_rows(corpus, item, mode, phase, costs, metrics):
    # Higher than one means the candidate is faster. Compare matched repeats
    # before summarizing: a ratio of two medians loses the paired dispersion.
    for metric in metrics:
        for baseline, candidate in itertools.combinations(CONFIGS, 2):
            a, b = costs[baseline][metric], costs[candidate][metric]
            ratios = [
                a[i] / b[i]
                for i in sorted(a.keys() & b.keys())
                if a[i] > 0 and b[i] > 0
            ]
            if not ratios:
                continue
            low, _, high = (
                statistics.quantiles(ratios, method="inclusive")
                if len(ratios) > 1
                else ratios * 3
            )
            yield (
                corpus,
                item,
                mode,
                phase,
                metric,
                baseline,
                candidate,
                len(ratios),
                statistics.median(ratios),
                min(ratios),
                low,
                high,
                max(ratios),
            )


def export(folder, plan):
    sha = hashlib.sha256(json.dumps(plan, sort_keys=True).encode()).hexdigest()
    items = keys(plan)
    manifests = {}
    results = defaultdict(dict)
    ratios = []
    for mode, metrics in METRICS.items():
        manifest, rows, finished = mode_inputs(folder, mode, sha)
        if manifest is None:
            continue
        manifests[mode] = manifest
        good, omitted, _, _ = per_item(manifest, rows)
        samples, failures = defaultdict(list), defaultdict(list)
        for event in rows:
            item = event["corpus"], event["id"]
            if item not in items or event["config"] not in CONFIGS:
                raise ValueError(
                    f"unexpected sample identity: {item}, {event['config']}"
                )
            if event["event"] == "failure":
                failures[(*item, event["config"])].append(event)
            else:
                samples[(*item, event["phase"], event["config"])].append(event)
        for item, phases in items.items():
            for phase in phases:
                key = (*item, phase)
                costs = {}
                for config in CONFIGS:
                    group = samples.get((*key, config), [])
                    cost = repeat_medians(group, metrics)
                    costs[config] = cost
                    failed = failures.get((*item, config), [])
                    phases_out = results[(*item, config)].setdefault(
                        mode,
                        {
                            "complete": finished,
                            "phases": {},
                            "failures": [
                                {
                                    "repeat": f["repeat"],
                                    "kind": f["kind"],
                                    "reason": f.get("reason"),
                                }
                                for f in failed
                            ],
                        },
                    )["phases"]
                    omission = omitted.get(
                        key, omitted.get((*item, "cold")) if failed else None
                    )
                    if not group and not omission:
                        omission = "missing phase" if finished else "not collected yet"
                    phases_out[phase] = {
                        "samples": len(group),
                        "paired_checked": key in good,
                        "omission": omission,
                        "checks": sorted(
                            {
                                s.get("check", {}).get("status", "unchecked")
                                for s in group
                            }
                        ),
                        "work_kinds": sorted({s["kind"] for s in group}),
                        "medians": {
                            m: statistics.median(v.values()) if v else None
                            for m, v in cost.items()
                        },
                        "peak_footprint_bytes": max(
                            (
                                s["peak_footprint_bytes"]
                                for s in group
                                if s.get("peak_footprint_bytes") is not None
                            ),
                            default=None,
                        ),
                    }
                if key in good:
                    ratios.extend(ratio_rows(*item, mode, phase, costs, metrics))
    if not manifests:
        raise ValueError("no release measurements found")
    if len(manifests) > 1:
        for field in ("harness_sha256", "python", "compiled"):
            if manifests["wall"][field] != manifests["instructions"][field]:
                raise ValueError(f"wall and instruction measurements differ in {field}")
    with (folder / "items.jsonl").open("w", encoding="utf-8") as stream:
        for corpus, item in sorted(items):
            for config in CONFIGS:
                record = {
                    "corpus": corpus,
                    "id": item,
                    "config": config,
                    "modes": results[(corpus, item, config)],
                }
                stream.write(json.dumps(record, sort_keys=True) + "\n")
    with (folder / "item-ratios.tsv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t")
        writer.writerow(RATIO_COLUMNS)
        writer.writerows(ratios)
    return len(items) * len(CONFIGS), len(ratios)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / "target/release-speed")
    parser.add_argument(
        "--plan", type=Path, help="saved timing plan (defaults to OUTPUT/plan.json)"
    )
    args = parser.parse_args()
    plan = json.loads(
        (args.plan or args.output / "plan.json").read_text(encoding="utf-8")
    )
    with slots.allot(1, "export release speed histograms"):
        items, ratios = export(args.output, plan)
    print(f"{args.output}: {items} item/configuration rows; {ratios} paired ratios")


if __name__ == "__main__":
    main()
