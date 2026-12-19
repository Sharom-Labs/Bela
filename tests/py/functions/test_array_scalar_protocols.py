"""Elementary functions must use Expr protocols, not accept Basic arrays."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "kind", ["ImmutableDenseNDimArray", "ImmutableSparseNDimArray"]
)
@pytest.mark.parametrize("data", [[1, 2], [[1, 2], [3, 4]], [], [True]])
@pytest.mark.parametrize(
    "name",
    [
        "sin",
        "cos",
        "tan",
        "cot",
        "sec",
        "csc",
        "asin",
        "acos",
        "atan",
        "acot",
        "sinh",
        "cosh",
        "tanh",
        "coth",
        "sech",
        "csch",
        "asinh",
        "acosh",
        "atanh",
        "acoth",
        "re",
        "im",
        "arg",
        "floor",
        "ceiling",
        "erf",
        "sqrt",
        "Abs",
    ],
)
def test_array_does_not_implement_scalar_coefficient_protocol(name, kind, data):
    def run(M):
        a = getattr(M, kind)(data)
        try:
            result = getattr(M, name)(a)
        except (AttributeError, TypeError) as error:
            return type(error).__name__, str(error)
        return "ok", str(result)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("name", ["sin", "erf", "sqrt", "floor", "Abs"])
def test_user_basic_class_uses_host_type_metadata(name):
    def run(M):
        class NonExpr(M.Basic):
            pass

        try:
            result = getattr(M, name)(NonExpr())
        except (AttributeError, TypeError) as error:
            return type(error).__name__, str(error)
        return "ok", str(result)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "kind", ["ImmutableDenseNDimArray", "ImmutableSparseNDimArray"]
)
@pytest.mark.parametrize("operation", ["negate", "multiply", "reflected_multiply"])
def test_boolean_array_arithmetic_preserves_scalar_errors(kind, operation):
    def run(M):
        a = getattr(M, kind)([M.S.true])
        try:
            if operation == "negate":
                result = -a
            elif operation == "multiply":
                result = a * M.I
            else:
                result = M.I * a
        except TypeError as error:
            return type(error).__name__, str(error)
        return "ok", str(result)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "kind", ["ImmutableDenseNDimArray", "ImmutableSparseNDimArray"]
)
@pytest.mark.parametrize("operation", ["nan_entry", "nan_scalar", "true_scalar"])
def test_array_nan_boolean_operator_priority(kind, operation):
    def run(M):
        array = getattr(M, kind)
        try:
            if operation == "nan_entry":
                result = array([M.nan]) * M.S.true
            elif operation == "nan_scalar":
                result = M.nan * array([M.S.true])
            else:
                result = M.S.true * array([M.nan])
        except TypeError as error:
            return type(error).__name__, str(error)
        return "ok", str(result)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("name", ["sin", "cos", "asinh", "atanh", "re", "im"])
def test_unevaluated_function_still_accepts_array(name):
    def run(M):
        a = M.ImmutableDenseNDimArray([1, 2])
        return str(getattr(M, name)(a, evaluate=False))

    assert run(sympy_bela) == run(sympy)
