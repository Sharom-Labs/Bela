"""Radical rationalization must respect branches and conjugate zeros."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


KEPT = {
    "(z**Rational(-1,2))**(acos(4)**Rational(1,3))",
    "k/tan(n)**(x/2)",
    "x/tan(n)**(x/2)",
    "1/cos(n)**(x/2)",
    '1/Function("f")(x)**(x/2)',
    "1/z**(x/2)",
}


@pytest.mark.parametrize(
    "source",
    [
        "(z**Rational(-1,2))**(acos(4)**Rational(1,3))",
        "k/tan(n)**(x/2)",
        "x/tan(n)**(x/2)",
        "1/cos(n)**(x/2)",
        '1/Function("f")(x)**(x/2)',
        "1/z**(x/2)",
        "1/z**(x/4)",
        "1/z**(x/8)",
        "1/(sqrt(z)+sqrt(x))",
    ],
)
@pytest.mark.parametrize("symbolic", [False, True])
def test_radsimp_force_denesting(source, symbolic):
    def run(module):
        ns = public(module)
        ns.update(zip(("x", "z", "k"), module.symbols("x z k")))
        ns["n"] = module.Symbol("n", negative=True)
        return module.srepr(module.radsimp(eval(source, ns), symbolic=symbolic))

    if symbolic and source == "1/(sqrt(z)+sqrt(x))":
        x, z = sympy_bela.symbols("x z")
        value = sympy_bela.radsimp(1 / (sympy_bela.sqrt(z) + sympy_bela.sqrt(x)))
        assert value.subs({z: 9, x: 9}) == sympy_bela.Rational(1, 6)
        assert value.subs({z: 9, x: 4}) == sympy_bela.Rational(1, 5)
        return

    expected = run(sympy)
    if symbolic and source in KEPT:
        # SymPy multiplies by sqrt(b**x)/b**(x/2), which is -1 for some b
        # and x; a half-integer power stays as it is
        # (radsimp-rewrites-half-integer-powers-as-square-roots.md).
        ns = public(sympy_bela)
        ns.update(zip(("x", "z", "k"), sympy_bela.symbols("x z k")))
        ns["n"] = sympy_bela.Symbol("n", negative=True)
        assert run(sympy_bela) == sympy_bela.srepr(eval(source, ns)) != expected
    else:
        assert run(sympy_bela) == expected, (source, symbolic)
