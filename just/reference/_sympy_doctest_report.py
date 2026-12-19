"""Results of just/reference/sympy_doctests.py: assembly, categories and the summary."""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import re
from collections import Counter, defaultdict

BAD = ("fail", "error", "timeout", "hung", "notrun")


def top_level(module: str) -> str:
    parts = module.split(".")
    return parts[1] if len(parts) > 1 else parts[0]


def category(example: dict) -> str:
    """A coarse reason for a failing example (the report's categories)."""
    got, want, outcome = example.get("got", ""), example["want"], example["outcome"]
    if outcome in ("timeout", "hung", "notrun"):
        return "timeout/hung"
    if outcome == "error":
        if "sympy_bela has no " in got or got.startswith(
            ("ImportError", "ModuleNotFoundError")
        ):
            return "missing name"
        if got.startswith("AttributeError"):
            return "missing attribute"
        if got.startswith("NotImplementedError"):
            return "not implemented"
        return "exception: " + got.split(":", 1)[0].split("\n")[-1][:40]
    if example.get("raises") or re.search(
        r"^Traceback \(most recent call last\)", got, re.MULTILINE
    ):
        return "wrong or missing exception"
    squash = lambda s: sorted(s.replace(" ", "").replace("\n", ""))
    if squash(got) == squash(want):
        return "printing: order/spacing"
    if "sympy_bela" in got:
        return "printing: bela type/module name"
    return "wrong result"


def assemble(raw: dict, mode: str) -> dict:
    """Per-docstring results from each module's child records."""
    docstrings, module_errors, seconds = [], {}, {}
    for module, run in raw.items():
        seconds[module] = round(run["seconds"], 3)
        if run["notes"]:
            module_errors[module] = "; ".join(run["notes"])
        docs: dict[str, dict] = {}
        hung: dict[str, str] = {}
        for r in run["records"]:
            kind = r["type"]
            if kind == "module":
                module_errors[module] = r["error"]
            elif kind == "skip":
                docs[r["name"]] = {
                    "lineno": r["lineno"],
                    "skip_reason": r["reason"],
                    "examples": [{"outcome": "skip"}] * r["examples"],
                }
            elif kind == "start":
                docs[r["name"]] = {
                    "lineno": r["lineno"],
                    "examples": [
                        {**e, "outcome": "skip" if e["skip"] else None}
                        for e in r["examples"]
                    ],
                }
            elif kind == "example":
                docs[r["name"]]["examples"][r["index"]].update(
                    outcome=r["outcome"], **({"got": r["got"]} if "got" in r else {})
                )
            elif kind == "hung":
                hung[r["name"]] = r["reason"]
        for name, doc in docs.items():
            pending = [e for e in doc["examples"] if e["outcome"] is None]
            if pending and name in hung:
                pending[0].update(outcome="hung", got=hung[name])
            for e in pending:
                if e["outcome"] is None:
                    e["outcome"] = "notrun"
            docstrings.append(summarize(module, name, doc))
    seen = Counter()
    for d in sorted(docstrings, key=lambda d: (d["id"], d["lineno"])):
        seen[d["id"]] += 1
        if seen[d["id"]] > 1:  # rare duplicate names: keep IDs unique
            d["id"] += f"[{seen[d['id']]}]"
    docstrings.sort(key=lambda d: d["id"])
    return {
        "mode": mode,
        "docstrings": docstrings,
        "module_errors": module_errors,
        "seconds": seconds,
        **totals(docstrings),
    }


def summarize(module: str, name: str, doc: dict) -> dict:
    outcomes = [e["outcome"] for e in doc["examples"]]
    first = next((i for i, o in enumerate(outcomes) if o in BAD), None)
    if first is None:
        status = "pass" if "pass" in outcomes else "skip"
    else:
        status = "fail" if outcomes[first] == "fail" else "error"
    result = {
        "id": name,
        "module": module,
        "top": top_level(module),
        "lineno": doc["lineno"],
        "status": status,
        "outcomes": "".join(o[0].upper() if o != "notrun" else "-" for o in outcomes),
        "examples": len(outcomes),
        "passed": outcomes.count("pass"),
        "failed": outcomes.count("fail"),
        "errored": sum(
            outcomes.count(o) for o in ("error", "timeout", "hung", "notrun")
        ),
        "skipped": outcomes.count("skip"),
    }
    if "skip_reason" in doc:
        result["skip_reason"] = doc["skip_reason"]
    if first is not None:
        e = doc["examples"][first]
        result["first_failure"] = {
            "index": first,
            "lineno": e["lineno"],
            "outcome": e["outcome"],
            "source": e["source"],
            "expected": e["want"],
            "got": e.get("got", ""),
            "category": category(e),
        }
    return result


def counts(docs: list[dict]) -> dict:
    c = {f"docstrings_{s}": 0 for s in ("pass", "fail", "error", "skip")}
    c.update({f"examples_{k}": 0 for k in ("passed", "failed", "errored", "skipped")})
    for d in docs:
        c[f"docstrings_{d['status']}"] += 1
        for k in ("passed", "failed", "errored", "skipped"):
            c[f"examples_{k}"] += d[k]
    return c


def totals(docs: list[dict]) -> dict:
    by_top = defaultdict(list)
    for d in docs:
        by_top[d["top"]].append(d)
    return {
        "totals": counts(docs),
        "by_module": {t: counts(v) for t, v in by_top.items()},
    }


def compare(result: dict, reference: dict | None) -> dict | None:
    """Pass rates relative to the reference run, over its modules here."""
    if reference is None or result["mode"] != "sympy_bela":
        return None
    here = {d["module"] for d in result["docstrings"]} | set(result["module_errors"])
    ours = {d["id"]: d for d in result["docstrings"]}
    rel = defaultdict(lambda: Counter())
    for d in reference["docstrings"]:
        if d["module"] not in here:
            continue
        mine = ours.get(d["id"])
        r = rel[d["top"]]
        if d["status"] == "pass":
            r["ref_docstrings"] += 1
            r["docstrings"] += bool(mine and mine["status"] == "pass")
        for i, o in enumerate(d["outcomes"]):
            if o == "P":
                r["ref_examples"] += 1
                r["examples"] += bool(
                    mine and i < len(mine["outcomes"]) and mine["outcomes"][i] == "P"
                )
    overall = Counter()
    for r in rel.values():
        overall.update(r)
    return {"overall": dict(overall), "by_module": {t: dict(r) for t, r in rel.items()}}


def pct(n: int, d: int) -> str:
    return f"{100 * n / d:5.1f}%" if d else "    -"


def print_summary(result: dict, rel: dict | None, *, failures: bool = False) -> None:
    docs = result["docstrings"]
    if failures:
        for d in docs:
            if d["status"] in ("fail", "error"):
                f = d["first_failure"]
                print(
                    f"{d['id']} [{f['category']}] example {f['index']} line {f['lineno']}"
                )
                print("    >>> " + f["source"].rstrip().replace("\n", "\n    ... "))
                print(
                    "    expected: "
                    + f["expected"].rstrip()[:300].replace("\n", "\n              ")
                )
                print(
                    "    got:      "
                    + f["got"].rstrip()[:300].replace("\n", "\n              ")
                )
        print()
    head = (
        f"{'module':<18}{'doc pass':>9}{'fail':>6}{'err':>6}{'skip':>6}"
        f"{'ex pass':>9}{'fail':>6}{'err':>6}{'skip':>6}"
    )
    if rel:
        head += f"{'ref doc':>9}{'rel':>8}{'ref ex':>8}{'rel':>8}"
    print(head)
    by = result["by_module"]
    order = sorted(
        by, key=lambda t: (-(by[t]["docstrings_fail"] + by[t]["docstrings_error"]), t)
    )
    for t in [*order, None]:
        c = result["totals"] if t is None else by[t]
        line = (
            f"{'TOTAL' if t is None else t:<18}{c['docstrings_pass']:>9}"
            f"{c['docstrings_fail']:>6}{c['docstrings_error']:>6}{c['docstrings_skip']:>6}"
            f"{c['examples_passed']:>9}{c['examples_failed']:>6}"
            f"{c['examples_errored']:>6}{c['examples_skipped']:>6}"
        )
        if rel:
            r = rel["overall"] if t is None else rel["by_module"].get(t, {})
            line += (
                f"{r.get('ref_docstrings', 0):>9}"
                f"{pct(r.get('docstrings', 0), r.get('ref_docstrings', 0)):>8}"
                f"{r.get('ref_examples', 0):>8}"
                f"{pct(r.get('examples', 0), r.get('ref_examples', 0)):>8}"
            )
        print(line)
    cats = Counter(d["first_failure"]["category"] for d in docs if "first_failure" in d)
    if cats:
        print("\nfirst failure of each failing docstring, by category:")
        for name, n in cats.most_common(15):
            print(f"  {n:6}  {name}")
    if result["module_errors"]:
        print(f"\nmodules that could not run: {len(result['module_errors'])}")
        for m, e in sorted(result["module_errors"].items())[:20]:
            print(f"  {m}: {e[:150]}")
    t = result["totals"]
    print(
        f"\n{result['mode']}: {t['docstrings_pass']} of "
        f"{t['docstrings_pass'] + t['docstrings_fail'] + t['docstrings_error']} docstrings "
        f"and {t['examples_passed']} of "
        f"{t['examples_passed'] + t['examples_failed'] + t['examples_errored']} "
        f"examples pass ({t['docstrings_skip']} docstrings / {t['examples_skipped']} "
        f"examples skipped) in {result['wall_seconds']:.0f}s"
    )
    if rel:
        o = rel["overall"]
        print(
            f"relative to SymPy: {o.get('docstrings', 0)} of {o.get('ref_docstrings', 0)} "
            f"reference-passing docstrings ({pct(o.get('docstrings', 0), o.get('ref_docstrings', 0)).strip()}), "
            f"{o.get('examples', 0)} of {o.get('ref_examples', 0)} reference-passing examples "
            f"({pct(o.get('examples', 0), o.get('ref_examples', 0)).strip()})"
        )
    elif result["mode"] == "sympy_bela":
        print(
            "no saved reference run: run `just sympy-doctests --reference` for the denominator"
        )
