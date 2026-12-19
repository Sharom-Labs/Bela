"""Operation-shaped adversarial table cases, independent of backend results."""

import hashlib
import random

from just.fuzzing._fuzz_checked_grammar import OPS as CHECKED
from just.fuzzing._fuzz_checked_grammar import extended

OPS = tuple(sorted((*CHECKED, "integrate-definite")))
FAMILIES = (
    "assumptions-branches",
    "singular-piecewise",
    "large-near",
    "regression-shapes",
)


FOCUSED_FAMILIES = {
    "trig-near-cancel": "trigsimp",
    "limit-near-unit-exponential": "limit",
    "roots-close-multiplicities": "roots",
    "ode-large-forcing": "dsolve",
    "eigen-dyadic-cancellation": "MatrixBase.eigenvals",
}


def close_roots(index, a, b, k):
    # Materialize the dense coefficients instead of handing the producer
    # a factored input. Two nearby rational roots have separate, positive
    # multiplicities despite their separation being smaller than 1/100.
    q = 101 + index
    coefficients = [2**k]
    for slope, intercept, order in (
        (q, -(q + 1), 2 + a % 3),
        (q, -(q + 2), 2 + b % 2),
        (1, 1, 1),
    ):
        for _ in range(order):
            product = [0] * (len(coefficients) + 1)
            for i, value in enumerate(coefficients):
                product[i] += value * intercept
                product[i + 1] += value * slope
            coefficients = product
    source = "+".join(f"({c})*x**{i}" for i, c in enumerate(coefficients) if c)
    return f"Poly({source},x,domain='ZZ')"


def case(seed, index, op, family):
    token = hashlib.sha256(f"{seed}/{index}/{op}/{family}".encode()).digest()
    r = random.Random(token)
    a = r.randint(1, 17)
    b = r.randint(1, 11)
    n = r.randint(7, 16)
    k = r.randint(20, 140)
    x = "x"
    p = f"Symbol('p', {r.choice(('positive', 'negative', 'integer', 'real', 'complex'))}=True)"
    u = f"Symbol('u', {r.choice(('positive', 'real', 'complex'))}=True)"
    c = r.randint(-7, 7)
    t = f"(x-({c}))"
    pw = f"Piecewise((x**2+{a},x<{c}), (x-{b},True))"
    branch = r.choice(
        [
            f"log({p}*{u})",
            f"sqrt({p}**2)",
            f"atan({p})",
            f"(-{a})**Rational(1,3)",
            f"sqrt({a}+sqrt({b}))",
        ]
    )
    large = f"(2**{k}*{t}**{n}+{b}*{t}+1)"
    shifted = f"(x-{a})"
    singular = r.choice(
        [f"(exp({t})-1)/{t}", f"exp(-1/{t}**2)", f"{t}**(-1)", f"Abs({t})+sign({t})"]
    )
    level = FAMILIES.index(family) if family in FAMILIES else None
    kw = {}
    if family in FOCUSED_FAMILIES and FOCUSED_FAMILIES[family] != op:
        raise ValueError(f"{family} does not support {op}")
    if family == "eigen-dyadic-cancellation":
        # The exact 2x2 determinant is one; both products are large enough
        # that a low-precision coefficient calculation can erase it.
        n = 4096 + 64 * (index + seed % 31)
        return {
            "kind": "matrix",
            "op": "eigenvals",
            "arg": None,
            "desc": [
                "matrix",
                3,
                3,
                [
                    ["float", str(n), 5],
                    ["int", n - 1],
                    ["int", 0],
                    ["int", n + 1],
                    ["int", n],
                    ["int", 0],
                    ["sym", "x"],
                    ["int", 0],
                    ["int", 0],
                ],
            ],
            "grammar": family,
            "slice": op,
            "seed": seed,
            "index": index,
            "raw_reference": True,
        }
    if family == "limit-near-unit-exponential":
        # The base is distinct at every index and lies close to one. Vary
        # both the end of the real axis and the sign of the growth rate.
        denominator = (1 << (k + 8)) * 2001 + index + 1
        numerator = denominator + (-1 if index & 1 else 1)
        slope = (-1 if index & 2 else 1) * a
        point = "oo" if index & 4 else "-oo"
        args = [
            f"Rational({numerator},{denominator})**({slope}*x+Rational({c},{b}))",
            x,
            point,
        ]
        kw = {"dir": ["$s", "T", r.choice(("+", "-", "+-"))]}
    elif family == "roots-close-multiplicities":
        args = [close_roots(index, a, b, k)]
    elif family == "ode-large-forcing":
        f = 'Function("f")(x)'
        # A rational coefficient unique to each index survives cancellation.
        # Keep the ODE derivative-only so the checker can verify the whole
        # family (not just that a particular solution satisfies the equation).
        forcing = (
            f"{2**k}*{t}**{n} - {2**k - 1}*{t}**{n}"
            f" + Rational({index + 1},4099)*x + {a}"
        )
        args = [f"{f}.diff(x)-({forcing})", f]
    elif family == "trig-near-cancel":
        # Each index has a distinct large multiplier, and the resulting
        # exact small residual also varies. Keep every angle at x so the
        # independent half-angle polynomial checker can handle the slice.
        weight = 2**k * (index + 1) + 2 * index + 1
        degree = 2 + index % 4
        args = [
            (
                f"{weight}*(sin(x)**2+cos(x)**2)**{degree} - {weight}"
                f" + Rational({index + 1},{b + 1})*cos(x)**{1 + a % 3}"
            )
        ]
    elif op == "dsolve":
        f = 'Function("f")(x)'
        src = [
            f"{f}.diff(x)-{p}*{f}",
            f"{f}.diff(x)-({pw})",
            f"{f}.diff(x,2)-{large}",
            f"{f}.diff(x)-Piecewise((0,x<{c}),({a},True))",
        ][level]
        args = [src, f]
    elif op == "integrate-definite":
        args = [
            [f"{a}*sqrt(x**2)", pw, large, f"Abs(x-{c})*{a}"][level],
            f"(x,{-a},{b})",
        ]
    elif op in ("integrate", "rubi_integrate"):
        args = [
            [f"{p}*({t})**{b}", pw, large, f"({a}*sqrt(2)*x+{b})/(x**2+1)"][level],
            x,
        ]
    elif op in ("solve", "solveset", "roots"):
        source = [
            f"({p}+1)*({shifted})*(x**2-{b})",
            f"Piecewise(({t},x<={c}), (x-{a},True))",
            f"expand(2**{k}*({shifted})**{n}*(x+{b}))",
            f"sqrt({u}**2)-x",
        ][level]
        args = [source, x]
        if op == "solveset":
            kw = {"domain": ["$s", "E", r.choice(("S.Reals", "S.Complexes"))]}
    elif op in ("solve_univariate_inequality", "reduce_inequalities"):
        source = [
            f"Abs({t}) <= {a}",
            f"(x-{a})/(x+{b}) >= 0",
            f"{large} > 0",
            f"(x-{a})**2 <= 0",
        ][level]
        args = [f"[{source}]" if op == "reduce_inequalities" else source, x]
        if op == "solve_univariate_inequality":
            kw = {"relational": False}
    elif op in ("limit", "series"):
        source = [
            f"sqrt({p}**2+{t}**2)",
            singular,
            f"2**{k}*(exp({t})-1-{t})/{t}**2",
            f"Piecewise((x,x<{c}),(1,x=={c}),(x+{a},True))".replace(
                f"x=={c}", f"Eq(x,{c})"
            ),
        ][level]
        args = [source, x, str(c)]
        kw = {"dir": ["$s", "T", r.choice(("+", "-"))]}
        if op == "series":
            args.append(str(3 + b % 3))
    elif op in ("summation", "product"):
        source = [
            f"{p}+x**2",
            f"Piecewise((x,x<{c}),(x+{a},True))",
            large,
            f"Abs(x-{c})+1",
        ][level]
        args = [source, f"(x,{-b},{a})"]
    elif op in ("apart", "together", "cancel", "factor", "simplify", "trigsimp"):
        source = [
            branch,
            f"({t}**2)/({t}*({t}+{a}))",
            f"{large}/({shifted})**2",
            f"({p}+1)*({t}**2)/({p}*{t})",
        ][level]
        if op == "trigsimp":
            source = [
                f"cos({p})*tan({p})",
                f"sin({t})**2+cos({t})**2+Abs({t})",
                f"2**{k}*(sin({t})**2+cos({t})**2)**{n}",
                f"atan({p})+atan(1/{p})",
            ][level]
        args = [source]
    elif op in ("Poly.gcd", "Poly.resultant"):
        args = [
            f"Poly(2**{k}*({shifted})**{n % 6 + 2}*(x+{b}),x,domain='ZZ')",
            f"Poly({a}*({shifted})*(x+{b + 1})**{n % 5 + 1},x,domain='ZZ')",
        ]
        if level == 0 or level == 3:
            args = [
                s.replace("domain='ZZ'", f"extension=sqrt({b})").replace(
                    "2**" + str(k), f"sqrt({b})"
                )
                for s in args
            ]
        elif level == 1:
            args[0] = "Poly(0,x)"
    elif op.startswith("MatrixBase."):
        suffix = op.split(".")[-1]
        aa, bb = [
            (p, str(b)),
            (str(a), str(-a)),
            (str(2**k), str(2**k + 1)),
            (f"sqrt({a})", f"sqrt({b})"),
        ][level]
        if suffix in ("rref", "rank"):
            args = [f"Matrix([[{aa},{bb},{a}], [{aa},{bb},{b}], [0,0,{a - b}]])"]
        elif suffix in ("eigenvals", "eigenvects"):
            args = [f"Matrix([[{aa}, {a}, 0],[0,{bb},{b}],[0,0,{aa}]])"]
        else:
            args = [f"Matrix([[{aa}, {aa}+1],[{bb},{bb}+1]])"]
    elif op in ("logcombine", "expand_log", "powsimp"):
        args = (
            {
                "logcombine": [
                    f"{a}*log({u})+log({p})",
                    f"log({t})+log(-{t})",
                    f"{2**k}*log({u})-log({p})",
                    f"log(-{a})+log(-{b})",
                ],
                "expand_log": [
                    f"log({p}*{u})",
                    f"log({t}**2)",
                    f"log({u}**{n}/{p})",
                    f"log((-{a})*(-{b}))",
                ],
                "powsimp": [
                    f"sqrt({p})*sqrt({u})",
                    f"sqrt({t})*sqrt(-{t})",
                    f"({p})**{n}*({u})**{n}",
                    f"(-{a})**Rational(1,3)*(-{b})**Rational(1,3)",
                ],
            }[op][level],
        )
    elif op == "nsimplify":
        src = [
            f'Float("{a}.125")*({branch})',
            f'Float("{b}.5")*({pw})',
            f'Float("{2**k}.125", {k}) + sqrt({a})',
            f'Float("0.00000000000000000001",80)+sqrt({a}+sqrt({b}))',
        ][level]
        args = [src]
        kw = {
            "rational": True,
            "rational_conversion": ["$s", "T", r.choice(("base10", "exact"))],
        }
    else:
        args, kw = extended(op, "mixed", r)
    actual = "integrate" if op == "integrate-definite" else op
    return {
        "kind": "table",
        "op": "@" + actual,
        "arg": None,
        "desc": ["table", actual, 0, [["$s", "E", s] for s in args], kw],
        "grammar": family,
        "slice": op,
        "seed": seed,
        "index": index,
        "raw_reference": True,
    }
