from random import Random

from hypothesis import example, given
from hypothesis import strategies as st
from sympy_bela.sympy import Integer


@given(st.integers(0, 1_000_000), st.integers(0, 2**32 - 1))
@example(1_000_000, 42)
@example(0, 0)
@example(65, 2)
def test_integer_bit_length_matches_python(bits, seed):
    n = Random(seed).getrandbits(bits)
    for value in (n, -n):
        result = Integer(value).bit_length()
        assert type(result) is int
        assert result == value.bit_length()


def test_integer_bit_length():
    assert Integer(-(2**63)).bit_length() == 64
