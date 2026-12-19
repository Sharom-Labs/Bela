# /// script
# requires-python = ">=3.12"
# dependencies = ["mpmath>=1.1,<1.4", "sympy==1.14.0"]
# ///
"""Independently evaluate the pinned linear-symmetry quadrature cohort."""

import argparse
import json
import sys
from functools import lru_cache
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import mpmath as mp
import sympy as s

from just.benchmarks.cas_suite.ode_corpus import load
from just.benchmarks.cas_suite.ode_syntax import Constructor


def audit(ode, sol, ics, digits, order):
    with mp.workdps(digits):
        nodes, weights = mp.gauss_quadrature(order, "legendre")
        f = sol.lhs
        (x,) = f.args

        def compile_expr(expr, var):
            integral_nodes = [
                a
                for a in expr.atoms(s.Integral)
                if not any(b != a and b.has(a) for b in expr.atoms(s.Integral))
            ]
            names = [s.Dummy() for a in integral_nodes]
            fun = s.lambdify(
                [var, *names], expr.xreplace(dict(zip(integral_nodes, names))), "mpmath"
            )
            evaluators = []
            for a in integral_nodes:
                ((t, lo, hi),) = a.limits
                kernel = compile_expr(a.function, t)
                start = s.lambdify(var, lo, "mpmath")
                end = s.lambdify(var, hi, "mpmath")

                def integral(v, start=start, end=end, kernel=kernel):
                    l, h = start(v), end(v)
                    mid = (l + h) / 2
                    radius = (h - l) / 2
                    if not radius:
                        return mp.mpf(0)
                    return radius * mp.fsum(
                        w * kernel(mid + radius * y) for y, w in zip(nodes, weights)
                    )

                evaluators.append(lru_cache(None)(integral))
            return lambda v: fun(v, *(fn(v) for fn in evaluators))

        # All sampled positive intervals for the indefinite integrals lie to
        # the right of 2, beyond each real pole of these candidates. The
        # definite IVP chart uses its own limits, starting at 0, left of 1.
        body = sol.rhs.replace(
            lambda e: (
                isinstance(e, s.Integral) and any(len(lim) < 3 for lim in e.limits)
            ),
            lambda e: s.Integral(
                e.function,
                *(
                    lim if len(lim) == 3 else (lim[0], s.Integer(2), lim[-1])
                    for lim in e.limits
                ),
            ),
        )
        u = [f.diff(x, k) for k in range(3)]
        r = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
        poly = s.Poly(r, *u)
        funcs = [s.lambdify(x, poly.coeff_monomial(e), "mpmath") for e in u]
        forcing = s.lambdify(x, poly.TC(), "mpmath")
        maximum = 0
        for constants in [(2, -3), (-4, 5)]:
            v = body.subs(
                dict(zip(sorted(body.free_symbols - {x}, key=str), constants))
            )
            evaluators = [compile_expr(v.diff(x, k), x) for k in range(3)]
            for i in range(1, 7):
                t = mp.mpf(i) / 16 + (0 if ics else 2)
                residual = abs(
                    mp.fsum(
                        [
                            forcing(t),
                            *(fn(t) * y(t) for fn, y in zip(funcs, evaluators)),
                        ]
                    )
                )
                maximum = max(maximum, residual)
            for cond, value in ics.items():
                k = cond.expr.derivative_count if isinstance(cond, s.Subs) else 0
                t = cond.point[0] if k else cond.args[0]
                maximum = max(
                    maximum, abs(evaluators[k](mp.mpf(str(t))) - mp.mpf(str(value)))
                )
        return float(maximum)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("replay", type=Path)
    args = p.parse_args()
    ids = {
        381,
        904,
        907,
        1346,
        1347,
        1348,
        1353,
        1354,
        1757,
        1832,
        1836,
        2411,
        2593,
        3790,
    }
    rows = {r["id"]: r for r in load() if r["id"] in ids}
    seen = set()
    for line in args.replay.read_text().splitlines():
        r = json.loads(line)
        i = r["id"]
        if i not in ids or r["mode"] != "native":
            continue
        if r["status"] != "symbolic_only" or i in seen:
            raise ValueError(f"unexpected replay result for {i}")
        seen.add(i)
        c = Constructor(s)
        values, kwargs = c.program(rows[i]["source"])
        sol = c.candidate(r["solve"]["candidate_srepr"])
        ode, ics = values[0], kwargs.get("ics", {})
        a, b = audit(ode, sol, ics, 38, 14), audit(ode, sol, ics, 58, 24)
        print(i, a, b, flush=True)
        if not (a < 1e-25 and b < 1e-45):
            raise ValueError(f"quadrature did not verify {i}")
    if seen != ids:
        raise ValueError(f"missing rows: {sorted(ids - seen)}")


if __name__ == "__main__":
    main()
