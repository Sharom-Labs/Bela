"""Merge every screening result into candidates.jsonl and summary.json.

One row per item: source, licence, whether its code may be redistributed,
the code (or a pointer when it may not), both engines' CAS instructions and
seconds, the status class and the output agreement. Rows are ranked by SymPy
cost (an unfinished SymPy run ranks by its limit, as a lower bound).
"""

from __future__ import annotations

import json
from pathlib import Path

from _items import OUT, ROOT, _env, source_of

SITE = ROOT / "target/realworld/env/lib/python3.14/site-packages"
SLOW_SECONDS = 1.0
LICENSES = {
    "sympy-tests": ("BSD-3-Clause", True),
    "sympy-benchmarks": ("none stated in the repository", False),
    "rubi": ("MIT", True),
    "fricas": ("BSD-3-Clause", True),
    "reduce": ("BSD-2-Clause", True),
}


def jsonl(path: Path):
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line]


def by_engine(rows):
    out = {}
    for row in rows:
        out.setdefault(row["id"], {})[row["engine"]] = row  # last run wins
    return out


def finished(run):
    if run is None:
        return False
    if run.get("status") == "timeout":
        return False
    if run.get("status") == "running":  # cells worker cut off mid-item
        return False
    return True


def side(run):
    if run is None:
        return {"status": "missing", "instructions": None, "seconds": None, "ipc": None,
                "error": None, "limit_s": None}
    seconds = (run.get("wall_ns") or 0) / 1e9
    if not finished(run):
        seconds = run.get("limit_s") or seconds
    return {
        "status": run.get("status"),
        "instructions": run.get("instructions") if finished(run) else None,
        "seconds": round(seconds, 4),
        "ipc": run.get("ipc"),
        "error": run.get("error"),
        "limit_s": run.get("limit_s"),
        "bela_source_commit": run.get("bela_source_commit"),
    }


def status_class(s, a):
    fs, fa = finished(s), finished(a)
    return {(True, True): "both finished", (False, True): "SymPy unfinished",
            (True, False): "bela unfinished", (False, False): "neither"}[(fs, fa)]


def exc_type(text):
    return (text or "").split(":", 1)[0]


def agree_test(s, a):
    if s["status"] == "load-error" or a["status"] in ("load-error", "crash"):
        return "error", a.get("error") or a.get("stderr_tail", "")[-200:]
    if s["status"] == a["status"] == "passed":
        return "identical", None
    if s["status"] == a["status"] == "failed":
        same = exc_type(s.get("error")) == exc_type(a.get("error"))
        return ("identical" if same else "different"), f"SymPy {s.get('error')}; bela {a.get('error')}"
    if a["status"] == "passed":
        return "different", f"bela meets the test's expectation; SymPy: {s.get('error')}"
    kind = "different" if exc_type(a.get("error")) == "AssertionError" else "error"
    return kind, a.get("error")


def agree_bench(s, a):
    if s["status"] == a["status"] == "load-error":
        return "skipped", f"benchmark does not set up on either engine: {s.get('error')}"
    if a["status"] in ("load-error", "crash") or s["status"] in ("load-error", "crash"):
        return "error", a.get("error") or s.get("error")
    if s["status"] == "passed" and a["status"] == "passed":
        if a.get("teardown", "ok") != "ok" and s.get("teardown", "ok") == "ok":
            return "different", f"bela fails the benchmark's reference check: {a['teardown']}"
        same = (s.get("result"), s.get("values")) == (a.get("result"), a.get("values"))
        return ("identical" if same else "different"), None
    if s["status"] == a["status"]:
        return "identical", f"both fail: {s.get('error')}"
    return "error", a.get("error") or s.get("error")


def agree_rubi(s, a):
    if a["status"] != "passed" or s["status"] != "passed":
        if a["status"] == s["status"]:
            return "identical", "both fail"
        return "error", a.get("error") or s.get("error")
    if s.get("result") == a.get("result"):
        if s.get("unevaluated"):
            return "identical", "both leave the integral unevaluated"
        return "identical", None
    sc, ac = s.get("derivative_check"), a.get("derivative_check")
    if a.get("unevaluated") and not s.get("unevaluated"):
        return "different", "bela leaves the integral unevaluated"
    if s.get("unevaluated") and not a.get("unevaluated"):
        return "different", f"SymPy leaves it unevaluated; bela derivative check: {ac}"
    if sc == "ok" and ac == "ok":
        return "equivalent", "both antiderivatives pass the derivative check"
    return "different", f"derivative check SymPy {sc}, bela {ac}"


def agree_cells(s, a):
    so, ao = s.get("outputs", []), a.get("outputs", [])
    if so == ao:
        if any("Integral(" in (o.get("repr") or "") for o in so):
            return "identical", "both leave an integral unevaluated"
        return "identical", None
    checks_s = [o.get("repr") for o in so][-1:]
    checks_a = [o.get("repr") for o in ao][-1:]
    if checks_s == checks_a == ["0"] and len(so) > 1:
        return "equivalent", "both pass simplify(result - expected) == 0"
    if any("error" in o for o in ao) and not any("error" in o for o in so):
        return "error", next(o["error"] for o in ao if "error" in o)
    return "different", None


def test_source(ident):
    rel, _, test = ident.removeprefix("sympy-test:").partition("::")
    try:
        text = (SITE / "sympy" / rel).read_text(encoding="utf-8")
    except OSError:
        return None
    import ast

    for node in ast.parse(text).body:
        if isinstance(node, ast.FunctionDef) and node.name == test:
            lines = text.splitlines()
            start = min([d.lineno for d in node.decorator_list] + [node.lineno])
            return "\n".join(lines[start - 1 : node.end_lineno])[:6000]
    return None


def guarded():
    path = ROOT / "tests/py/sympy_suite_passing.txt"
    return set(path.read_text(encoding="utf-8").split()) if path.exists() else set()


def ledger():
    """Accepted differences: guarded tests where bela is verified correct."""
    path = ROOT / "tests/py/sympy_suite_differences.txt"
    pages = {}
    if path.exists():
        for line in path.read_text(encoding="utf-8").splitlines():
            if line and not line.startswith("#") and "\t" in line:
                node, page = line.split("\t")[:2]
                pages[node] = page
    return pages


def rows_from_workers():
    guard = guarded()
    accepted = ledger()
    targets = {r["id"]: r for r in jsonl(OUT / "tests/targets.jsonl")}
    rubi_targets = {r["id"]: r for r in jsonl(OUT / "rubi/targets.jsonl")}
    rows = []
    for kind, agree in (("tests", agree_test), ("bench", agree_bench),
                        ("rubi", agree_rubi), ("problems", agree_cells)):
        for ident, runs in by_engine(jsonl(OUT / kind / "runs.jsonl")).items():
            s, a = runs.get("sympy"), runs.get("sympy_bela")
            if s is None or a is None:
                continue  # still screening
            if kind == "rubi" and any("unsupported FullForm" in (r.get("stderr_tail") or "")
                                      for r in (s, a)):
                continue  # the translator cannot read this problem
            source = source_of(ident)
            license_, redistributable = LICENSES.get(source, ("unknown", False))
            row = {"id": ident, "source": source, "license": license_,
                   "redistributable": redistributable,
                   "sympy": side(s), "sympy_bela": side(a), "status": status_class(s, a)}
            if kind == "tests":
                row["reasons"] = targets.get(ident, {}).get("reasons", [])
                row["code"] = test_source(ident)
                row["pointer"] = "sympy/" + ident.removeprefix("sympy-test:")
                row["guarded"] = ident.removeprefix("sympy-test:") in guard
            elif kind == "bench":
                row["pointer"] = "sympy_benchmarks " + ident.removeprefix("sympy-bench:")
                row["code"] = None
            elif kind == "rubi":
                integrand = (s or a or {}).get("integrand")
                row["code"] = f"integrate({integrand}, x)" if integrand else None
                row["pointer"] = "Rubi MathematicaSyntaxTestSuite, 0 Independent test suites, " + ident
            else:
                safe = ident.replace("/", "_").replace(":", "_")
                item = json.loads((OUT / "problems/items" / f"{safe}.json").read_text("utf-8"))
                row["code"] = "\n".join(item["cells"])
                row["pointer"] = ident
            if s and a and finished(s) and finished(a):
                row["agreement"], row["agreement_note"] = agree(s, a)
                node = ident.removeprefix("sympy-test:")
                if kind == "tests" and row["agreement"] != "identical" and node in accepted:
                    row["agreement_note"] = f"accepted difference, bela verified correct: {accepted[node]}"
            else:
                row["agreement"], row["agreement_note"] = "n/a", None
            if kind == "rubi":
                row["checks"] = {"sympy": (s or {}).get("derivative_check"),
                                 "sympy_bela": (a or {}).get("derivative_check")}
            rows.append(row)
    return rows


POST_CLASS = {"identical": "identical", "equivalent": "equivalent", "different": "different",
              "bela-error": "error", "sympy-error": "error", "both-fail": "error",
              "skipped": "skipped"}


def rows_from_realworld(directory: Path, selected: Path):
    phrases = {r["id"]: r for r in jsonl(selected)}
    classes = {r["id"]: r for r in jsonl(directory / "classes.jsonl")}
    runs = {}
    for r in jsonl(directory / "runs.jsonl"):
        if r.get("purpose") in ("screen", None):
            runs.setdefault(r["id"], {}).setdefault(r["engine"], r)
    builds = {r.get("versions", {}).get("bela_source_commit")
              for r in jsonl(directory / "manifest.jsonl") if r.get("event") == "manifest"}
    legacy_commit = next(iter(builds)) if len(builds) == 1 else None
    rows = []
    for ident, cls in classes.items():
        pair = runs.get(ident, {})

        def post_side(run):
            if run is None:
                return None
            done = run.get("completed") and run.get("status") == "exited"
            program = run.get("program") or {}
            cells = run.get("cell_instructions") or []
            walls = run.get("cell_wall_ns") or []
            return {"status": "passed" if done else run.get("status"),
                    "instructions": program.get("instructions") if done else None,
                    "wall_ns": program.get("wall_ns") if done else sum(walls),
                    "ipc": run.get("ipc"), "limit_s": run.get("timeout_s"),
                    "bela_source_commit": run.get("bela_source_commit", legacy_commit),
                    "cell_instructions": cells,
                    "slowest_cell": max(range(len(cells)), key=cells.__getitem__) if cells else None}

        s, a = post_side(pair.get("sympy")), post_side(pair.get("sympy_bela"))
        for x in (s, a):
            if x and x["status"] != "passed":
                x["status"] = "timeout" if x["status"] in ("timeout", "memory", "killed") else x["status"]
        row = {"id": ident, "source": source_of(ident),
               "license": ",".join(cls.get("licenses", [])) or "unknown",
               "redistributable": bool(cls.get("redistributable")),
               "code": None, "pointer": ident,
               "sympy": side(s), "sympy_bela": side(a), "status": status_class(s, a),
               "agreement": POST_CLASS.get(cls["class"], cls["class"]),
               "agreement_note": cls.get("reason"),
               "slowness_post": ident in phrases,
               "slowness_phrases": phrases.get(ident, {}).get("phrases"),
               "slowest_cell": {"sympy": (s or {}).get("slowest_cell"),
                                "sympy_bela": (a or {}).get("slowest_cell")}}
        if row["status"] != "both finished" and row["agreement"] != "skipped":
            row["agreement_note"] = f"runner class {cls['class']}"
            row["agreement"] = "n/a"
        rows.append(row)
    return rows


def cost_key(row):
    s = row["sympy"]
    if s.get("status") == "timeout":
        return (1, s.get("limit_s") or 0, 0)
    return (0, s.get("seconds") or 0, s.get("instructions") or 0)


def verdicts():
    """Independent checks of differing answers: target/slow-review/verify/verdicts.json
    (written by _verify.py) overlaid by verify/manual.json (checks done by hand)."""
    found = {}
    for name in ("verdicts.json", "manual.json"):
        path = OUT / "verify" / name
        if path.exists():
            found.update(json.loads(path.read_text(encoding="utf-8")))
    return found


def apply_verdict(row, verdict):
    if "error" in verdict:
        return
    s, a = verdict.get("sympy", ""), verdict.get("sympy_bela", "")
    if verdict.get("agreement"):
        row["agreement"] = verdict["agreement"]
    elif s == "correct" and a == "correct":
        row["agreement"] = "equivalent"
    row["verdict"] = {"sympy": s, "sympy_bela": a}
    row["agreement_note"] = f"verified: SymPy {s}; bela {a}" + (
        f" ({verdict['note']})" if verdict.get("note") else "")


def merge():
    posts = {}
    for directory in sorted(OUT.glob("realworld*")):
        for row in rows_from_realworld(directory, OUT / "posts/selected.jsonl"):
            posts[row["id"]] = row
    rows = rows_from_workers() + list(posts.values())
    checked = verdicts()
    for row in rows:
        if row["id"] in checked:
            apply_verdict(row, checked[row["id"]])
    for row in rows:
        si, ai = row["sympy"].get("instructions"), row["sympy_bela"].get("instructions")
        row["ratio_instructions"] = round(si / ai, 3) if si and ai else None
        row["comparable"] = row["status"] == "both finished" and row["agreement"] in (
            "identical", "equivalent")
        ss, sa = row["sympy"].get("seconds"), row["sympy_bela"].get("seconds")
        row["ratio_seconds"] = round(ss / sa, 3) if ss and sa and row["status"] == "both finished" else None
        row["slow"] = (
            row["status"] in ("SymPy unfinished", "neither")
            or (row["sympy"].get("seconds") or 0) >= SLOW_SECONDS
            or bool(row.get("reasons") and row["source"] == "sympy-tests"
                    and not row["reasons"][0].startswith("stored"))
            or bool(row.get("slowness_post"))
        )
        row["bela_slower"] = bool(
            row["status"] == "bela unfinished"
            or (row["comparable"] and row["ratio_instructions"] is not None
                and row["ratio_instructions"] < 0.9
                and (row["sympy_bela"].get("seconds") or 0) >= 0.05)
        )
    rows.sort(key=cost_key, reverse=True)
    for rank, row in enumerate(rows, 1):
        row["rank_sympy_cost"] = rank
    with (OUT / "candidates.jsonl").open("w", encoding="utf-8") as stream:
        for row in rows:
            stream.write(json.dumps(row, sort_keys=True) + "\n")
    return rows


def summarize(rows):
    from collections import Counter

    # Totals compare like with like: both finished with agreeing output (a
    # test that fails early on one engine did less work there).
    both = [r for r in rows if r["status"] == "both finished"
            and r["agreement"] in ("identical", "equivalent")]
    slow_both = [r for r in both if r["slow"]]

    def total(group, engine, key):
        return sum(r[engine].get(key) or 0 for r in group)

    def block(group):
        si, ai = total(group, "sympy", "instructions"), total(group, "sympy_bela", "instructions")
        ss, sa = total(group, "sympy", "seconds"), total(group, "sympy_bela", "seconds")
        return {"items": len(group), "sympy_instructions": si, "bela_instructions": ai,
                "instructions_ratio": round(si / ai, 3) if ai else None,
                "sympy_seconds": round(ss, 2), "bela_seconds": round(sa, 2),
                "seconds_ratio": round(ss / sa, 3) if sa else None}

    per_source = {}
    for source in sorted({r["source"] for r in rows}):
        group = [r for r in rows if r["source"] == source]
        per_source[source] = {
            "items": len(group),
            "slow_items": sum(r["slow"] for r in group),
            "status": dict(Counter(r["status"] for r in group)),
            "agreement": dict(Counter(r["agreement"] for r in group)),
            "both_finished": block([r for r in both if r["source"] == source]),
            "slow_both_finished": block([r for r in slow_both if r["source"] == source]),
        }
    return {
        "items": len(rows),
        "bela_builds": _env.provenance(r["sympy_bela"].get("bela_source_commit") for r in rows
                                         if r["sympy_bela"]["status"] != "missing"),
        "slow_items": sum(r["slow"] for r in rows),
        "status": dict(Counter(r["status"] for r in rows)),
        "slow_status": dict(Counter(r["status"] for r in rows if r["slow"])),
        "agreement": dict(Counter(r["agreement"] for r in rows)),
        "both_finished": block(both),
        "slow_both_finished": block(slow_both),
        "bela_slower": sum(r["bela_slower"] for r in rows),
        "per_source": per_source,
        "metric": "retired instructions of CAS work only (imports and module loading excluded); "
                  "seconds are screening wall time on a loaded machine",
    }


def main():
    rows = merge()
    summary = summarize(rows)
    paired = OUT / "paired/summary.json"
    if paired.exists():
        summary["paired"] = json.loads(paired.read_text(encoding="utf-8"))
    (OUT / "summary.json").write_text(json.dumps(summary, indent=1, sort_keys=True) + "\n", "utf-8")
    print(json.dumps({k: summary[k] for k in ("items", "slow_items", "status", "agreement",
                                              "both_finished", "slow_both_finished")}, indent=1))


if __name__ == "__main__":
    main()
