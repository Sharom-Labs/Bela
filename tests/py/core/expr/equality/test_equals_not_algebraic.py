"""equals of a number with integer-based surds and a non-algebraic part.

After the surd self-consistency proof, SymPy tries ``minimal_polynomial``;
its ``NotAlgebraic`` leaves equals undecided (None). Matrix elimination
then treats the pivot as possibly nonzero (fuzz 1077:6410, 1163:2692,
1280:5581).
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "(sqrt(2) + polygamma(0, I)).equals(0)",
    "(sqrt(2) + pi).equals(0)",
    "(sqrt(3) - 2**Rational(1, 3)*E).equals(0)",
    "(2**pi - sqrt(2)).equals(0)",
    "(sqrt(2) + sqrt(3) - sqrt(5 + 2*sqrt(6))).equals(0)",
    "(sqrt(2)*exp(1) - sqrt(2)*E).equals(0)",
    "Matrix(2, 2, [1, I, 1, (-1)**E]).rref()",
    "Matrix(2, 2, [1, E - Float('1.0', 30), (-1)**Rational(1, 3), 1]).inv()",
    "Matrix(3, 3, [0, 0, x, digamma(I), 1, -1, sqrt(2), -1, -1 + zoo]).rref()",
    "Matrix(2, 2, [sqrt(2), pi, 1, 1]).rref()",
    "Matrix(2, 2, [sqrt(2) + pi, 1, 1, 1]).inv()",
    "Matrix(2, 2, [1, (-1)**E, I, 1]).det()",
]


def run(module, source):
    ns = public(module)
    ns["x"] = module.Symbol("x")
    try:
        value = eval(source, ns)
        if isinstance(value, tuple):
            return "ok", [
                module.srepr(v) if isinstance(v, module.Basic) else repr(v)
                for v in value
            ]
        if isinstance(value, module.Basic) or hasattr(value, "shape"):
            return "ok", module.srepr(value)
        return "ok", repr(value)
    except Exception as error:  # noqa: BLE001 - compare the error
        return "err", type(error).__name__


@pytest.mark.parametrize("source", CASES)
def test_equals_not_algebraic(source, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_equals_not_algebraic", source),
        lambda: run(sympy, source),
    )
    assert run(sympy_bela, source) == expected, source


@pytest.mark.parametrize(
    "lhs, rhs, real_sign",
    [
        ("-I + (-1)**E", "0", -1),
        ("1 - (-1)**Rational(1, 3)*E + Float(1.0)*(-1)**Rational(1, 3)", "0", 1),
        ("(-1)**E", "I", -1),
    ],
)
def test_equals_with_closed_complex_counterexample(lhs, rhs, real_sign):
    M = sympy_bela
    ns = public(M)
    a, b = M.sympify(eval(lhs, ns)), M.sympify(eval(rhs, ns))
    # Both sides are defined with no bindings. On the principal branch the
    # real difference is cos(pi*E)<0 in the first and last cases, and
    # (3-E)/2>0 in the middle case, since 5/2 < E < 3.
    assert M.Rational(5, 2) < M.E < 3
    assert a.is_finite is True and b.is_finite is True
    assert real_sign * M.re((a - b).evalf(25)) > 0
    assert a.equals(b) is False
