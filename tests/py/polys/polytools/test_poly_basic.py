"""``Poly`` and ``PurePoly`` are ``Basic`` objects, as in SymPy: their
``args``, ``func``, equality and hash, substitution, derivatives, and their
place in containers (``Tuple``, ``Matrix``, ``Derivative``) and printers.
Each case runs in both libraries and must give the same printed result
(or the same error kind)."""

import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    # Basic attributes
    "isinstance(Poly(x**2 + x), Basic)",
    "isinstance(Poly(x**2 + x), Expr)",
    "Poly(x**2 + x).args",
    "Poly(x*y + 1, x).args",
    "Poly(x*y + 1, x).func(*Poly(x*y + 1, x).args)",
    "Poly(x, domain=QQ).func(*Poly(x, domain=QQ).args).domain",
    "PurePoly(x**2 + 1).args",
    "Poly(x**2 + x).is_commutative",
    "Poly(x**2 + x).atoms()",
    "Poly(x*y + 1, x).atoms(Symbol)",
    "Poly(x**2 + x).has(x)",
    "Poly(x**2 + x).has(y)",
    "Poly(x*y, x).free_symbols",
    "Poly(x, x, y).free_symbols",
    "PurePoly(x**2 + y, x).free_symbols",
    "sympify(Poly(x)) == Poly(x)",
    "Poly(x) == Poly(x, domain=QQ)",
    "hash(Poly(x**2 + 1)) == hash(Poly(x**2 + 1))",
    "Poly(x**2 + x) == Poly(x**2 + x)",
    # substitution
    "Poly(x**2 + x).subs(x, y)",
    "Poly(x**2 + x).subs(x, 2)",
    "Poly(x**2 + x).subs(y, 2)",
    "Poly(x**2 + x).subs({x: y})",
    "Poly(x*y + 1, x).subs(x, y)",
    "Poly(x*y + x, x, y).subs(x, 3)",
    "Poly(x**2 + x).xreplace({x: y})",
    "Tuple(Poly(x**2 + x)).subs(x, y)",
    # derivatives
    "Derivative(Poly(x**2 + x), x)",
    "Derivative(Poly(x**2 + x), y).doit()",
    "Derivative(Poly(x*y**2, x, y), y).doit()",
    # containers and printing
    "Tuple(Poly(x), 1)",
    "Tuple(Poly(x, domain=QQ))[0].domain",
    "Tuple(Poly(x*y, x, domain=QQ[y]))[0].domain",
    "Tuple(PurePoly(x**2 + 1))",
    "srepr(Tuple(Poly(x)))",
    "srepr(Poly(x*y + 1, x))",
    "latex(Tuple(Poly(x)))",
    "latex(Tuple(Poly(x*y + 1, x)))",
    "latex(Tuple(Poly(x/2 + 1, x)))",
    "latex(Tuple(Poly(-x**2 + 3, x, domain=GF(7))))",
    "pretty(Tuple(Poly(x*y/2 + 1, x)))",
    "str(Tuple(Poly(x*y/2 + 1, x)))",
    # arithmetic with expressions
    "x + Poly(x**2 + x)",
    "Poly(x**2 + x) + x",
    "2*Poly(x**2 + x)",
    "Poly(x) * Matrix([[1, 2]])",
    "Matrix([[1, 2]]) * Poly(x)",
    "Matrix([[Poly(x + 1), 1]])",
    "Poly(x - 1) * Matrix([[Poly(x + 1), Poly(x + 1)]])",
    "Matrix([[Poly(x + 1), Poly(x + 1)]]) * Poly(x - 1)",
]


def run(module, source):
    ns = public(module)
    ns.update(x=module.Symbol("x"), y=module.Symbol("y"))
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            value = eval(source, ns)
        if isinstance(value, set):
            return "ok", sorted(str(v) for v in value)
        return "ok", str(value), type(value).__name__
    except Exception as error:  # noqa: BLE001 - compare the error
        return "err", type(error).__name__


@pytest.mark.parametrize("source", CASES)
def test_poly_basic(source, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_poly_basic", source), lambda: run(sympy, source)
    )
    assert run(sympy_bela, source) == expected, source


def test_companion_matrix(sympy_reference):
    source = "CompanionMatrix(Poly(x**3 + y*x + 2, x))"
    cases = [
        source,
        f"{source}.shape",
        f"{source}.as_explicit()",
        f"{source}[0, 2]",
        f"{source}.args[0]",
        "CompanionMatrix(Poly(2*x + 1, x))",
        "CompanionMatrix(Poly(x*y, x, y))",
        "CompanionMatrix(Poly(1, x))",
        "CompanionMatrix(x)",
    ]
    for case in cases:
        expected = sympy_reference.expected_value(
            ("test_companion_matrix", case), lambda case=case: run(sympy, case)
        )
        assert run(sympy_bela, case) == expected, case
