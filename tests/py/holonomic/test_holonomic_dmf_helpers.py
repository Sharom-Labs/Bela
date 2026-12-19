"""The DMFdiff and DMFsubs module helpers of sympy.holonomic.holonomic."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


@pytest.fixture(params=["sympy", "sympy_bela"])
def backend(request):
    """Run the same observations on independent backends."""
    lib = import_compat(request.param)
    module = importlib.import_module(f"{request.param}.holonomic.holonomic")
    return lib, module


@pytest.mark.parametrize(
    ("expression", "expected"),
    [
        ("(x+1)/(x-1)", "-2/(x**2 - 2*x + 1)"),
        ("x**3", "3*x**2"),
        ("1/(x**2+1)", "-2*x/(x**4 + 2*x**2 + 1)"),
        ("0", "0"),
        ("7/3", "0"),
    ],
)
def test_dmfdiff_fraction_field(backend, expression, expected):
    lib, module = backend
    x = lib.Symbol("x")
    field = lib.QQ.old_frac_field(x)
    fraction = field.from_sympy(lib.sympify(expression))
    result = module.DMFdiff(fraction, field)
    assert isinstance(result, module.DMF)
    assert result.dom == fraction.dom
    assert result.lev == fraction.lev
    assert str(field.to_sympy(result)) == expected


@pytest.mark.parametrize("backend", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("mpm", [False, True])
@pytest.mark.parametrize("point", ["0", "2", "1/3", "x", "1.25"])
def test_dmfsubs_rational_coefficients(backend, mpm, point):
    lib = import_compat(backend)
    module = importlib.import_module(f"{backend}.holonomic.holonomic")
    dmf = importlib.import_module(f"{backend}.polys.polyclasses").DMF
    p = [lib.QQ(1, 3), lib.QQ(2, 5), lib.QQ(7)]
    q = [lib.QQ(1), lib.QQ(1)]
    fraction = dmf((p, q), lib.QQ)
    result = module.DMFsubs(fraction, lib.sympify(point), mpm)
    reference = importlib.import_module("sympy")
    expected = importlib.import_module("sympy.holonomic.holonomic").DMFsubs(
        importlib.import_module("sympy.polys.polyclasses").DMF(
            (
                [reference.QQ(1, 3), reference.QQ(2, 5), reference.QQ(7)],
                [reference.QQ(1), reference.QQ(1)],
            ),
            reference.QQ,
        ),
        reference.sympify(point),
        mpm,
    )
    assert str(result) == str(expected)
    assert type(result).__name__ == type(expected).__name__


@pytest.mark.parametrize("backend", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("numerical", [False, True])
def test_dmfsubs_builtin_float_point_retains_float_result(backend, numerical):
    module = importlib.import_module(f"{backend}.holonomic.holonomic")
    lib = import_compat(backend)
    dmf = importlib.import_module(f"{backend}.polys.polyclasses").DMF
    result = module.DMFsubs(dmf(([1], [1]), lib.ZZ), 1.25, numerical)
    assert type(result).__name__ == "Float"
    assert str(result) == "1.00000000000000"


def test_dmfsubs_signature():
    reference = importlib.import_module("sympy.holonomic.holonomic")
    module = importlib.import_module("sympy_bela.sympy.holonomic.holonomic")
    assert inspect.signature(module.DMFsubs) == inspect.signature(reference.DMFsubs)
