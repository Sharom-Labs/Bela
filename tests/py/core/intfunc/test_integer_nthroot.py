"""Integer root estimates must be certified exactly, including roundoff."""

import random

import pytest
from sympy.core.intfunc import integer_nthroot as oracle
from sympy_bela.sympy import Integer
from sympy_bela.sympy.core import intfunc as actual


@pytest.mark.parametrize(
    "base,degree",
    [
        (25, 1000),
        ((1 << 49) + 31, 3),
        ((1 << 50) + 31, 3),
        ((1 << 52) + 37, 5),
        ((1 << 70) + 13, 7),
        ((1 << 130) + 123, 31),
        ((1 << 1100) + 3, 5),
        ((1 << 1184) + 12345, 100),
    ],
)
def test_perfect_powers_and_neighbors(base, degree):
    power = base**degree
    for offset, expected in [
        (-1, (base - 1, False)),
        (0, (base, True)),
        (1, (base, False)),
    ]:
        result = actual.integer_nthroot(power + offset, degree)
        assert result == expected == oracle(power + offset, degree)
        assert type(result[0]) is int and type(result[1]) is bool


def test_small_inputs_and_large_degrees():
    for value in range(129):
        for degree in range(1, 20):
            assert actual.integer_nthroot(value, degree) == oracle(value, degree)
    for value in [0, 1, 2, (1 << 100) - 1, 1 << 100]:
        for degree in [100, 101, 10**100]:
            assert actual.integer_nthroot(value, degree) == oracle(value, degree)
    assert actual.integer_nthroot(Integer(81), Integer(4)) == (3, True)


def test_seeded_arbitrary_inputs_satisfy_exact_root_bounds():
    rng = random.Random(61379)
    for _ in range(150):
        value = rng.getrandbits(rng.randrange(1, 4097))
        degree = rng.randrange(1, 201)
        root, exact = actual.integer_nthroot(value, degree)
        assert root**degree <= value < (root + 1) ** degree
        assert exact is (root**degree == value)
        assert (root, exact) == oracle(value, degree)


# The root's float estimate can land on either side of the root (the
# native implementation corrects it exactly); roots just above and below
# 2**90 cover both.
@pytest.mark.parametrize("base", [(1 << 90) + 123, (1 << 90) - 123])
def test_estimates_on_either_side_are_corrected(base):
    degree = 7
    for offset in (-1, 0, 1):
        value = base**degree + offset
        assert actual.integer_nthroot(value, degree) == oracle(value, degree)


@pytest.mark.parametrize(
    "value,degree", [(-1, 3), (2, 0), (0, -1), (True, 2), (2, True), (2.0, 3), (2, 3.0)]
)
def test_invalid_inputs_remain_rejected(value, degree):
    with pytest.raises(ValueError):
        actual.integer_nthroot(value, degree)


def test_as_int_values_and_errors():
    integer = int("123456789012345678901234567890")
    assert actual._as_int(integer) == integer

    class Custom(int):
        pass

    assert actual._as_int(Custom(3)) == 3
    with pytest.raises(ValueError, match="True is not an integer"):
        actual._as_int(True)
