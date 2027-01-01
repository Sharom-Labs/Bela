"""`Q.nonzero` of products with factors that aren't real."""

from sympy_bela.sympy import I, Ne, Q, Symbol, ask, log, oo, sqrt, symbols

x, y = symbols("x y")


def test_factors_that_are_not_real():
    # I*I is -1, and I*1 isn't real.
    assert ask(Q.nonzero(I * x), Q.complex(x)) is None
    assert ask(Q.nonzero(I * x), Q.imaginary(x)) is True
    assert ask(Q.nonzero(I * x), Q.positive(x)) is False
    assert ask(Q.nonzero(I * sqrt(x)), Q.negative(x)) is True


def test_zero_and_infinite_products():
    assert ask(Q.nonzero(x * y), Q.zero(x) & Q.real(y)) is False
    assert ask(Q.nonzero(oo * x), Q.positive(x)) is False


def test_reciprocal_of_a_logarithm_that_may_be_infinite():
    k = Symbol("k", integer=True, nonnegative=True)
    # log(0) is zoo, and 1/zoo is 0.
    assert (1 / log(-2 * k)).is_zero is None
    assert Ne(1 / log(-2 * k), 0) not in (True, False)
