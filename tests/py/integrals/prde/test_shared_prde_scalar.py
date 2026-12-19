"""prde.real_imag: signature, polynomial result kinds and errors."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


def test_signature():
    actual, reference = [
        importlib.import_module(f"{p}.integrals.prde").real_imag
        for p in ("sympy_bela", "sympy")
    ]
    assert inspect.signature(actual) == inspect.signature(reference)


@pytest.mark.parametrize("package", ["sympy_bela", "sympy"])
def test_result_polynomials_and_rational_identity(package):
    s = import_compat(package)
    real_imag = importlib.import_module(f"{package}.integrals.prde").real_imag
    x = s.Symbol("x")
    re, im, den = real_imag(s.Poly(x + 1, x), s.Poly(x + 2, x), x)
    assert all(isinstance(p, s.Poly) for p in (re, im, den))
    actual = (re.as_expr() + s.I * im.as_expr()) / den.as_expr()
    assert s.simplify(actual - (1 + s.I) / (2 + s.I)) == 0


@pytest.mark.parametrize(
    "source,denominator",
    [
        ("(2**64+1)**2+x+1", "x**2+2*x+2"),
        ("x+1", "x**2+1"),
        ("x**2+1", "x+1"),
    ],
)
def test_real_imag_failed_as_poly_read(source, denominator):
    def run(lib):
        x = lib.Symbol("x")
        function = importlib.import_module(lib.__name__ + ".integrals.prde").real_imag
        with pytest.raises(
            AttributeError, match="^'NoneType' object has no attribute 'as_dict'$"
        ):
            function(
                lib.Poly(lib.sympify(source), x),
                lib.Poly(lib.sympify(denominator), x),
                x**2,
            )

    run(sympy_bela)


def test_real_imag_valid_symbolic_generator():
    def run(lib):
        x = lib.Symbol("x")
        function = importlib.import_module(lib.__name__ + ".integrals.prde").real_imag
        return tuple(
            str(p.as_expr())
            for p in function(lib.Poly(x + 1, x), lib.Poly(x * x + 2 * x + 2, x), x)
        )

    assert run(sympy_bela) == run(sympy)
