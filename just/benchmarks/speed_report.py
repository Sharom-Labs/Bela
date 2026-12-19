"""Summarize only comparable, independently checked release measurements."""

import csv
import json
import statistics
from collections import defaultdict

from just.benchmarks.speed_worker import CONFIGS

METRICS = ("instructions", "cycles", "wall_ns", "peak_footprint_bytes")
VALID = {"agrees", "guard-pass"}
REVIEWED_GUARD_OMISSION = "not equivalent work: guard-adoption, guard-pass"


def inputs(path):
    if not path.is_file():
        return None, [], False
    header, rows, done = None, [], False
    with path.open(encoding="utf-8") as stream:
        for line in stream:
            if not line.strip():
                continue
            if not line.endswith("\n"):
                # An interrupted append does not contain a completed job.
                break
            event = json.loads(line)
            kind = event["event"]
            if kind == "manifest":
                header = event
            elif kind == "job":
                rows.extend(
                    e for e in event["samples"] if e["event"] in {"sample", "failure"}
                )
            elif kind in {"sample", "failure"}:
                rows.append(event)
            elif kind == "finished":
                header["machine_end"] = event["machine"]
                done = True
    return header, rows, done


def ipc_outliers(samples):
    """Flag large low-IPC deviations within the same engine/item/phase.

    IPC cannot identify a core. We never delete these samples from the raw
    stream and do not publish a wall-time row containing one without a rerun.
    """
    viable = [
        s for s in samples if (s.get("instructions") or 0) >= 50_000 and s.get("ipc")
    ]
    if len(viable) < 3:
        return []
    top = max(s["ipc"] for s in viable)
    return [s for s in viable if s["ipc"] < 0.85 * top]


def per_item(manifest, rows):
    grouped = defaultdict(lambda: defaultdict(list))
    failed = set()
    for row in rows:
        key = row["corpus"], row["id"]
        if row["event"] == "failure":
            failed.add(key)
        else:
            grouped[(*key, row["phase"])][row["config"]].append(row)
    good, omitted, outliers = {}, {}, []
    checks = defaultdict(set)
    for x in failed:
        omitted[(*x, "cold")] = "failure or incomplete child"
    reps = set(range(manifest["repeats"]))
    for key, configs in grouped.items():
        identity = key[:2]
        if identity in failed:
            omitted[key] = "failure or incomplete child"
            continue
        if set(configs) != set(CONFIGS) or any(
            {s["repeat"] for s in v} != reps for v in configs.values()
        ):
            omitted[key] = "unpaired repetitions"
            continue
        expected_calls = manifest.get("warm_calls", 1) if key[2] == "warm" else 1
        expected_samples = {
            (repeat, call) for repeat in reps for call in range(expected_calls)
        }
        if any(
            len(v) != len(expected_samples)
            or {(s["repeat"], s.get("call", 0)) for s in v} != expected_samples
            for v in configs.values()
        ):
            omitted[key] = "missing or duplicate individual samples"
            continue
        values = [s for v in configs.values() for s in v]
        statuses = {s.get("check", {}).get("status", "unchecked") for s in values}
        checks[identity].update(statuses)
        kinds = {s["kind"] for s in values}
        reviewed = kinds == {"guard-adoption", "guard-pass"} and statuses == {
            "guard-pass"
        }
        if len(kinds) != 1 and not reviewed:
            reason = "not equivalent work: " + ", ".join(sorted(kinds))
            if reason == REVIEWED_GUARD_OMISSION:
                reason += "; guard not verified"
            omitted[key] = reason
            continue
        if not statuses <= VALID:
            omitted[key] = ", ".join(sorted(statuses))
            continue
        if manifest["mode"] == "wall":
            if any((s.get("background_qos_ns") or 0) > 0 for s in values):
                omitted[key] = "background QoS detected during the timed body"
                outliers.extend(
                    s for s in values if (s.get("background_qos_ns") or 0) > 0
                )
                continue
            flagged = [s for v in configs.values() for s in ipc_outliers(v)]
            if flagged:
                outliers.extend(flagged)
                omitted[key] = "IPC outlier; rerun required"
                continue
        if reviewed:
            omitted[key] = REVIEWED_GUARD_OMISSION
            continue
        good[key] = {}
        for config, samples in configs.items():
            by_repeat = defaultdict(list)
            for sample in samples:
                by_repeat[sample["repeat"]].append(sample)
            metrics = {}
            for m in METRICS:
                raw = [[s.get(m) for s in v] for v in by_repeat.values()]
                if any(x is None for v in raw for x in v):
                    metrics[m] = None
                else:
                    metrics[m] = statistics.median(statistics.median(v) for v in raw)
            good[key][config] = metrics
    return good, omitted, outliers, checks


def group_id(corpus, item, phase):
    if corpus == "sympy-suite":
        module = item.split("::", 1)[0].removesuffix(".py").replace("/", ".")
        return f"suite/{module} ({phase})"
    return f"{corpus} ({phase})"


def aggregates(good, omitted):
    eligible, missing = defaultdict(list), defaultdict(list)
    for (corpus, item, phase), entry in good.items():
        eligible[group_id(corpus, item, phase)].append(entry)
    for (corpus, item, phase), reason in omitted.items():
        missing[group_id(corpus, item, phase)].append(reason)
    for row in sorted(eligible.keys() | missing.keys()):
        values = eligible[row]
        combined = {}
        for engine in CONFIGS:
            metrics = {}
            for metric in METRICS:
                points = [v[engine][metric] for v in values]
                if not points or any(p is None for p in points):
                    metrics[metric] = None
                elif metric == "peak_footprint_bytes":
                    metrics[metric] = max(points)
                else:
                    metrics[metric] = sum(points)
            combined[engine] = metrics
        yield row, len(values), len(missing[row]), combined


def slower(engine, metric, costs):
    measured = costs[engine][metric]
    reference = [
        costs[ref][metric] for ref in CONFIGS[:2] if costs[ref][metric] is not None
    ]
    return measured is not None and bool(reference) and measured > min(reference)


def cell(v, metric):
    if v is None:
        return "—"
    return f"{v / 1e6:,.3f}" if metric == "wall_ns" else f"{v:,.0f}"


def write(folder, explanations=None):
    notes = json.loads(explanations.read_text(encoding="utf-8")) if explanations else {}
    comparison, ready, findings = [], True, []
    manifests = {}
    for mode in ("instructions", "wall"):
        manifest, rows, done = inputs(folder / (mode + ".jsonl"))
        if not manifest:
            ready = False
            continue
        manifests[mode] = manifest
        if mode == "wall":
            rerun, more, rerun_done = inputs(folder / "wall-rerun.jsonl")
            if rerun and rerun_done:
                for field in (
                    "plan_sha256",
                    "guard_roster_sha256",
                    "harness_sha256",
                    "python",
                    "repeats",
                    "warm_calls",
                ):
                    if rerun[field] != manifest[field]:
                        raise ValueError(f"IPC rerun changed {field}")
                if {k: m["sha256"] for k, m in rerun["compiled"].items()} != {
                    k: m["sha256"] for k, m in manifest["compiled"].items()
                }:
                    raise ValueError("IPC rerun used different wheels")
                attempted = {(e["corpus"], e["id"]) for e in more}
                rows = [
                    e for e in rows if (e["corpus"], e["id"]) not in attempted
                ] + more
        checked, omitted, ipc, _ = per_item(manifest, rows)
        ready &= (
            done
            and not manifest["partial"]
            and not ipc
            and all(reason == REVIEWED_GUARD_OMISSION for reason in omitted.values())
            and bool(checked)
        )
        readiness = manifest["inventory"]
        ready &= all(
            i.get("selected")
            and not i.get("unavailable")
            and not i.get("unavailable_notebooks")
            for i in readiness.values()
        )
        if ipc:
            (folder / "ipc-rerun.jsonl").write_text(
                "".join(json.dumps(row, sort_keys=True) + "\n" for row in ipc),
                encoding="utf-8",
            )
        if omitted:
            (folder / f"{mode}-omissions.jsonl").write_text(
                "".join(
                    json.dumps(
                        {"corpus": k[0], "id": k[1], "phase": k[2], "reason": note}
                    )
                    + "\n"
                    for k, note in sorted(omitted.items())
                ),
                encoding="utf-8",
            )
        metrics = ("instructions", "cycles") if mode == "instructions" else ("wall_ns",)
        by_row = defaultdict(list)
        for (corpus, item, phase), costs in checked.items():
            by_row[group_id(corpus, item, phase)].append((item, costs))
        for row, matched, missing, costs in aggregates(checked, omitted):
            for metric in metrics:
                ready &= not matched or all(
                    costs[e][metric] is not None for e in CONFIGS
                )
                slow = [e for e in CONFIGS[2:] if slower(e, metric, costs)]
                key = f"{mode}/{row}/{metric}"
                explanation = notes.get(key)
                if slow and not explanation:
                    ready = False
                    reference = min(
                        (e for e in CONFIGS[:2] if costs[e][metric] is not None),
                        key=lambda e: costs[e][metric],
                    )
                    for engine in slow:
                        deltas = sorted(
                            (
                                (
                                    item_costs[engine][metric]
                                    - item_costs[reference][metric],
                                    item,
                                )
                                for item, item_costs in by_row[row]
                            ),
                            reverse=True,
                        )
                        examples = "; ".join(
                            f"{item} (+{delta:,.0f})"
                            for delta, item in deltas[:3]
                            if delta > 0
                        )
                        findings.append(
                            (
                                key,
                                engine,
                                reference,
                                examples,
                                "slower than the faster SymPy peer; needs diagnosis",
                            )
                        )
                comparison.append(
                    (row, metric, matched, missing, costs, ", ".join(slow), explanation)
                )
    if set(manifests) == {"wall", "instructions"}:
        first, second = manifests["instructions"], manifests["wall"]
        for k in ("plan_sha256", "guard_roster_sha256", "harness_sha256"):
            ready &= first[k] == second[k]
        ready &= {
            engine: item["sha256"] for engine, item in first["compiled"].items()
        } == {engine: item["sha256"] for engine, item in second["compiled"].items()}
    else:
        ready = False
    if not manifests:
        raise ValueError("no release measurements found")
    with (folder / "slowdowns.tsv").open("w", encoding="utf-8", newline="") as f:
        out = csv.writer(f, delimiter="\t")
        out.writerow(
            ("row", "config", "reference", "largest positive paired deltas", "reason")
        )
        out.writerows(findings)
    visible = defaultdict(dict)
    with (folder / "metrics.tsv").open("w", encoding="utf-8", newline="") as f:
        writer = csv.writer(f, delimiter="\t")
        writer.writerow(
            ("row", "metric", "matched", "omitted", *CONFIGS, "slower", "explanation")
        )
        for row, metric, n, missing, costs, slow, note in comparison:
            numbers = {key: costs[key][metric] for key in CONFIGS}
            writer.writerow(
                (row, metric, n, missing, *numbers.values(), slow, note or "")
            )
            visible[row][metric] = (n, missing, numbers, slow, note)
    names = ("SymPy/Python", "SymPy/FLINT", "bela/Rust", "bela/FLINT")
    columns = ["Row", "Checked (inst / wall)", "Omitted (inst / wall)"]
    columns += [f"{n} instructions" for n in names] + [f"{n} ms" for n in names]
    columns.append("Slowdown / explanation")
    lines = [
        "# 0.1 speed comparison",
        "",
        "**Publication ready.**" if ready else "**Not ready for publication.**",
        "",
        "Totals sum per-item paired medians on the same checked items within each measure. `metrics.tsv` includes cycles; raw records include startup, individual samples, outputs, work kind, and peak process footprint. Guard agreement means the guarded test assertions passed. Guards with a reviewed dialect expectation are timed in all configurations but omitted from matched totals because the executed test bodies differ. Corpus agreement uses independent mathematical expectations or precision probes.",
        "",
        "| " + " | ".join(columns) + " |",
        "|" + "---|" * len(columns),
    ]
    for row, metrics in sorted(visible.items()):
        entries = [
            metrics.get(metric, ("—", "—", dict.fromkeys(CONFIGS), "", None))
            for metric in ("instructions", "wall_ns")
        ]
        values = [
            cell(e[2][config], metric)
            for e, metric in zip(entries, ("instructions", "wall_ns"), strict=True)
            for config in CONFIGS
        ]
        notes_for_row = [
            f"{name}: {e[3]}" + (f" ({e[4]})" if e[4] else " (unexplained)")
            for name, e in metrics.items()
            if e[3]
        ]
        note = "; ".join(notes_for_row).replace("|", "/").replace("\n", " ") or "—"
        joined = [
            row,
            f"{entries[0][0]} / {entries[1][0]}",
            f"{entries[0][1]} / {entries[1][1]}",
            *values,
            note,
        ]
        lines.append("| " + " | ".join(joined) + " |")
    (folder / "table.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{folder / 'table.md'} ({'publication ready' if ready else 'not ready'})")
    # Collection can finish successfully while exposing disagreements. The
    # publication decision remains explicit in the table, not a shell error.
    return 0
