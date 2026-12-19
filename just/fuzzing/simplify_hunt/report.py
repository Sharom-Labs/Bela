"""Pair measured rows and emit the per-descriptor dialect audit table."""

import argparse
import json
from collections import Counter
from pathlib import Path

BUGS = {
    "conjugate-zero": "radsimp-introduces-a-conjugate-zero.md",
    "signed-infinity": "apart-distribution-loses-signed-infinity.md",
}


def rows(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def audit(before, after):
    for base, fixed in zip(before, after, strict=True):
        c = base["case"]
        if fixed["case"] != c:
            raise ValueError("case mismatch in paired replay")
        b, u, f = base["sympy_bela"], base["sympy"], fixed["sympy_bela"]
        if b["status"] != "wrong" and f["status"] == "wrong":
            raise ValueError(f"new wrong answer: {c}")
        if b["status"] != "wrong" or c["family"] not in BUGS:
            continue
        if u["status"] != "wrong" or f["status"] not in ("exact", "sampled"):
            raise ValueError(f"unverified change: {c}")
        kw = ", full=True" if c["mode"] == "full" else ""
        xarg = ", x" if c["op"] == "apart" else ""
        call = f"{c['op']}({c['source']}{xarg}{kw})"
        bug = BUGS[c["family"]]
        point = u["point"]
        witness = f"{point}: {u['input_ball']} → {u['output_ball']}"
        yield (
            f"| `{call}` | `{u['value']}` | `{f['value']}` | "
            f"[{u['certificate']}](../known-differences/{bug}) `{witness}` |"
        )


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("baseline", type=Path)
    p.add_argument("fixed", type=Path)
    p.add_argument("rollback", type=Path)
    p.add_argument("fixed_controls", type=Path)
    a = p.parse_args()
    b, f, h, c = map(rows, (a.baseline, a.fixed, a.rollback, a.fixed_controls))
    for name, run, engine in (
        ("base", b, "sympy_bela"),
        ("pinned", b, "sympy"),
        ("fixed", f, "sympy_bela"),
        ("rollback", h, "sympy_bela"),
        ("fixed controls", c, "sympy_bela"),
    ):
        print(
            f"{name}: {len(run)}; {dict(Counter(r[engine]['status'] for r in run))}\n"
        )
    print(
        "| Public call | Pinned SymPy 1.14.0 | Fixed bela | Certificate and witness |\n|---|---|---|---|"
    )
    print(*audit(b + h, f + c), sep="\n")


if __name__ == "__main__":
    main()
