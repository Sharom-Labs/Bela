"""cancel on (p, q) pairs: coefficient kind, Poly-ness, the PolynomialError
fallback to a Tuple, and GeneratorsError, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "pair",
    ["(0, x)", "(2, x)", "(2, 3)", "(0, 0)", "(2*x, 3*x)", "(x**2 - 1, x - 1)"],
)
@pytest.mark.parametrize("explicit_generator", [False, True])
def test_cancel_pair_coefficient_kind(pair, explicit_generator):
    def run(module):
        x = module.Symbol("x")
        args = (x,) if explicit_generator else ()
        return module.cancel(module.sympify(pair), *args)

    expected = run(sympy)
    actual = run(sympy_bela)
    if type(expected[0]) is int:
        assert type(actual[0]) is int
    else:
        assert isinstance(actual[0], sympy_bela.Integer)
    assert tuple(map(str, actual)) == tuple(map(str, expected))


@pytest.mark.parametrize("as_polys", [False, True])
def test_cancel_poly_pair_coefficient_kind(as_polys):
    def run(module):
        x = module.Symbol("x")
        return module.cancel(
            (module.Poly(2 * x, x), module.Poly(3 * x, x)), polys=as_polys
        )

    expected = run(sympy)
    actual = run(sympy_bela)
    assert type(expected[0]) is type(actual[0]) is int
    assert tuple(map(str, actual)) == tuple(map(str, expected))
    assert isinstance(actual[1], sympy_bela.Poly) is as_polys


@pytest.mark.parametrize(
    "source",
    [
        "(1/x, 0)",
        "(1/x, x)",
        "(x, 1/x)",
        "(sin(x), x)",
        "(sin(x)*(x*x-1)/(x-1), x)",
    ],
)
@pytest.mark.parametrize("polys", [False, True])
def test_cancel_tuple_polynomial_error_fallback(source, polys):
    def run(module):
        x = module.Symbol("x")
        return module.cancel(module.sympify(source), x, polys=polys)

    expected = run(sympy)
    actual = run(sympy_bela)
    assert isinstance(expected, sympy.Tuple)
    assert isinstance(actual, sympy_bela.Tuple)
    assert len(actual) == len(expected) == 2
    assert sympy_bela.srepr(actual) == sympy.srepr(expected)


def test_cancel_tuple_does_not_swallow_generators_error():
    for module in (sympy, sympy_bela):
        x = module.Symbol("x")
        with pytest.raises(module.polys.polyerrors.GeneratorsError):
            module.cancel((1 / x, 0), x, x)
