"""Division by a zero polynomial or domain element raises SymPy's
exception, with SymPy's message: each case runs in both libraries and must
give the same result, or the same exception type and message."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

POLY_FUNCS = ["div", "rem", "quo", "exquo", "pdiv", "prem", "pquo", "pexquo", "gcdex"]
POLY_OPTS = ["", ", domain='QQ'", ", modulus=7", ", domain='RR'", ", domain='ZZ[y]'"]

CASES = [
    # The reported cases.
    "div(x, 0, x)",
    "rem(x, 0, x)",
    "pdiv(x, 0, x)",
    "Poly(x, x).div(Poly(0, x))",
    # Without generators, with several, and `polys=True`.
    "div(x, 0)",
    "rem(x, 0)",
    "quo(x, 0)",
    "div(2, 0)",
    "div(0, 0, x)",
    "div(x*y, 0, x, y)",
    "div(x, 0, x, polys=True)",
    "Poly(x*y + 1, x, y).div(Poly(0, x, y))",
    # Operators: `/` gives `zoo`; `//`, `%` and `divmod` divide.
    "Poly(x**2, x) / Poly(0, x)",
    "Poly(x**2 + 1, x) // Poly(0, x)",
    "Poly(x**2 + 1, x) % Poly(0, x)",
    "divmod(Poly(x**2 + 1, x), Poly(0, x))",
    "Poly(x**2 + 1, x) // 0",
    "Poly(x**2 + 1, x) % 0",
    "Poly(x**2 + 1, x, modulus=7) % 0",
    # Ground division.
    "Poly(x + 1, x).quo_ground(0)",
    "Poly(x + 1, x).exquo_ground(0)",
    "Poly(x + 1, x, domain='QQ').exquo_ground(0)",
    "Poly(x + 1, x, modulus=5).exquo_ground(0)",
    "Poly(x, x).invert(Poly(0, x))",
    # Sparse polynomials and rational functions.
    *(
        f"(lambda R, t: {op})(*ring('t', {d}))"
        for d in ["ZZ", "QQ", "GF(7)"]
        for op in [
            "t // 0",
            "t % 0",
            "t / 0",
            "t // R.zero",
            "t % R.zero",
            "divmod(t, R.zero)",
            "t.div(R.zero)",
            "t.rem(R.zero)",
            "t.quo(R.zero)",
            "t.exquo(R.zero)",
            "t.prem(R.zero)",
        ]
    ),
    "divmod(ring('t', ZZ)[1], 0)",
    "field('t', QQ)[1] / 0",
    "field('t', ZZ)[1] / field('t', ZZ)[0].zero",
    "1 / field('t', QQ)[0].zero",
    "field('t', QQ)[0].zero ** -1",
    # Ground domains.
    *(
        f"{k}.{m}({k}({a}), {k}(0))"
        for k, args in [
            ("ZZ", ["3", "-3", "0"]),
            ("QQ", ["3, 2", "-3, 2", "0"]),
            ("GF(7)", ["3", "0"]),
            ("QQ_I", ["1"]),
            ("ZZ_I", ["1"]),
            ("RR", ["1"]),
            ("CC", ["1"]),
            ("ZZ[y]", ["1"]),
            ("QQ.frac_field(y)", ["1"]),
            ("QQ.algebraic_field(sqrt(2))", ["1"]),
        ]
        for a in args
        for m in ["div", "quo", "rem", "exquo"]
    ),
    "QQ(3, 2) / QQ(0)",
    "QQ(-3, 2) / 0",
    "QQ(0) / QQ(0)",
    "-3 / QQ(0)",
    "0 / QQ(0)",
    "QQ(0) ** -1",
    "QQ.pow(QQ(0), -1)",
    "QQ_I.pow(QQ_I(0), -1)",
    "GF(7)(3) / GF(7)(0)",
    "GF(7)(3) % GF(7)(0)",
    "GF(7)(3) % 0",
    "3 % GF(7)(0)",
    "GF(7)(0) ** -1",
    "QQ_I(1) % QQ_I(0)",
    "divmod(ZZ_I(1), ZZ_I(0))",
    "QQ.algebraic_field(sqrt(2))(1) / 0",
    "QQ.algebraic_field(sqrt(2))(1) / QQ.algebraic_field(sqrt(2))(0)",
    *(
        f"{k}.revert({k}(0))"
        for k in ["ZZ", "QQ", "GF(7)", "RR", "ZZ_I", "QQ_I", "ZZ[y]"]
    ),
]

# (`gcdex(..., domain='ZZ[y]')` is left out: it fails before dividing, as
# `DomainError`, and only the messages differ.)
CASES += [
    f"{f}(x**2 + 1, 0, x{o})"
    for f in POLY_FUNCS
    for o in POLY_OPTS
    if (f, o) != ("gcdex", ", domain='ZZ[y]'")
] + [f"Poly(x**2 + 1, x{o}).{f}(Poly(0, x{o}))" for f in POLY_FUNCS for o in POLY_OPTS]


def run(lib, src):
    x, y = lib.symbols("x y")
    ns = public(lib)
    ns.update(x=x, y=y)
    ns["ring"] = importlib.import_module(f"{lib.__name__}.polys.rings").ring
    ns["field"] = importlib.import_module(f"{lib.__name__}.polys.fields").field
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))
    return ("ok", str(r))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
