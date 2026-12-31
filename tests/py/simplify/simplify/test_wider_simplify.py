"""The steps that `simplify` tries for the user after SymPy's: factoring,
rationalizing and denesting numbers, and recognizing zero."""

import pytest
import sympy_bela.sympy as s
from hypothesis import assume, given, settings
from hypothesis import strategies as st
from sympy_bela import simplify_many
from sympy_bela._sympy_bela.simplify import _plain_simplify

x, y = s.symbols("x y")
a, b = s.symbols("a b", positive=True)
SURDS = s.sqrt(5 + 2 * s.sqrt(6))


@pytest.mark.parametrize(
    "given, wanted",
    [
        (SURDS, s.sqrt(2) + s.sqrt(3)),
        (1 / (s.sqrt(2) + s.sqrt(3)), s.sqrt(3) - s.sqrt(2)),
        (s.sin(x) * s.sin(SURDS), s.sin(x) * s.sin(s.sqrt(2) + s.sqrt(3))),
        (s.expand((x + 1) ** 4), (x + 1) ** 4),
        (s.sqrt(a**2 + 2 * a * b + b**2), a + b),
        (s.sqrt(x**2 + 2 * x * y + y**2), s.sqrt((x + y) ** 2)),
        (s.sin(x) + s.exp(-(x**2) + 2 * x - 1), s.sin(x) + s.exp(-((x - 1) ** 2))),
        (s.exp(2 * x) / (s.exp(4 * x) + 2 * s.exp(2 * x) + 1), 1 / (4 * s.cosh(x) ** 2)),
    ],
)  # fmt: skip
def test_what_is_found(given, wanted):
    assert s.simplify(given) == wanted
    assert given.simplify() == wanted
    assert s.simplify(s.Matrix([[given, x]])) == s.Matrix([[wanted, x]])
    assert simplify_many([given]) == [wanted]


@pytest.mark.parametrize(
    "e",
    [
        # Multiplying by sqrt(x) - 1 would lose the value at 1.
        1 / (s.sqrt(x) + 1),
        s.sqrt(x**2),
        # Factored, these are longer.
        x**4 - y**4,
        x**5 - 1,
        # Too large when written out, and not exact.
        (x + 1) ** 1000 + x,
        1.5 * x**2 + 3.0 * x + 1.5,
    ],
)
def test_what_stays(e):
    assert s.simplify(e) == _plain_simplify(e)


def test_the_measure_in_use_decides():
    square = x**2 + 2 * x + 1
    assert s.simplify(square) == (x + 1) ** 2
    powers = s.simplify(square, measure=lambda e: -s.count_ops(e))
    assert s.count_ops(powers) >= s.count_ops(square)
    # A measure without a preference changes nothing.
    assert s.simplify(square, measure=lambda e: 1) == square


def test_the_matrix_algorithms_keep_their_simplification():
    m = s.Matrix([[x**2 + 2 * x + 1, 0], [0, SURDS]])
    assert m.rref(simplify=True)[0] == s.eye(2)


sums = st.recursive(
    st.one_of(st.sampled_from([x, y, s.sqrt(2), s.sqrt(3), s.exp(x)]), st.integers(-3, 3).map(s.Integer)),
    lambda e: st.one_of(
        st.builds(lambda p, q: p + q, e, e),
        st.builds(lambda p, q: s.expand(p * q), e, e),
        st.builds(lambda p, n: p**n, e, st.sampled_from([2, -1, s.Rational(1, 2)])),
    ),
    max_leaves=8,
)


@settings(max_examples=150, deadline=None)
@given(e=sums)
def test_never_longer_and_the_same_value(e):
    assume(not e.has(s.zoo, s.nan))
    plain, wide = _plain_simplify(e), s.simplify(e)
    assert s.count_ops(wide) < s.count_ops(plain) or wide == plain
    for point in ({x: s.Rational(3, 7), y: s.Rational(-5, 3)}, {x: -2 + s.I, y: s.Rational(1, 9)}):
        before = plain.subs(point).evalf(30)
        if before.is_finite:
            assert abs((wide.subs(point) - plain.subs(point)).evalf(30)) <= abs(before) * 1e-20 + 1e-20, e


@pytest.mark.parametrize(
    "e",
    [
        a * (a + 1) - a**2 * b - a * b,
        (45 * x**2 - 80 * x + 41) * -(5**-1) * (2 * x - 1) ** s.Rational(-5, 2),
        s.Sum(x, (x, a, b)).doit() / 3,
        (s.exp(x) - 1) ** 2 * s.exp(-2 * x) / x**2,
    ],
)
def test_a_second_call_changes_nothing(e):
    once = s.simplify(e)
    assert s.simplify(once) == once
