"""#30350: exact original rewrite and independent complex-sector checks."""

import mpmath as mp
import pytest
import sympy
import sympy_bela.sympy as s
from core_adoption_expectations import load_adoptions
from module_namespace import public

AIRY_ADOPTIONS = load_adoptions("airy_rewrite_adoptions.json")


@pytest.mark.parametrize("case", AIRY_ADOPTIONS)
def test_public_core_rewrite_old_and_corrected_literals(case):
    item = AIRY_ADOPTIONS[case]
    ns = public(sympy)
    ns.update(x=sympy.Symbol("x"), r=sympy.Symbol("r", real=True))
    assert sympy.srepr(eval(case, ns)) == item["old"]
    assert sympy.srepr(eval(item["expression"], ns)) == item["expected"]
    z = eval(case.removeprefix("airyaiprime(").removesuffix(").rewrite(besseli)"), ns)
    assert sympy.srepr(expected_rewrite(z, sympy)) == item["expected"]


def expected_rewrite(z, lib):
    q = lib.Rational
    a = 2 * z ** q(3, 2) / 3
    b = (z ** q(3, 2)) ** q(2, 3)
    return z**2 * lib.besseli(q(2, 3), a) / (3 * b) - b * lib.besseli(q(-2, 3), a) / 3


def test_original_generic_airyaiprime_besseli_rewrite():
    # Same original input and exact expected expression as pinned master.
    z = s.Symbol("z", real=False)
    actual = s.airyaiprime(z).rewrite(s.besseli)
    assert actual == expected_rewrite(z, s)
    assert s.besseli(
        -s.Rational(1, 3), 2 * z ** s.Rational(3, 2) / 3
    ) not in actual.atoms(s.besseli)
    oldz = sympy.Symbol("z", real=False)
    old = sympy.airyaiprime(oldz).rewrite(sympy.besseli)
    assert old != expected_rewrite(oldz, sympy)
    assert str(old.subs(oldz, 1).evalf(15)) == "-0.226602029017611"
    assert str(actual.subs(z, 1).evalf(15)) == "-0.159147441296793"


@pytest.mark.parametrize(
    "real,imag",
    [
        (1, 0),
        (-1, 0),
        (2, 0),
        (-2, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (-1, 1),
        (-1, -1),
        (1, -1),
        (2, 3),
        (-2, 3),
        (-2, -3),
        (2, -3),
        (1, 3),
        (-1, 3),
        (-1, -3),
        (1, -3),
    ],
)
def test_rewrite_against_independent_airy_derivative(real, imag):
    z = s.Symbol("z", real=False)
    value = real + imag * s.I
    rewritten = s.airyaiprime(z).rewrite(s.besseli).subs(z, value).evalf(45)
    with mp.workdps(80):
        # Numerically differentiate Ai itself, independently of the Bessel
        # representation under test and the native Airy derivative evaluator.
        expected = mp.diff(mp.airyai, mp.mpc(real, imag))
        exact = s.Float(str(expected.real), 75) + s.I * s.Float(str(expected.imag), 75)
    assert abs((rewritten - exact).evalf(45)) < s.Float("1e-38")


def test_positive_branch_and_airybiprime_are_unchanged():
    p = s.Symbol("p", positive=True)
    a = 2 * p ** s.Rational(3, 2) / 3
    assert (
        s.airyaiprime(p).rewrite(s.besseli)
        == p * (-s.besseli(-s.Rational(2, 3), a) + s.besseli(s.Rational(2, 3), a)) / 3
    )
    for name in ("airyai", "airybi", "airybiprime"):
        z, oldz = s.Symbol("z", real=False), sympy.Symbol("z", real=False)
        assert str(getattr(s, name)(z).rewrite(s.besseli)) == str(
            getattr(sympy, name)(oldz).rewrite(sympy.besseli)
        )
