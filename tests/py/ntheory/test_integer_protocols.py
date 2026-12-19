"""Integer fast paths preserve numeric protocols, width fallbacks and errors."""

import pytest
import sympy
from sympy_bela.sympy import Integer
from sympy_bela.sympy.ntheory._util import as_int
from sympy_bela.sympy.ntheory.primetest import is_euler_pseudoprime


class Index:
    def __init__(self, value):
        self.value = value

    def __index__(self):
        return self.value


class IntSubclass(int):
    def __index__(self):
        raise AssertionError("index of an int subclass must use its actual value")


@pytest.mark.parametrize("value", [0, 13, -13, (1 << 127) - 1])
def test_as_int_preserves_exact_integers(value):
    assert as_int(value) == value
    assert as_int(IntSubclass(value)) == value
    assert as_int(Index(value)) == value
    assert as_int(Integer(value)) == value


@pytest.mark.parametrize("value", [True, False, 13.0, "13", None])
def test_as_int_strict_rejects_nonintegers(value):
    with pytest.raises(ValueError):
        as_int(value)


def test_as_int_keeps_nonstrict_behavior():
    assert as_int(True, strict=False) == 1
    assert as_int(13.0, strict=False) == 13
    with pytest.raises(ValueError):
        as_int(13.5, strict=False)


@pytest.mark.parametrize(
    "n,a",
    [
        (13, 2),
        (1, 2),
        (2, 2),
        (17, 6),
        (0, 0),
        (0, 1),
        (-13, 1),
        (13, -1),
        (15, 6),
        ((1 << 63) + 1, 2),
        ((1 << 64) - 1, 2),
        ((1 << 64) + 13, 1),
        ((1 << 127) - 1, 2),
    ],
)
def test_euler_width_dispatch_matches_sympy(n, a):
    try:
        expected = sympy.ntheory.primetest.is_euler_pseudoprime(n, a)
    except ValueError as error:
        with pytest.raises(ValueError) as actual:
            is_euler_pseudoprime(n, a)
        assert str(actual.value) == str(error)
    else:
        assert is_euler_pseudoprime(n, a) == expected


@pytest.mark.parametrize("n,a", [(13, 2), ((1 << 127) - 1, 1), (-13, 1)])
def test_euler_accepts_custom_numeric_protocols(n, a):
    left, right = Index(n), Index(a)
    if n < 0:
        with pytest.raises(ValueError):
            is_euler_pseudoprime(left, right)
    else:
        assert is_euler_pseudoprime(left, right)
    assert is_euler_pseudoprime(IntSubclass(13), IntSubclass(2))


@pytest.mark.parametrize("n,a", [(True, 2), (13, False), (13.0, 2), (13, 2.0)])
def test_euler_retains_public_strict_validation(n, a):
    with pytest.raises(ValueError):
        is_euler_pseudoprime(n, a)
