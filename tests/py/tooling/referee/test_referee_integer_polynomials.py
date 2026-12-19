"""Orthogonal-polynomial witnesses hold only at admissible integer degrees; the
referee never certifies an analytic continuation as the polynomial."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import time

import pytest
import sympy as S

pytest.importorskip("flint")
from just.fuzzing._fuzz_self_check_math import Checker
from just.referee._referee import Evaluator, Uncertified, acb, arb, precision

n, x = S.symbols("degree x")
NAMES = ("legendre", "chebyshevt", "chebyshevu")
THIRD = S.Rational(1, 3)
HELD = {
    "legendre": lambda degree: S.legendre(degree, x, evaluate=False),
    "chebyshevt": lambda degree: S.chebyshevt(degree, x, evaluate=False),
    "chebyshevu": lambda degree: S.chebyshevu(degree, x, evaluate=False),
    "laguerre": lambda degree: S.laguerre(degree, x, evaluate=False),
    "assoc_laguerre": lambda degree: S.assoc_laguerre(degree, THIRD, x, evaluate=False),
    "gegenbauer": lambda degree: S.gegenbauer(degree, THIRD, x, evaluate=False),
    "jacobi": lambda degree: S.jacobi(degree, THIRD, 2 * THIRD, x, evaluate=False),
}


def held(name, degree):
    return HELD[name](degree)


@pytest.mark.parametrize(
    "name,degree,match",
    [
        *(
            (name, degree, "integer")
            for name in NAMES
            for degree in (S.S.Half, 1 + S.I)
        ),
        # Some SymPy constructors truncate a fractional index to zero; that is
        # not the polynomial's definition, so it is not an oracle either.
        *(
            (name, degree, None)
            for name in ("assoc_laguerre", "gegenbauer")
            for degree in (S.S.Half, -S.S.Half, 1 + S.I)
        ),
        # Degrees SymPy itself rejects (ValueError) have no finite continuation.
        ("laguerre", S.S.Half, None),
        ("laguerre", 1 + S.I, None),
        ("jacobi", -S.S.One, None),
    ],
)
def test_noninteger_degree_is_not_certified_as_a_polynomial(name, degree, match):
    if name == "laguerre":
        with pytest.raises(ValueError):
            S.laguerre(degree, x)
    elif name == "jacobi":
        with pytest.raises(ValueError):
            S.jacobi(degree, THIRD, 2 * THIRD, x)
    with precision(384):
        value = Evaluator({})(degree)
        with pytest.raises(Uncertified, match=match):
            Evaluator({n: value, x: acb(arb(1) / 4)})(held(name, n))


@pytest.mark.parametrize("name", NAMES)
def test_fractional_degree_cannot_generate_a_false_wrong_answer_finding(name):
    with precision(384):
        out = Checker(time.monotonic() + 4, 0).value(S.S.Zero, held(name, S.S.Half))
    assert out["status"] == "unknown", out


@pytest.mark.parametrize(
    "name,degree,expected",
    [
        ("legendre", 2, S.Rational(-13, 32)),
        ("legendre", -3, S.Rational(-13, 32)),
        ("chebyshevt", 2, S.Rational(-7, 8)),
        ("chebyshevt", -2, S.Rational(-7, 8)),
        ("chebyshevu", 2, S.Rational(-3, 4)),
        ("chebyshevu", -4, S.Rational(3, 4)),
        ("chebyshevu", -1, S.S.Zero),
        ("laguerre", 2, S.Rational(17, 32)),
        ("jacobi", 1, S.Rational(5, 24)),
        ("assoc_laguerre", 2, S.Rational(289, 288)),
        ("gegenbauer", 2, S.Rational(-5, 18)),
    ],
)
def test_integer_polynomials_include_their_exact_negative_index_identities(
    name, degree, expected
):
    # P_-3=P_2=(3x²-1)/2; T_-2=T_2=2x²-1; U_-4=-U_2=1-4x²; U_-1=0;
    # L_2(t)=1-2t+t²/2; P_1^(a,b)(t)=((a-b)+(a+b+2)t)/2;
    # L_2^a(t)=t²/2-(a+2)t+(a+1)(a+2)/2; C_2^a(t)=2a(a+1)t²-a.
    # All at x=1/4, a=1/3, b=2/3.
    with precision(384):
        actual = Evaluator({n: acb(degree), x: acb(arb(1) / 4)})(held(name, n))
        target = Evaluator({})(expected)
        assert actual.is_finite() and (actual - target).contains(0)
        assert actual.real.rad() < arb(2) ** -300
        if expected:
            # A wrong answer of zero is still separated.
            assert not actual.contains(0)


@pytest.mark.parametrize("name", NAMES)
def test_admissible_degree_still_accepts_right_and_rejects_wrong_polynomials(name):
    expected = {
        "legendre": (3 * x**2 - 1) / 2,
        "chebyshevt": 2 * x**2 - 1,
        "chebyshevu": 4 * x**2 - 1,
    }[name]
    with precision(384):
        good = Checker(time.monotonic() + 4, 0).value(
            expected, held(name, S.Integer(2))
        )
        bad = Checker(time.monotonic() + 4, 0).value(S.S.Zero, held(name, S.Integer(2)))
    assert good["status"] == "passed", good
    assert bad["status"] == "wrong", bad
