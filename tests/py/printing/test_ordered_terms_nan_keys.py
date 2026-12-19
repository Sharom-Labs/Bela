"""``as_ordered_terms`` sorts with CPython's ``list.sort`` comparisons.

A term whose numeric value is NaN (``beta(zeta(5/6, 100), 0)``) has a
sort key that is neither smaller nor larger than the others, so the
printed order depends on which comparisons the sort makes.
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "assoc_legendre(I, 1, 18446744073709551617) + beta(zeta(Rational(5, 6), 100), 0) + I*pi/2",
    "beta(zeta(Rational(5, 6), 100), 0) + I*pi/2",
    "beta(zeta(Rational(5, 6), 100), 0) + I*pi/2 + sqrt(2) + 3*I",
    "x + beta(zeta(Rational(5, 6), 100), 0) + I*pi/2 + sqrt(2)",
    "(-1)**E*sqrt(1 + (-1)**E) + ff(E, oo) + sqrt(1 + (-1)**E)",
    "ff(E, oo) + sqrt(2) + pi + 1",
]


def test_order_term_keeps_a_constant_of_unknown_size():
    # SymPy drops beta(...): no constant is O(x**2).
    x = sympy_bela.Symbol("x")
    constant = sympy_bela.beta(sympy_bela.zeta(sympy_bela.Rational(5, 6), 100), 0)
    assert constant in (constant + 2 + x + sympy_bela.O(x**2)).args


@pytest.mark.parametrize("source", CASES)
def test_printed_order_with_nan_valued_terms(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        e = eval(source, ns)
        return (
            module.srepr(e),
            str(e),
            [str(t) for t in e.as_ordered_terms()],
        )

    expected = sympy_reference.expected_value(
        ("test_printed_order_with_nan_valued_terms", source), lambda: run(sympy)
    )
    got = run(sympy_bela)
    assert list(got) == [expected[0], expected[1], list(expected[2])]
