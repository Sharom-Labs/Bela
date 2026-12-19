"""Render a complete dialect audit from two paired JSONL files."""

import argparse
import json
from pathlib import Path

PAGES = {
    "resultant": "resultant-loses-sign-after-odd-degree-swap.md",
    "sqf": "square-free-list-can-merge-coincident-finite-field-factors.md",
    "sqf_list": "square-free-list-can-merge-coincident-finite-field-factors.md",
}


def read(path):
    return list(map(json.loads, path.read_text().splitlines()))


def audit(before, after):
    for u, v in zip(before, after, strict=True):
        c = u["case"]
        assert c == v["case"]
        a, b, f = u["sympy_bela"], u["sympy"], v["sympy_bela"]
        assert f["status"] == "pass", (c, f)
        if a["value"] == f["value"]:
            assert a["status"] == "pass"
            continue
        assert a["status"] == b["status"] == "wrong", (c, a, b)
        op, domain, gens = c["op"], c["domain"], ", ".join(c["gens"].split())
        opts = {"sqrt2": "extension=sqrt(2)", "gaussian": "gaussian=True"}.get(domain)
        if opts is None:
            opts = (
                f"modulus={domain[3:]}"
                if domain.startswith("GF ")
                else f"domain='{domain}'"
            )
        f_call = f"Poly({c['f']}, {gens}, {opts})"
        g_call = f"Poly({c['g']}, {gens}, {opts})"
        call = (
            f"{f_call}.resultant({g_call})"
            if op == "resultant"
            else f"{op}({c['f']}, {gens}, {opts})"
        )
        yield f"| `{call}` | `{b['value']}` | `{f['value']}` | [{b['detail']}](../known-differences/{PAGES[op]}) |"


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("baseline", type=Path)
    p.add_argument("fixed", type=Path)
    opts = p.parse_args()
    print("| Public input | Pinned output | Corrected output | Exact refutation |")
    print("|---|---|---|---|")
    print(*audit(read(opts.baseline), read(opts.fixed)), sep="\n")


if __name__ == "__main__":
    main()
