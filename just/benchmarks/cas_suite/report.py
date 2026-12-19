"""Aggregate raw and graded rows into summary.json and report.md."""

import json
import statistics
from collections import Counter, defaultdict

from .verdicts import final_verdict

CORRECT = {"verified", "branch", "realline"}
OUTCOMES = (
    "verified",
    "branch",
    "realline",
    "wrong",
    "unevaluated",
    "unverifiable",
    "timeout",
    "error",
)


def outcome(raw, graded):
    if raw["status"] in {"timeout", "error"}:
        return raw["status"]
    if raw.get("unevaluated"):
        return "unevaluated"
    return final_verdict(graded or {}, raw.get("result"))


def letter(row, problem):
    """Abbasi-style A/B/C/F; U = returned but neither verified nor refuted."""
    o = row["outcome"]
    if o == "unverifiable":
        return "U"
    if o not in CORRECT:
        return "F"
    g = row["graded"]
    opt_class = g.get("optimal_function_class") or 1
    unnecessary_i = (
        g.get("has_I")
        and not g.get("optimal_has_I")
        and "I" not in problem["integrand"]
    )
    if g.get("function_class", 1) > opt_class or unnecessary_i:
        return "C"
    opt = g.get("optimal_leaf_count")
    if opt and g.get("leaf_count", 0) > 2 * opt:
        return "B"
    return "A"


def section(problem):
    return problem["suite"].split("/")[0]


def load_rows(out, problems):
    by_id = {p["id"]: p for p in problems}
    systems = {}
    for raw_path in sorted(out.glob("raw-*.jsonl")):
        label = raw_path.stem.removeprefix("raw-")
        graded_path = out / f"graded-{label}.jsonl"
        graded = {}
        if graded_path.exists():
            for line in graded_path.read_text(encoding="utf-8").splitlines():
                g = json.loads(line)
                graded[g["id"]] = g
        rows = {}
        for line in raw_path.read_text(encoding="utf-8").splitlines():
            raw = json.loads(line)
            if raw["id"] not in by_id:
                continue
            g = graded.get(raw["id"])
            row = {"id": raw["id"], "raw": raw, "graded": g or {}}
            row["outcome"] = outcome(raw, g)
            row["grade"] = letter(row, by_id[raw["id"]])
            rows[raw["id"]] = row
        systems[label] = rows
    return systems


def wall(row, cap=None):
    raw = row["raw"]
    if raw["status"] == "timeout":
        return cap if cap is not None else raw.get("elapsed_seconds") or 0.0
    return raw.get("integration_wall_seconds") or raw.get("elapsed_seconds") or 0.0


def pct(n, d):
    return 100.0 * n / d if d else 0.0


def quantile(values, q):
    if not values:
        return None
    values = sorted(values)
    return values[min(len(values) - 1, int(q * len(values)))]


def stats(rows, timeout):
    n = len(rows)
    counts = Counter(r["outcome"] for r in rows)
    grades = Counter(r["grade"] for r in rows)
    times = [wall(r, timeout) for r in rows]
    leaves = [
        r["graded"]["leaf_count"]
        for r in rows
        if r["outcome"] in CORRECT and r["graded"].get("leaf_count")
    ]
    return {
        "n": n,
        "counts": {o: counts[o] for o in OUTCOMES},
        "percent": {o: pct(counts[o], n) for o in OUTCOMES},
        "correct_percent": pct(sum(counts[o] for o in CORRECT), n),
        "grades": {g: grades[g] for g in "ABCUF"},
        "median_seconds": statistics.median(times) if times else None,
        "p95_seconds": quantile(times, 0.95),
        "median_leaf_count_correct": statistics.median(leaves) if leaves else None,
        "p95_leaf_count_correct": quantile(leaves, 0.95),
    }


def fmt(v, digits=3):
    if v is None:
        return "-"
    if isinstance(v, float):
        return (
            f"{v:.{digits}g}" if v < 1 else f"{v:.{digits}g}" if v < 100 else f"{v:.0f}"
        )
    return str(v)


def table(summary, labels):
    head = (
        "| System | N | Verified % | Correct (generic) % | **Wrong %** | Real-line mismatch % | "
        "Unevaluated % | Unverifiable % | Timeout % | Error % | A | B | C | U | F | "
        "Median s | p95 s | Median leaves | p95 leaves |\n|" + "---|" * 19 + "\n"
    )
    lines = []
    for label in labels:
        s = summary[label]
        p, c, g = s["percent"], s["counts"], s["grades"]
        lines.append(
            f"| {label} | {s['n']} | {p['verified']:.1f} | {s['correct_percent']:.1f} | "
            f"**{p['wrong']:.1f}** ({c['wrong']}) | {p['realline']:.1f} ({c['realline']}) | "
            f"{p['unevaluated']:.1f} | {p['unverifiable']:.1f} | {p['timeout']:.1f} | "
            f"{p['error']:.1f} | {g['A']} | {g['B']} | {g['C']} | {g['U']} | {g['F']} | "
            f"{fmt(s['median_seconds'])} | {fmt(s['p95_seconds'])} | "
            f"{fmt(s['median_leaf_count_correct'])} | {fmt(s['p95_leaf_count_correct'])} |"
        )
    return head + "\n".join(lines) + "\n"


def write(out, problems, meta):
    systems = load_rows(out, problems)
    if not systems:
        return
    timeout = (meta.get("integration") or {}).get("timeout_seconds")
    by_id = {p["id"]: p for p in problems}
    labels = list(systems)
    summary = {
        label: stats(list(rows.values()), timeout) for label, rows in systems.items()
    }
    sections = defaultdict(dict)
    for label, rows in systems.items():
        grouped = defaultdict(list)
        for r in rows.values():
            grouped[section(by_id[r["id"]])].append(r)
        for name, rs in grouped.items():
            sections[name][label] = stats(rs, timeout)
    (out / "summary.json").write_text(
        json.dumps({"systems": summary, "sections": sections, "meta": meta}, indent=2)
        + "\n",
        encoding="utf-8",
        newline="\n",
    )
    md = [
        f"# CAS integration benchmark run `{out.name}`\n\n",
        f"{len(problems)} problems; integration timeout {timeout}s.\n\n",
        "## Overall\n\n",
        table(summary, labels),
        "\n## Per section (correct % / wrong %)\n\n",
    ]
    md.append(
        "| Section | N | "
        + " | ".join(labels)
        + " |\n|"
        + "---|" * (len(labels) + 2)
        + "\n"
    )
    for name in sorted(sections):
        cells = []
        n = next(iter(sections[name].values()))["n"]
        for label in labels:
            s = sections[name].get(label)
            cells.append(
                f"{s['correct_percent']:.0f} / {s['percent']['wrong']:.0f}"
                if s
                else "-"
            )
        md.append(f"| {name} | {n} | " + " | ".join(cells) + " |\n")
    for kind, title in (
        ("wrong", "Wrong answers"),
        ("realline", "Real-line mismatches"),
    ):
        md.append(f"\n## {title}\n")
        for label in labels:
            listing(md, systems[label], label, kind, by_id)
    (out / "report.md").write_text("".join(md), encoding="utf-8", newline="\n")


def listing(md, rows, label, kind, by_id):
    wrong = [r for r in rows.values() if r["outcome"] == kind]
    if label == "sympy_bela+rubi" or not wrong:
        return
    md.append(f"\n### {label} ({len(wrong)})\n")
    for r in sorted(wrong, key=lambda r: r["id"]):
        p = by_id[r["id"]]
        md.append(
            f"\n- `{r['id']}`: `integrate({p['integrand']}, {p['variable']})`\n"
            f"  - result: `{r['raw'].get('result', '')[:600]}`\n"
            f"  - witness: {witness(r)}\n"
        )


def witness(row):
    for region in row["graded"].get("numeric", []):
        for point in region["points"]:
            if point["verdict"] == "fail":
                vals = ", ".join(f"{k}={v}" for k, v in point["values"].items())
                return (
                    f"region {region['region']}, {vals}, scaled error {point['error']}"
                )
    return "-"
