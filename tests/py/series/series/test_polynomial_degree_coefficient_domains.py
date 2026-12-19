"""Series degree checks infer coefficient domains, including their errors."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("order", ["2e10", "4e10", "1e12", "2.0", "1.5"])
@pytest.mark.parametrize("shape", ["x/f", "x*f", "(1+x)/f", "x**2/f"])
def test_series_polynomial_coefficient_domain(order, shape):
    def run(M):
        x = M.Symbol("x")
        f = M.bessely(M.Float(order), 1)
        e = eval(shape, {"x": x, "f": f})
        try:
            return "ok", M.srepr(e.nseries(x, 0, 3))
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, error.args

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("power", [2**64 + 1, 2**128 + 1])
def test_wide_monomial_degrees_are_not_narrowed(power):
    def run(M):
        x = M.Symbol("x")
        return M.srepr((x + x**power).nseries(x, 0, 3))

    assert run(sympy_bela) == run(sympy)
