"""The polynomial of a `CRootOf` isn't expanded: its symbol stands for nothing
outside of it."""

import pytest
from sympy_bela.sympy import (
    Abs,
    CRootOf,
    I,
    conjugate,
    expand_complex,
    im,
    re,
    solve,
    sqrt,
    symbols,
)

x = symbols("x")
f = x**5 - 8 * x**3 - x**2 + 14 * x - 1


@pytest.mark.parametrize("index", range(5))
def test_parts_of_a_sum(index):
    root = CRootOf(f, index)
    value = complex(root.n())
    for given, wanted in [
        (expand_complex(root + I), value + 1j),
        (conjugate(sqrt(root) + root), (value**0.5 + value).conjugate()),
        (Abs(sqrt(root) + root**2), abs(value**0.5 + value**2)),
        (re(sqrt(root) + root), (value**0.5 + value).real),
        (im(root**2 + I), (value**2).imag + 1),
    ]:
        assert abs(complex(given.n()) - wanted) < 1e-9


@pytest.mark.parametrize(
    "equation, indices",
    [
        (sqrt(x) + x**2 + 1 / sqrt(x) - 4, {0, 1, 3, 4}),
        (2 / sqrt(x) - 1 / sqrt(x**2 + 1) - 1, {0, 4, 5}),
    ],
)
def test_radical_equations(equation, indices):
    found = solve(equation, x)
    assert {root.index for root in found} == indices
    assert all(abs(equation.subs(x, root).n()) < 1e-12 for root in found)
