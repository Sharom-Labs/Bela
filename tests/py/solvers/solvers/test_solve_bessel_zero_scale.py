import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize(("order", "scale"), [(9, 1), (25, 1), (27, 1), (9, 3)])
@pytest.mark.parametrize("rounded", [False, True])
def test_bessel_binomial_does_not_divide_out_exceptional_fiber(order, scale, rounded):
    x, y = s.symbols("x y")
    r = s.Symbol("r", real=True)
    coefficient = s.Float(scale) if rounded else s.Integer(scale)
    expr = r**4 * x**8 + s.besseli(
        s.Rational(order, 64 if order == 27 else 16), coefficient / y
    )
    with pytest.raises(NotImplementedError, match="vanishing Bessel binomial scale"):
        s.solve(expr, x)
