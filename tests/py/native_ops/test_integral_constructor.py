import pytest
from sympy_bela.sympy import Integral, Symbol


def test_integral_constructor():
    x = Symbol("x")
    integral = Integral(2 * x, (x, 0, 3))
    assert isinstance(integral, Integral)
    assert integral.doit() == 9
    with pytest.raises(ValueError, match="specify dummy variables"):
        Integral(2)
