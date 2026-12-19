import pytest
from sympy_bela.sympy import Sum, Symbol


def test_sum_constructor():
    x = Symbol("x")
    total = Sum(x**2, (x, 1, 3))
    assert isinstance(total, Sum)
    assert total.doit() == 14
    with pytest.raises(ValueError, match="requires values for lower and upper bounds"):
        Sum(x, x)
