"""The conversions moved into the engine (``bela_holonomic::convert``):
``expr_to_holonomic``, ``from_hyper`` and ``from_meijerg`` on each of their
paths (polynomial, rational, algebraic with a Float exponent, the table,
Meijer G rewriting with ``I`` and ``exp_polar`` arguments, singular
initial conditions, the closure operations, other symbols in the domain),
live bela against SymPy (printed forms and exceptions)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "expr_to_holonomic(x**3 - 2*x + 5)",
    "expr_to_holonomic(x**3 - 2*x, x0=1)",
    "expr_to_holonomic((x**2 + 1)/(x - 3))",
    "expr_to_holonomic((x**2 + 1)/(x - 3), x0=3)",
    "expr_to_holonomic((x**2 + 1)**0.5)",
    "expr_to_holonomic((1 - x)**Rational(2, 3))",
    "expr_to_holonomic(x**Rational(5, 2), lenics=1)",
    "expr_to_holonomic(sqrt(x), lenics=2)",
    "expr_to_holonomic(y**2, x)",
    "expr_to_holonomic(y*exp(z*x), x)",
    "expr_to_holonomic(1.5*sin(x))",
    "expr_to_holonomic(Shi(x), x0=1)",
    "expr_to_holonomic(erfi(2*x))",
    "expr_to_holonomic(bessely(0, x), x0=1)",
    "expr_to_holonomic(besselk(0, x), x0=1)",
    "expr_to_holonomic(airyai(x))",
    "expr_to_holonomic(Ei(x), x0=1)",
    "expr_to_holonomic(asin(x))",
    "expr_to_holonomic(atan(x)*x)",
    "expr_to_holonomic(log(1 + x)**2)",
    "expr_to_holonomic(exp(x)*cos(x), initcond=False)",
    "expr_to_holonomic(cos(x), y0=[1, 0])",
    "expr_to_holonomic(cos(x), x0=2, y0=[1, 0])",
    "expr_to_holonomic(x*y)",
    "expr_to_holonomic(gamma(x))",
    "expr_to_holonomic(Abs(x))",
    "from_hyper(hyper([1], [2], x))",
    "from_hyper(hyper([1, 1], [2], -x), x0=0)",
    "from_hyper(hyper([1, 1], [2], -x), evalf=True)",
    "from_hyper(hyper([], [S(3)/2], -x**2/4))",
    "from_meijerg(meijerg(([], []), ([0], []), -x))",
    "from_meijerg(meijerg(([1], []), ([1], [0]), x))",
    "from_meijerg(meijerg(([], []), ([S(1)/2], [0]), x**2/4), initcond=False)",
    "from_meijerg(meijerg(([], []), ([0], [S(1)/2]), x**2/4), evalf=True)",
    "from_meijerg(meijerg(([2], []), ([1], []), x), x0=1)",
    "from_hyper(sin(x))",
]


def run(M, src):
    ns = public(M)
    ns.update(public(importlib.import_module(M.__name__ + ".holonomic")))
    x, y, z, a = ns["symbols"]("x y z a")
    ns.update(x=x, y=y, z=z, a=a)
    try:
        return str(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
