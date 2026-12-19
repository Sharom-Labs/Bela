"""Machine-word Python crossings must agree with arbitrary-precision ones."""

import operator
import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

VALUES = sorted(
    set(
        [0, 1, -1, 7, -7]
        + [
            sign * (2**bits + offset)
            for bits in (30, 31, 32, 60, 61, 62, 63, 64, 65, 127, 256, 1024)
            for offset in (-1, 0, 1)
            for sign in (-1, 1)
        ]
        + [random.Random(seed).randrange(-(2**100), 2**100) for seed in range(30)]
    )
)


@pytest.mark.parametrize("value", VALUES)
def test_integer_roundtrip_hash_and_dict(value):
    actual = sympy_bela.Integer(value)
    assert int(actual) == value
    assert operator.index(actual) == value
    assert actual.p == value
    assert actual.q == 1
    assert hash(actual) == hash(value) == hash(sympy.Integer(value))
    assert {actual: "value"}[value] == "value"
    assert {value: "value"}[actual] == "value"
    assert actual == sympy_bela.Integer(str(value))


def test_large_integer_byte_boundaries_and_repeated_signed_calls():
    # Exercise every byte-boundary polarity rather than just machine-word
    # boundaries. Negative extraction reuses metadata, never a numeric result.
    for bits in list(range(64, 265, 8)) + [511, 512, 513, 4096]:
        for offset in (-1, 0, 1):
            for sign in (-1, 1):
                value = sign * (2**bits + offset)
                assert int(sympy_bela.Integer(value)) == value
                divisor = 3 if value % 3 == 0 else 1
                rational = sympy_bela.Rational(value, 3)
                assert (rational.p, rational.q) == (value // divisor, 3 // divisor)


def test_non_exact_integer_inputs_keep_their_conversion_protocol():
    class CustomInt(int):
        def __int__(self):
            return 123

    assert sympy_bela.Integer(CustomInt(7)) == 123
    for value in (True, False, 2.75, -2.75, " 123 ", sympy_bela.Rational(-7, 3)):
        expected = int(value)
        assert int(sympy_bela.Integer(value)) == expected
