"""simplify._cse_diff (Jacobians through CSE), compared with SymPy's exact
results, types and errors."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "_forward_jacobian(Matrix([x*y + y*z + x*y*z, x**2 + y**2 + z**2]), [x, y, z])",
    "_forward_jacobian(ImmutableMatrix([((x/y) + sin(x/y) - exp(y))*((x/y) - exp(y))]), [x, y])",
    (
        "_forward_jacobian(Matrix([w*tan(y*z)/(x - tan(y*z)), w*x*tan(y*z)/(x - tan(y*z))]),"
        " Matrix([w, x, y, z]))"
    ),
    "_forward_jacobian(Matrix([x, y]), [x])",
    "_forward_jacobian(Matrix([f(k(x, y), z) + Derivative(f(k(x, y), z), x) + k(x, y)]), [x])",
    "_forward_jacobian_norm_in_cse_out(Matrix([x*y + exp(x*y), sin(x*y)]), [x, y])",
    "_forward_jacobian_cse(*cse(Matrix([x*y + exp(x*y), sin(x*y)])), Matrix([[x, y]]))",
    (
        "_remove_cse_from_derivative(*cse(Matrix(1, 2, [f(k(x, y), z) + Derivative(f(k(x, y), z), x),"
        " k(x, y)])))"
    ),
    "_forward_jacobian(Matrix([[x, y], [y, x]]), [x])",
    "_forward_jacobian(Matrix([x, y]), Matrix([[x, y], [y, x]]))",
    "_forward_jacobian(Matrix([x, y]), x)",
    "_forward_jacobian([x], [x])",
]


@pytest.mark.parametrize("source", CASES)
def test_cse_diff(source, sympy_reference):
    def run(module):
        from importlib import import_module

        ns = public(module)
        ns.update(public(import_module(f"{module.__name__}.simplify._cse_diff"), "__"))
        ns.update(zip("wxyz", module.symbols("w x y z")))
        ns["f"], ns["k"] = module.Function("f"), module.Function("k")
        try:
            value = eval(source, ns)
            return "ok", type(value).__name__, str(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        ("test_cse_diff", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected, source
