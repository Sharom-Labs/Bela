"""`simplify(e, bela={"effort": "max"})`: the shortest form that all
simplifying functions find together."""

import time

import pytest
import sympy_bela.sympy as s
from hypothesis import assume, given, settings
from hypothesis import strategies as st

x, y = s.symbols("x y")
a, b = s.symbols("a b", positive=True)
n = s.Symbol("n", integer=True)
MAX = {"effort": "max"}


@pytest.mark.parametrize(
    "given, wanted",
    [
        # Partial fractions, and an identity that needs a longer form first.
        ((2 * x + 3) / (x**2 + 3 * x + 2), 1 / (x + 1) + 1 / (x + 2)),
        (s.sin(x) ** 4 - 2 * s.cos(x) ** 2 * s.sin(x) ** 2 + s.cos(x) ** 4, s.cos(2 * x) ** 2),
        # Parts, and a number that a root of degree 2 is enough for.
        (s.exp(y) * s.log((2 * x + 3) / (x**2 + 3 * x + 2)), s.exp(y) * s.log(1 / (x + 1) + 1 / (x + 2))),
        (s.cbrt(34 * s.sqrt(7) + 90), 3 + s.sqrt(7)),
        # The equality search.
        (3 * s.sin(a) - 4 * s.sin(a) ** 3, s.sin(3 * a)),
        # Only for some values.
        (s.sqrt(x**2), s.sqrt(x**2)),
        (s.log(x) + s.log(y), s.log(x) + s.log(y)),
        # A sum that was evaluated stays so, though it is shorter to write.
        (s.Sum(n, (n, 1, 4)), 10),
    ],
)
def test_what_is_found(given, wanted):
    assert s.simplify(given, bela=MAX) == wanted
    assert s.simplify(given, bela={"full_simplify": True}) == wanted
    assert s.simplify(s.Matrix([[given, x]]), bela=MAX) == s.Matrix([[wanted, x]])


def test_the_measure_in_use_decides():
    e = (2 * x + 3) / (x**2 + 3 * x + 2)

    def additions(e):
        return sum(len(p.args) - 1 for p in s.preorder_traversal(e) if p.is_Add)

    assert additions(s.simplify(e, measure=additions, bela=MAX)) <= additions(s.simplify(e, measure=additions))


def test_the_options():
    for value in ("full", 1, None):
        with pytest.raises(ValueError, match='effort.*"max"'):
            s.simplify(x, bela={"effort": value})
    with pytest.raises(ValueError, match="dialect options"):
        s.simplify(x, ratio=2, bela=MAX)
    with pytest.raises(ValueError, match="require full_simplify"):
        s.simplify(x, bela={"effort": "max", "max_nodes": 0})
    # A budget of 0 leaves the ordinary result.
    e = (2 * x + 3) / (x**2 + 3 * x + 2)
    assert s.simplify(e, bela={"full_simplify": True, "max_nodes": 0}) == s.simplify(e)


def test_it_does_not_change_later_calls():
    # Steps that ran out of work must not be remembered as ordinary results.
    def source(z):
        return s.sin(z) ** 4 - 2 * s.cos(z) ** 2 * s.sin(z) ** 2 + s.cos(z) ** 4 + (z + 1) ** 3 / (z**2 - 1)

    u, v = s.symbols("u v")
    s.simplify(source(u), bela=MAX)
    assert s.simplify(source(u)).subs(u, v) == s.simplify(source(v))


forms = st.recursive(
    st.one_of(st.sampled_from([x, y, s.sqrt(2), s.exp(x), s.sin(x), s.cos(x), s.log(a)]), st.integers(-3, 3).map(s.Integer)),
    lambda e: st.one_of(
        st.builds(lambda p, q: p + q, e, e),
        st.builds(lambda p, q: s.expand(p * q), e, e),
        st.builds(lambda p, k: p**k, e, st.sampled_from([2, -1, s.Rational(1, 2)])),
    ),
    max_leaves=6,
)


@settings(max_examples=40, deadline=None)
@given(e=forms)
def test_never_longer_and_the_same_value(e):
    assume(not e.has(s.zoo, s.nan))
    plain, shortest = s.simplify(e), s.simplify(e, bela=MAX)
    assert s.count_ops(shortest) <= s.count_ops(plain)
    for point in ({x: s.Rational(3, 7), y: s.Rational(-5, 3)}, {x: -2 + s.I, y: s.Rational(1, 9)}):
        point[a] = s.Rational(4, 9)
        before = e.subs(point).evalf(30)
        if before.is_finite:
            assert abs((shortest.subs(point) - before).evalf(30)) <= abs(before) * 1e-20 + 1e-20, e


def test_a_product_of_zeros_can_be_empty():
    a, b, t = s.symbols("a b t")
    zero = s.sin(t) ** 2 + s.cos(t) ** 2 - 1
    for effort in ({}, {"bela": MAX}):
        for factor in (zero, s.S.Zero):
            result = s.simplify(s.Product(factor, (t, a, b)), **effort)
            assert result == 0 ** (b - a + 1)
    assert s.simplify(s.Product(2 + zero, (t, a, b)), bela=MAX) == 2 ** (b - a + 1)


@pytest.mark.parametrize(
    "e",
    [s.exp(s.Rational(125, 8)), s.exp(100), s.cosh(x + 155), s.cos(77 * x + 155), x * s.exp(-s.Rational(125, 8))],
)
def test_large_numbers_in_functions(e):
    # No step may write these as polynomials of degree 155 in functions of x.
    start = time.process_time()
    assert s.simplify(e, bela=MAX) == s.simplify(e)
    assert time.process_time() - start < 5
