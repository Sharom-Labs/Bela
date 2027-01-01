"""Terms that have no value at the point of an expansion."""

from sympy_bela.sympy import E, Min, Symbol, acsc, log, oo


def test_min_beside_a_logarithm_at_infinity():
    x = Symbol("x", positive=True)
    y = Symbol("y", positive=True)
    p = Symbol("p", positive=True)
    # Min(1/t, c) has no value at t = 0, which raised a ValueError.
    assert (Min(x, acsc(E)) / p - log(y)).series(x, oo, 4) == acsc(E) / p - log(y)
