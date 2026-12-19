"""Render the per-case audit of changed series outputs."""

import argparse
import json
from pathlib import Path


def load(path):
    return list(map(json.loads, path.read_text().splitlines()))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("base", type=Path)
    p.add_argument("fixed", type=Path)
    opts = p.parse_args()
    print("| Public call | Pinned SymPy 1.14.0 | Fixed bela | Certificate |")
    print("|---|---|---|---|")
    for base, after in zip(load(opts.base), load(opts.fixed), strict=True):
        c = base["case"]
        assert c == after["case"]
        a, pin, b = base["sympy_bela"], base["sympy"], after["sympy_bela"]
        if a == b:
            continue
        if a.get("value") == b.get("value") and a["status"] == b["status"]:
            continue
        assert (
            c["family"] == "Ei"
            and a["status"] == pin["status"] == "wrong"
            and b["status"] == "pass"
        ), (c, a, b)
        call = f"({c['source']}).series(x, oo, {c['n']}, dir='-')"
        url = "../known-differences/scaled-ei-series-drops-the-leading-term.md"
        print(
            f"| `{call}` | `{pin['value']}` | `{b['value']}` | [{pin['detail']}]({url}) |"
        )


if __name__ == "__main__":
    main()
