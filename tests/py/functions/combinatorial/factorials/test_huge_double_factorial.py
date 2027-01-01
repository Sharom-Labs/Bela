"""The double factorial of a huge number stays as it is, as the factorial does."""

import pytest
from sympy_bela.sympy import factorial2


@pytest.mark.parametrize("n", [2**62, 2**62 + 1, -(2**62) - 1])
def test_huge_double_factorial_is_unevaluated(n):
    value = factorial2(n)
    assert value.func is factorial2
    assert value.args == (n,)


def test_values():
    assert [factorial2(n) for n in (0, 1, 7, 8)] == [1, 1, 105, 384]
    # (-3)!! = -1 from n!! = (n + 2)!!/(n + 2).
    assert factorial2(-3) == -1
