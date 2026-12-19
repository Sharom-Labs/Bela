"""Independent check of differing antiderivatives (run with real SymPy).

    python _verify.py OUT_JSON

For every FriCAS, REDUCE, or Rubi item whose two engines returned different
text, each answer is parsed with real SymPy and differentiated, and the
derivative minus the integrand is evaluated with mpmath at random points
off the real axis's usual branch cuts (30 digits). An answer passes when the
gap is below 1e-15 relative to the integrand at every point; an answer that
still contains an Integral is "unevaluated". The verdict says who is right.
"""

from __future__ import annotations

import json
import random
import sys
from pathlib import Path

import mpmath
import sympy
from sympy import Integral, Symbol, sympify

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[1] / "target/slow-review"


def integrand_of(item):
    """Run the item's cells with integrate() capturing its arguments."""
    ns: dict = {}
    captured = []

    def capture(f, *args, **kwargs):
        captured.append((f, args))
        return Integral(f, *args)

    for index, cell in enumerate(item["cells"]):
        exec(cell, ns)  # noqa: S102 - trusted problem-set code
        if index == 0:
            ns["integrate"] = capture
        if captured:
            break
    f, args = captured[0]
    x = args[0] if not isinstance(args[0], tuple) else args[0][0]
    return f, x


def check(answer_text, f, x, points):
    if answer_text is None:
        return "missing"
    try:
        answer = sympify(answer_text, locals={x.name: x})
    except Exception as exc:  # noqa: BLE001
        return f"unparsed ({type(exc).__name__})"
    if answer.has(Integral):
        return "unevaluated"
    try:
        gap_expr = sympy.diff(answer, x) - f
        worst = 0.0
        for p in points:
            g = complex(gap_expr.subs(x, p).evalf(30))
            scale = max(1.0, abs(complex(f.subs(x, p).evalf(30))))
            worst = max(worst, abs(g) / scale)
        return "correct" if worst < 1e-15 else f"wrong (gap {worst:.2g})"
    except Exception as exc:  # noqa: BLE001
        return f"check failed ({type(exc).__name__})"


def main():
    rows = [json.loads(l) for l in (OUT / "candidates.jsonl").open(encoding="utf-8")]
    runs = {}
    for kind in ("problems", "rubi"):
        path = OUT / kind / "runs.jsonl"
        for line in path.open(encoding="utf-8"):
            r = json.loads(line)
            runs[(r["id"], r["engine"])] = r
    rng = random.Random(1)
    results = {}
    for row in rows:
        if row["source"] not in ("fricas", "reduce", "rubi") or row["agreement"] != "different":
            continue
        ident = row["id"]
        try:
            if row["source"] == "rubi":
                s = runs[(ident, "sympy")]
                x = Symbol("x")
                f = sympify(s["integrand"], locals={"x": x})
                answers = {e: runs[(ident, e)].get("result") for e in ("sympy", "sympy_bela")}
            else:
                safe = ident.replace("/", "_").replace(":", "_")
                item = json.loads((OUT / "problems/items" / f"{safe}.json").read_text("utf-8"))
                f, x = integrand_of(item)
                answers = {}
                for e in ("sympy", "sympy_bela"):
                    outs = runs[(ident, e)].get("outputs", [])
                    answers[e] = outs[0].get("repr") if outs else None
            points = [sympy.Rational(rng.randint(3, 17), 10) + sympy.I * sympy.Rational(rng.randint(1, 9), 20)
                      for _ in range(3)]
            verdict = {e: check(answers[e], f, x, points) for e in answers}
        except Exception as exc:  # noqa: BLE001
            verdict = {"error": f"{type(exc).__name__}: {exc}"[:200]}
        results[ident] = verdict
        print(ident, verdict, flush=True)
    Path(sys.argv[1]).write_text(json.dumps(results, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    mpmath.mp.dps = 30
    main()
