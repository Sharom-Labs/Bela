"""Operations on expressions with many shared parts take one step for each
distinct part. Written out, the ones here have far more terms than memory."""

import pytest

import sympy_bela.sympy as s
from sympy_bela.sympy.core.sorting import default_sort_key, ordered

x, y, z = s.symbols("x y z")
DEEP = 60


def nested(depth, start=x, step=lambda e: s.sin(e) * s.cos(e + y)):
    e = start
    for _ in range(depth):
        e = step(e)
    return e


def tower(depth, start=x):
    """`start` after `depth` steps `f(e, e + 1)` of an undefined function."""
    f = s.Function("f")
    return nested(depth, start, lambda e: f(e, e + 1))


def small_and_deep(operation, expected):
    """`operation(nested(n)) == expected(n)` for a small and a large `n`."""
    for depth in (3, DEEP):
        assert operation(nested(depth)) == expected(depth)


def test_default_sort_key_orders_like_the_small_key():
    for depth in (3, DEEP):
        a, b = nested(depth), nested(depth, z)
        assert default_sort_key(a) == default_sort_key(nested(depth))
        assert default_sort_key(a) < default_sort_key(b)
        assert sorted([b, a], key=default_sort_key) == [a, b]


def test_ordered():
    for depth in (3, DEEP):
        a, b = nested(depth), nested(depth, z)
        assert list(ordered([b, x, a, b])) == [x, a, b, b]
        assert list(ordered([b, a], [lambda e: 0])) == [a, b]


def test_doit():
    lazy = s.Integral(1, (z, 0, x))
    for depth in (3, DEEP):
        assert nested(depth, lazy).doit() == nested(depth)
        assert nested(depth, lazy).doit(integrals=False) == nested(depth, lazy)


def test_refine():
    small_and_deep(
        lambda e: s.refine(e.subs(x, s.Abs(x)), s.Q.positive(x)), nested
    )


def test_poly_and_has_free():
    for depth in (3, DEEP):
        e = nested(depth)
        assert s.Poly(e * z + 1, z).all_coeffs() == [e, 1]
        assert e.has_free(x)
        assert not e.has_free(z)


def test_linsolve_and_series():
    for depth in (3, DEEP):
        e = nested(depth)
        assert s.linsolve([z - e], z) == s.FiniteSet((e,))
        assert s.series(e * s.exp(z), z, 0, 2).removeO() == e + e * z


def test_nsimplify():
    small_and_deep(s.nsimplify, nested)


def test_limit():
    small_and_deep(lambda e: s.limit(e * s.sin(z) / z, z, 0), nested)


def test_inverse():
    for depth in (3, DEEP):
        e = tower(depth)
        assert s.Matrix([[1, e], [0, 1]]).inv() == s.Matrix([[1, -e], [0, 1]])


def test_replace_calls_a_function_for_every_occurrence():
    seen = []
    nested(3).replace(lambda e: e == x, lambda e: seen.append(e) or e)
    assert len(seen) == 8


@pytest.mark.parametrize("depth", [3, 12])
def test_generators_keep_their_order(depth):
    """Long names compare as if they were written out."""
    gens = [tower(depth, v) * w for v in (x, y) for w in (y, z)] + [tower(depth, z)]
    got = s.poly(sum(gens)).gens
    assert set(got) >= {tower(depth, v) for v in (x, y, z)}
    towers = [g for g in got if g.is_Function]
    assert towers == sorted(towers, key=str)
