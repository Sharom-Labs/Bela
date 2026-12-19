"""Explicit-array core kernels preserve scalar callback protocols/errors."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("module", [sympy_bela, sympy], ids=["native", "reference"])
@pytest.mark.parametrize(
    "mode", ["variable_error", "variable_false", "derivative_error"]
)
def test_array_gradient_scalar_protocol_errors(module, mode):
    x = module.Symbol("x")

    class BrokenVariable(module.Expr):
        @property
        def _diff_wrt(self):
            if mode == "variable_error":
                raise RuntimeError("array variable protocol marker")
            return False

    class BrokenExpression(module.Expr):
        def _eval_derivative(self, variable):
            raise RuntimeError("array scalar derivative marker")

    if mode.startswith("variable"):
        expression, variables = module.Array([x]), module.Array([BrokenVariable(x)])
        error = RuntimeError if mode == "variable_error" else ValueError
        message = (
            "array variable protocol marker"
            if mode == "variable_error"
            else "cannot derive by this array"
        )
    else:
        expression, variables = module.Array([BrokenExpression(x)]), module.Array([x])
        error, message = RuntimeError, "array scalar derivative marker"
    with pytest.raises(error, match=f"^{message}$"):
        module.derive_by_array(expression, variables)


def test_explicit_held_derivative_snapshots_its_mutable_argument():
    from sympy_bela.sympy.tensor.array.array_derivatives import ArrayDerivative

    x = sympy_bela.symbols("x")
    a = sympy_bela.MutableDenseNDimArray([x**2, x])
    held = ArrayDerivative(a, x, evaluate=False)
    a[0] = 0
    assert held.doit() == sympy_bela.ImmutableDenseNDimArray([2 * x, 1])
    assert held.shape == (2,)
    assert ArrayDerivative(sympy_bela.Array([x, x**2]), (x, 2)).doit().tolist() == [0, 2]
