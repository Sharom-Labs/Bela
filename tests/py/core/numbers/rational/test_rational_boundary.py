"""Inline rational construction must preserve exact normalization and protocols."""

import itertools
from fractions import Fraction

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from reference_outcome import expected_outcome

VALUES = [
    0,
    1,
    -1,
    2,
    -2,
    6,
    -6,
    -(2**63),
    -(2**63) + 1,
    2**63 - 1,
    2**63,
    2**64,
    -(2**128),
    2**256 + 1,
]


@pytest.mark.parametrize("p,q", list(itertools.product(VALUES, repeat=2)))
def test_exact_integer_pair(p, q):
    actual = sympy_bela.Rational(p, q)
    expected = sympy.Rational(p, q)
    assert str(actual) == str(expected)
    if q:
        value = Fraction(p, q)
        assert actual.p == value.numerator
        assert actual.q == value.denominator
        assert actual == sympy_bela.Rational(str(value))
        assert type(actual).__name__ == type(expected).__name__
    else:
        assert actual is (sympy_bela.nan if p == 0 else sympy_bela.zoo)


@pytest.mark.parametrize("p", VALUES)
@pytest.mark.parametrize("kwargs", [{}, {"q": None}, {"gcd": None}])
def test_single_integer_and_keyword_arguments(p, kwargs):
    assert str(sympy_bela.Rational(p, **kwargs)) == str(sympy.Rational(p, **kwargs))


@pytest.mark.parametrize(
    "p,q",
    [
        (True, 3),
        (2, False),
        (2.5, 3),
        ("2/3", 5),
        (2, "3/5"),
        (Fraction(2, 3), Fraction(4, 5)),
    ],
)
def test_non_integer_inputs(p, q):
    assert str(sympy_bela.Rational(p, q)) == str(sympy.Rational(p, q))


def test_integer_subclass_uses_general_protocol():
    class CustomInt(int):
        pass

    for p, q in [(CustomInt(2), 3), (2, CustomInt(3))]:
        assert str(sympy_bela.Rational(p, q)) == str(sympy.Rational(p, q))


# The deprecated Rational(p, q, gcd=g) (unreduced Rationals), arithmetic on
# them, and Rational.from_coprime_ints.
RATIONAL_GCD = [
    "Rational(4, 2, gcd=1)",
    "Rational(6, 4, gcd=2)",
    "Rational(2, 4, gcd=3)",
    "Rational(0, 4, gcd=1)",
    "Rational(Rational(1, 2), 3, gcd=1)",
    "Rational(2, 0, gcd=1)",
    "Rational(0.5, gcd=1)",
    "Rational('3/6', gcd=1)",
    "Rational(6, gcd=1)",
    "Rational(2, 4, gcd=1) == S.Half",
    "Rational(2, 4, gcd=1)*2",
    "Rational(0, 4, gcd=1)*2",
    "Rational(2, 4, gcd=1) + 1",
    "Rational(2, 4, gcd=1) + Rational(1, 3)",
    "Rational(2, 4, gcd=1)/Rational(2, 3)",
    "Rational.from_coprime_ints(4, 1)",
]


def rational_gcd(M, src):
    import warnings

    ns = {"Rational": M.Rational, "S": M.S}
    try:
        with warnings.catch_warnings(record=True) as w:
            warnings.simplefilter("always")
            r = eval(src, ns)
        out = [M.srepr(r), [type(x.message).__name__ for x in w]]
        if isinstance(r, M.Rational):
            out += [r.p, r.q, str(r)]
        return repr(out)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", RATIONAL_GCD)
def test_rational_gcd_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: rational_gcd(sympy, src))
    assert rational_gcd(sympy_bela, src) == expected


@pytest.mark.parametrize(
    ("p", "q"),
    [
        (0, 1),
        (1, 1),
        (-1, 1),
        (1, 2),
        (-1, 2),
        (2, 3),
        (-2, 3),
        (3, 2),
        (5, 7),
        (-11, 13),
        (2**130 + 1, 2),
        (1, 2**127),
        (2**128 - 1, 2**127),
        (2, 4),
        (0, 7),
        (6, 9),
        (-7, 11),
        (5, 1),
        (2**100 + 1, 2**101),
    ],
)
def test_from_coprime_ints(p, q):
    def check(lib):
        value = lib.Rational.from_coprime_ints(p, q)
        return type(value).__name__, value.p, value.q, str(value), value.is_zero

    assert check(sympy_bela) == check(sympy)


@pytest.mark.parametrize("receiver", [str, int, object, None])
def test_from_coprime_ints_rejects_non_expression_receiver(receiver):
    for lib in (sympy, sympy_bela):
        # Invalid receiver types are outside the Rational classmethod's
        # contract; neither implementation may allocate an invalid layout.
        with pytest.raises((TypeError, AttributeError)):
            lib.Rational.from_coprime_ints.__func__(receiver, 2, 3)


def test_from_coprime_ints_subclass_arithmetic():
    def check(lib):
        class Caller(lib.Rational):
            pass

        value = Caller.from_coprime_ints(3, 5)
        return str(value + 1), str(2 * value), value == lib.Rational(3, 5)

    assert check(sympy_bela) == check(sympy) == ("8/5", "6/5", True)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_seterr_division_policy_and_reset(lib):
    try:
        lib.seterr(divide=False)
        assert lib.Rational(0, 0) is lib.nan
        assert lib.seterr(divide=True) is None
        with pytest.raises(ValueError, match="Indeterminate 0/0"):
            lib.Rational(0, 0)
        assert lib.Rational(1, 0) is lib.zoo
        assert lib.seterr() is None
        assert lib.Rational(0, 0) is lib.nan
    finally:
        lib.seterr()
