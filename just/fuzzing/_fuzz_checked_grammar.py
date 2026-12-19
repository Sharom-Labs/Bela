"""Structured, shrinkable scalar cases for the native result checkers.

Generate whole calls so related slots (ODE jets, variables and polynomial
factors) don't get independently mutated into unsupported shapes. Descriptions
use the ordinary table codec and shrinker, not a separate replay format.
"""

import random

from just.fuzzing._fuzz_result_check import OPS as CHECKED_OPS

SCALAR = ("factor", "integrate", "solve", "dsolve", "simplify")
OPS = SCALAR + tuple(sorted(CHECKED_OPS - set(SCALAR)))
FAMILIES = ("assumptions", "special", "piecewise", "large-degree", "mixed")


def expression(op, family, r):
    a, b = r.sample(range(-5, 7), 2)
    n = r.randint(6, 14)
    p = f"Symbol('p', {r.choice(('positive', 'negative', 'nonzero', 'integer'))}=True)"
    f = 'Function("f")(x)'
    d = f"{f}.diff(x)"
    spec = r.choice(("erf", "erfi", "Si", "fresnels", "fresnelc"))
    z = f"(x/4 + Rational({a}, 8))"
    s = f"{spec}({z})"
    pw = f"Piecewise((x**2 + ({a})*x, x < {b}), (x**3 - ({b})*x, True))"
    if op == "factor":
        return {
            "assumptions": f"expand((x - {p})**2*(x + ({a})))",
            "special": f"({s})**2 - ({a * a})",
            "piecewise": f"({pw})**2 - ({a * a})",
            "large-degree": f"expand((x**{n} - ({a}))*(x - ({b}))**2)",
            "mixed": f"expand((x**{n} + {p})*(x**2 - ({a * a})))",
        }[family], []
    if op == "integrate":
        return {
            "assumptions": f"{p}*x**{n} + ({a})*x",
            "special": f"diff({s}, x)",
            "piecewise": pw,
            "large-degree": f"x**{n} + ({a})*x**({n}-2) + ({b})*x",
            "mixed": f"diff({p}*{s} + x**{n}, x)",
        }[family], ["x"]
    if op == "solve":
        g = f"(x - ({a}))"
        return {
            "assumptions": f"{g}*Abs({p})",
            "special": f"x - {spec}(Rational({a}, 8))",
            "piecewise": f"Piecewise(({g}, x < {a + 1}), (x - ({a + 2}), True))",
            "large-degree": f"expand({g}**{n}*(x - ({b})))",
            "mixed": f"({g})**{n}*(x - {spec}(Rational({b}, 8)))",
        }[family], ["x"]
    if op == "dsolve":
        return {
            "assumptions": f"{d} - {p}*{f}",
            "special": f"{d} - diff({s}, x)",
            "piecewise": f"{d} - ({pw})",
            "large-degree": f"{f}.diff(x, {r.choice((1, 2, 3))}) - x**{n}",
            "mixed": f"{d} - {p}*x**{n}",
        }[family], [f]
    return {
        "assumptions": f"sqrt({p}**2) + ({a})*Abs({p})",
        "special": f"{spec}({z}) + {spec}(-{z}) + ({b})",
        "piecewise": f"({pw}) + Piecewise((x, x > {a}), (-x, True))",
        "large-degree": f"(x**{n} - ({a})**{n})/(x - ({a}))",
        "mixed": f"Abs({p})*({pw}) + ({s})",
    }[family], []


def extended(op, family, r):
    a, b, c = r.sample(range(-12, 13), 3)
    n = r.randint(1, 4)
    if op in ("Poly.gcd", "Poly.resultant"):
        domain = "QQ" if family in ("special", "mixed") else "ZZ"
        u = f"Rational({a or 1}, 3)" if domain == "QQ" else str(a or 1)
        f, g = f"(x-({b}))", f"(x-({c}))"
        lhs = f"({u})*{f}**{n}*{g}"
        rhs = f"({c or 1})*({'1' if family == 'mixed' else f})*(x**{n}+({a}))"
        if family == "piecewise":
            lhs = "0"
        return [f"Poly({e}, x, domain='{domain}')" for e in (lhs, rhs)], {}
    if op == "nsimplify":
        exact = family in ("mixed", "special")
        src = f"Float('{a}.{abs(b):02d}')"
        if family == "large-degree":
            src = f"x**{n} + {src}"
        if family == "mixed":
            src = f"x*{src} + Rational({c}, 7)"
        return [src], {
            "rational": True,
            "rational_conversion": ["$s", "T", "exact" if exact else "base10"],
        }
    if op in ("logcombine", "expand_log", "powsimp"):
        u, v = "Symbol('u', positive=True)", "Symbol('v', positive=True)"
        if op == "logcombine":
            src = f"({n})*log({u}) - log({v}) + ({c})"
        elif op == "expand_log":
            src = f"log(({u})**{n} / ({v})) + ({c})"
        else:
            k = (
                f"(Symbol('r', real=True)+Rational({a}, 3))"
                if family in ("mixed", "special")
                else f"Rational({a or 1}, 3)"
            )
            src = f"({u})**{k} * ({v})**{k} * ({c or 1})"
        return [src], {}
    if op in ("apart", "together", "cancel"):
        numer = f"(x**{n}+({a})*x+({b}))"
        f, g = f"(x-({a}))", f"(x-({b}))"
        return [
            {
                "assumptions": f"{numer}/({f}**2*{g})",
                "special": f"1/{f}+({c})/{g}**{n}",
                "piecewise": f"expand({f}*{numer})/expand({f}*{g})",
                "large-degree": f"(x**{n + 3}-({a})**{n + 3})/{f}",
                "mixed": f"({a})/{f} + (x+({c}))/({f}*{g})",
            }[family]
        ], {}
    if op == "trigsimp":
        return [
            r.choice(
                (
                    f"({a})*sin(x)**2+({a})*cos(x)**2+({b})",
                    f"({b})*tan(x)*cos(x)-({b})*sin(x)+({c})",
                    f"((sin(x)**2+cos(x)**2)**{n}+({b}))*cos(x)",
                )
            )
        ], {}
    if op == "roots":
        return [f"expand((x-({a}))**{n}*(x-({b}))*(x-({c})))", "x"], {}
    if op.startswith("MatrixBase."):
        # Include rectangular and rank-deficient matrices for row operations,
        # and triangular matrices with repeated rational eigenvalues.
        data = [[a, b, c], [0, b if n % 2 else a, c], [0, 0, c]]
        if op.endswith((".rref", ".rank")):
            data = [[r.randint(-7, 7) for _ in range(n)] for _ in range(1 + (a % 4))]
            if b % 2 and len(data) > 1:
                data[-1] = [2 * v for v in data[0]]
        return [f"Matrix({data!r})"], {}
    if op == "limit":
        e = r.choice(
            (
                f"(exp({n}*(x-({a})))-1)/(x-({a}))",
                f"(x-({a}))**(-{n})",
                f"sin({n}*(x-({a})))/(x-({a}))",
                f"({b})*x**{n}+({c})",
            )
        )
        return [e, "x", str(a)], {"dir": ["$s", "T", r.choice(("+", "-"))]}
    if op == "series":
        e = r.choice(
            (f"exp({n}*(x-({a})))", f"sin({n}*(x-({a})))", f"({b})*x**{n}+({c})")
        )
        return [e, "x", str(a), str(n + 1)], {}
    if op in ("summation", "product"):
        e = f"({a})*x**{n}+({b})" if op == "summation" else f"x+({c})"
        start = r.randint(-4, 4)
        return [e, f"(x,{start},{start + n + 1})"], {}
    if op == "solveset":
        return [f"(x-({a}))**{n}*(x-({b}))", "x"], {"domain": ["$s", "E", "S.Reals"]}
    if op == "solve_univariate_inequality":
        return [f"(x-({a}))*(x-({b})) {r.choice(('<', '<=', '>', '>='))} 0", "x"], {
            "relational": False
        }
    if op == "reduce_inequalities":
        lo, hi = sorted((a, b))
        return [f"[x>{lo}, x<={hi}]", "x"], {}
    raise AssertionError(op)


def case(seed, index, ops=OPS, *, definite=False):
    """Balanced operation/family cycles, with independent seeded coefficients."""
    op = ops[index % len(ops)]
    family = FAMILIES[(index // len(ops)) % len(FAMILIES)]
    r = random.Random((seed << 32) ^ index)
    if definite:
        assert op == "integrate"
        a, b, c = r.sample(range(-12, 13), 3)
        n = r.randint(2, 10)
        # Ascending, reversed and zero-width bounds, with varied polynomials.
        lo, hi = (a, a) if family == "piecewise" else (a, b)
        lo, hi = f"Rational({lo}, 5)", f"Rational({hi}, {5 if lo == hi else 3})"
        args = [f"(x-({c}))**{n} + Rational({b}, 7)*x", f"(x,{lo},{hi})"]
        kwargs = {}
    elif op in SCALAR:
        inp, args = expression(op, family, r)
        args, kwargs = [inp, *args], {}
    else:
        args, kwargs = extended(op, family, r)
    return {
        "kind": "table",
        "op": "@" + op,
        "arg": None,
        "desc": ["table", op, 0, [["$s", "E", s] for s in args], kwargs],
        "grammar": family,
    }
