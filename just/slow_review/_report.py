"""Markdown tables for docs/notes/benchmarks/slowest-sympy.md.

Items whose code may not be redistributed (Stack Overflow posts, the
benchmark suite without a stated license) appear by id only.
"""

from __future__ import annotations

import json

from _items import OUT, _env


def fmt_s(side):
    if side.get("status") in ("timeout", "running"):
        return f">{side.get('limit_s') or side.get('seconds'):.0f}"
    s = side.get("seconds")
    return "" if s is None else (f"{s:.2f}" if s < 10 else f"{s:.1f}")


def fmt_i(side):
    i = side.get("instructions")
    return "" if not i else f"{i / 1e9:.2f}"


def hot(profiles, ident):
    entry = profiles.get(ident) or {}
    rows = entry.get("top_inclusive") or []
    deep = [r for r in rows if r["share_cum"] < 0.98] or rows
    return deep[0]["func"].split("(")[-1].rstrip(")") if deep else ""


def excerpt(row):
    """Short code for redistributable problem-set items (posts: id only)."""
    if not row.get("redistributable") or row["source"] not in ("fricas", "reduce", "rubi"):
        return ""
    import re

    code = row.get("code") or ""
    lines = [l for l in code.splitlines() if "integrate(" in l or "limit(" in l or "diff(" in l]
    text = (lines[0] if lines else "").replace("result = ", "")
    text = re.sub(r"Integer\((-?\d+)\)", r"\1", text).replace("s_", "")
    return f" `{text[:90]}`" if text else ""


def verdict(row):
    note = row.get("agreement_note") or ""
    if note.startswith("accepted difference"):
        return "bela (accepted difference in the ledger)"
    if row.get("verdict"):
        v = row["verdict"]
        return f"SymPy: {v['sympy']}; bela: {v['sympy_bela']}"
    if row["agreement"] == "different" and row["source"] == "sympy-tests":
        return note[:90]
    if row["status"] != "both finished":
        return "bela did not finish" if row["status"] == "bela unfinished" else ""
    return "both agree; bela slower"


def label(row):
    ident = row["id"]
    if ident.startswith("sympy-test:"):
        return "`" + ident.removeprefix("sympy-test:") + "`"
    if ident.startswith("sympy-bench:"):
        return "bench `" + ident.removeprefix("sympy-bench:") + "`"
    return "`" + ident + "`" + excerpt(row)


def table(rows, profiles, paired):
    head = ("| # | item | SymPy s | SymPy Gi | bela s | bela Gi | ratio (instr) | paired ratio | "
            "status | agreement | SymPy hot spot |\n|---:|---|---:|---:|---:|---:|---:|---:|---|---|---|\n")
    lines = []
    for n, r in enumerate(rows, 1):
        ratio = f"{r['ratio_instructions']:.1f}" if r.get("ratio_instructions") else ""
        p = paired.get(r["id"], {}).get("ratio_instructions")
        lines.append(
            f"| {n} | {label(r)} | {fmt_s(r['sympy'])} | {fmt_i(r['sympy'])} | {fmt_s(r['sympy_bela'])} | "
            f"{fmt_i(r['sympy_bela'])} | {ratio} | {'' if p is None else f'{p:.1f}'} | {r['status']} | "
            f"{r['agreement']} | {hot(profiles, r['id'])} |")
    return head + "\n".join(lines) + "\n"


def main():
    rows = [json.loads(l) for l in (OUT / "candidates.jsonl").open(encoding="utf-8")]
    profiles = {}
    path = OUT / "profiles/sympy-summary.json"
    if path.exists():
        profiles = json.loads(path.read_text(encoding="utf-8"))
    paired = {}
    path = OUT / "paired/runs.jsonl"
    if path.exists():
        paired = {json.loads(l)["id"]: json.loads(l) for l in path.open(encoding="utf-8") if l.strip()}
    summary = json.loads((OUT / "summary.json").read_text(encoding="utf-8"))
    commits = {r["sympy_bela"].get("bela_source_commit") for r in rows if r["sympy_bela"]["status"] != "missing"}
    commits.update(r.get("bela_source_commit") for r in paired.values())
    commits.update(r.get("bela_source_commit") for r in profiles.values())
    for line in _env.build_lines(_env.provenance(commits or {None})):
        print(line, end="\n\n")
    print("## Sources\n")
    print("| source | items | slow | both finished | SymPy unfinished | bela unfinished | neither | "
          "SymPy s (agreeing, both finished) | bela s | SymPy/bela instr |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for source, s in summary["per_source"].items():
        st, b = s["status"], s["both_finished"]
        print(f"| {source} | {s['items']} | {s['slow_items']} | {st.get('both finished', 0)} | "
              f"{st.get('SymPy unfinished', 0)} | {st.get('bela unfinished', 0)} | {st.get('neither', 0)} | "
              f"{b['sympy_seconds']} | {b['bela_seconds']} | {b['instructions_ratio']} |")
    print()
    ranked = [r for r in rows if r["agreement"] != "skipped"]
    finished = [r for r in ranked if r["status"] == "both finished" and r.get("comparable")]
    print("## Top 40 by SymPy cost, both finished and agreeing\n")
    print(table(finished[:40], profiles, paired))
    print("## SymPy unfinished, bela finished\n")
    print(table([r for r in ranked if r["status"] == "SymPy unfinished"], profiles, paired))
    print("## Neither finished\n")
    print("| item | limit s | SymPy hot spot |\n|---|---:|---|")
    for r in ranked:
        if r["status"] == "neither":
            print(f"| {label(r)} | {r['sympy'].get('limit_s') or ''} | {hot(profiles, r['id'])} |")
    print()
    print("## bela slower, unfinished, or different\n")
    losses = [r for r in rows if r["bela_slower"] or r["status"] == "bela unfinished"
              or r["agreement"] == "different"]
    print("| # | item | SymPy s | bela s | ratio (instr) | paired ratio | status | who is right |")
    print("|---:|---|---:|---:|---:|---:|---|---|")
    for n, r in enumerate(losses, 1):
        ratio = f"{r['ratio_instructions']:.2f}" if r.get("ratio_instructions") else ""
        p = paired.get(r["id"], {}).get("ratio_instructions")
        print(f"| {n} | {label(r)} | {fmt_s(r['sympy'])} | {fmt_s(r['sympy_bela'])} | {ratio} | "
              f"{'' if p is None else f'{p:.2f}'} | {r['status']} | {verdict(r)} |")
    print()

if __name__ == "__main__":
    main()
