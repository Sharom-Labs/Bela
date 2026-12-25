"""A fact claimed for an expression holds for every value its symbols allow."""

import pytest
from sympy import (
    AccumBounds, I, Rational, S, Symbol, asinh, beta, binomial, coth, csch, exp, factorial,
    gamma, nan, oo, pi, polygamma, re, rf, sech, sign, sinh, sqrt, tanh, zeta, zoo,
)

HALF = Rational(1, 2)
VALUES = {
    Symbol("w", infinite=True, extended_real=True): (oo, -oo),
    Symbol("u", infinite=True): (oo, -oo, I * oo),
    Symbol("a", extended_real=True): (oo, -oo, S(0), -HALF, S(2)),
    Symbol("n", integer=True): (S(-2), S(-1), S(0), S(1), S(3)),
    Symbol("q", rational=True): (S(0), HALF, -HALF, S(-1), S(2)),
    Symbol("g", negative=True): (S(-1), -HALF, -pi),
    Symbol("v", noninteger=True): (HALF, -HALF, sqrt(2)),
    Symbol("z", imaginary=True): (I, -2 * I, I * pi / 2),
}
UNARY = (
    lambda s: -2 * s, lambda s: s / 3, lambda s: s + 2, lambda s: I * s, lambda s: s**2,
    lambda s: (-1) ** (s / 2), lambda s: (-3) ** (3 * s / 2), exp, sinh, tanh, sech, coth,
    csch, asinh, re, sign, gamma, factorial, lambda s: polygamma(0, s), lambda s: polygamma(1, s),
    lambda s: rf(HALF, s), lambda s: rf(s, 2), lambda s: beta(s, 1 - s), lambda s: zeta(2, s),
    lambda s: binomial(s, 1 - s), lambda s: binomial(HALF, s), lambda s: binomial(s, 3),
    lambda s: sign(s) ** 2,
)
FACTS = (
    "real", "extended_real", "positive", "negative", "extended_positive", "extended_negative",
    "zero", "integer", "even", "odd", "imaginary", "finite", "infinite", "complex",
)


@pytest.mark.parametrize("symbol", VALUES, ids=str)
def test_claims_survive_substitution(symbol):
    for index, build in enumerate(UNARY):
        expression = build(symbol)
        claims = {fact: getattr(expression, f"is_{fact}") for fact in FACTS}
        for point in VALUES[symbol]:
            value = expression.subs(symbol, point)
            if value.has(nan, zoo, AccumBounds):
                continue
            for fact, claim in claims.items():
                known = getattr(value, f"is_{fact}")
                assert None in (claim, known) or claim == known, (index, expression, point, fact)
