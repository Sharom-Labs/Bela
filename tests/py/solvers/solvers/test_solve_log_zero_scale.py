import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("kind", ["direct", "reciprocal-minus", "reciprocal-plus"])
def test_solve_does_not_drop_the_zero_logarithmic_scale(kind):
    x, z = s.symbols("x z")
    r = s.Symbol("r", real=True)
    e = s.Symbol("e", even=True)
    if kind == "direct":
        expr = -r * x * s.exp(e) * s.log(x) / s.log(2)
        point = {r: 0, e: 0, x: 2}
    else:
        shift = -s.S.Half if kind == "reciprocal-minus" else s.S.Half
        expr = x * z * s.exp(r) / ((x + shift) * s.log(x))
        point = {z: 0, r: 0, x: 2}
    assert expr.xreplace(point) == 0
    with pytest.raises(NotImplementedError, match="logarithmic product"):
        s.solve(expr, x)


@pytest.mark.parametrize(
    "degree, exponent", [(4, None), (2, -4e10), (4, -4e10), (5, -4e10)]
)
def test_log_scaled_binomial_does_not_drop_the_zero_scale(degree, exponent):
    x, z = s.symbols("x z")
    r = s.Symbol("r", real=True)
    k = s.Symbol("k", integer=True)
    expr = (k + s.log(r) + s.Float("0.5", 30)) * (x**degree + z * x)
    if exponent is not None:
        expr *= r ** s.Float(exponent)
    assert expr.subs({k: 0, r: s.exp(-s.S.Half), z: 0, x: 1}) == 0
    with pytest.raises(NotImplementedError, match="logarithmic scale"):
        s.solve(expr, x)


def test_log_scaled_binomial_with_no_numeric_offset():
    x, z, k = s.symbols("x z k")
    r = s.Symbol("r", real=True)
    expr = (k + s.log(r)) * (x**4 + z * x)
    assert expr.subs({k: 0, r: 1, z: 1, x: 2}) == 0
    with pytest.raises(NotImplementedError, match="logarithmic scale"):
        s.solve(expr, x)


@pytest.mark.parametrize("use_polygamma", [False, True])
def test_polygamma_product_does_not_drop_explicit_zero_scale(use_polygamma):
    x, y = s.symbols("x y")
    r = s.Symbol("r", real=True)
    expr = (r * s.polygamma(r, y) * (x**4 + x) if use_polygamma else r * x * (x**4 + 1))
    assert expr.subs({r: 0, y: 1, x: 2}) == 0
    with pytest.raises(NotImplementedError, match="parameter product scale"):
        s.solve(expr, x)
