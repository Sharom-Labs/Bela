"""Emit recorded outputs for the local Sage-style corpus using Sage as a program.

Run through slots: /absolute/path/to/sage -python just/benchmarks/speed_sage_record.py
No Sage source, manuals or doctests are read. Nothing is written in the tree.
"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from just.benchmarks.speed_math import CONSTANTS, FUNCTIONS, evaluate, expression


def run(row, sage):
    names = row.get("symbols", {})
    ns = {
        name: getattr(sage, name)
        for name in FUNCTIONS | CONSTANTS
        if hasattr(sage, name)
    }
    ns.update({name: sage.SR.var(name) for name in names})
    ns.update(
        Integer=sage.ZZ,
        Rational=lambda a, b: sage.QQ(a) / sage.QQ(b),
        E=sage.e,
        Abs=abs,
    )

    def read(text):
        return sage.SR(evaluate(expression(text, names), ns, sage.SR))

    value = read(row["source"])
    op = row["op"]
    var = ns.get(row.get("variable"))
    extra = {"algorithm": "sympy"}
    match op:
        case "integrate":
            return str(value.integral(var, **extra))
        case "definite":
            return str(
                value.integral(var, read(row["lower"]), read(row["upper"]), **extra)
            )
        case "limit":
            return str(value.limit(**{row["variable"]: read(row["point"])}, **extra))
        case "summation":
            return str(
                sage.sum(value, var, read(row["lower"]), read(row["upper"]), **extra)
            )
        case "solve":
            return [
                str(rhs)
                for rhs in sorted(
                    eq.rhs() for eq in sage.solve(value == 0, var, **extra)
                )
            ]
        case "simplify":
            return str(value.simplify(**extra))
        case "sympify":
            return str(sage.SR(value._sympy_()))
        case _:
            raise ValueError(op)


def main():
    import sage.all as sage

    for line in (
        (ROOT / "tests/corpora/sage/cases.jsonl")
        .read_text(encoding="utf-8")
        .splitlines()
    ):
        row = json.loads(line)
        row["sage_output"] = run(row, sage)
        print(json.dumps(row, ensure_ascii=False, sort_keys=True), flush=True)


if __name__ == "__main__":
    main()
