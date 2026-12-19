"""classify_sysode result keys, scalar types and error parity with SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def public(lib, path):
    parts = path.split(".")
    for cut in range(len(parts) - 1, 0, -1):
        try:
            obj = importlib.import_module(".".join([lib, *parts[1:cut]]))
        except ImportError:
            continue
        for p in parts[cut:]:
            obj = getattr(obj, p)
        return obj
    raise LookupError(path)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_real_function_keys_and_scalar_types(lib):
    x = lib.Symbol("x")
    f, g = lib.Function("f")(x), lib.Function("g")(x)
    equations = [f.diff(x) - g, g.diff(x) + f]
    method = public(lib.__name__, "sympy.solvers.ode.ode.classify_sysode")
    result = method(equations)
    assert result["no_of_equation"] == 2
    assert type(result["no_of_equation"]) is int
    assert result["func"] == [f, g]
    assert result["order"] == {f: 1, g: 1}
    assert result["is_linear"] is True
    assert result["func_coeff"][(0, f, 1)] == 1
    for (row, function, order), coefficient in result["func_coeff"].items():
        assert type(row) is int and type(order) is int
        assert function in (f, g)
        assert isinstance(coefficient, lib.Expr)
    result["func_coeff"].clear()
    assert method(equations)["func_coeff"]
    assert equations == [f.diff(x) - g, g.diff(x) + f]


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_grouped_derivative_functions_raise_attribute_error_not_abi_panic(lib):
    x = lib.Symbol("x")
    f, g = lib.Function("f")(x), lib.Function("g")(x)
    method = public(lib.__name__, "sympy.solvers.ode.ode.classify_sysode")
    with pytest.raises(AttributeError, match="'list' object has no attribute 'func'"):
        method([f.diff(x) + g.diff(x), f - g])
