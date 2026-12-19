from random import Random

from hypothesis import example, given
from hypothesis import strategies as st
from sympy_bela.sympy import Integer


@given(st.integers(0, 1_000_000), st.integers(0, 2**32 - 1))
@example(1_000_000, 123)
@example(0, 0)
@example(64, 1)
def test_integer_bit_count_matches_python(bits, seed):
    n = Random(seed).getrandbits(bits)
    for value in (n, -n):
        result = Integer(value).bit_count()
        assert type(result) is int
        assert result == value.bit_count()


def test_integer_bit_count():
    assert Integer(-(2**129 + 9)).bit_count() == 3
