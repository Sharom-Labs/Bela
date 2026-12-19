"""ConditionSet Lambda input and original membership operand protocols."""

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_scalar_variable_conversion_occurs_for_lambda_and_membership(library):
    s = import_compat(library)
    x, z = s.symbols("x z")

    class Variable:
        def _sympy_(self):
            return z

    condition = s.ConditionSet(x, x > 0, s.S.Reals)
    assert condition.as_relational(Variable()) == condition.as_relational(z)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_tuple_star_consumes_runtime_iterable_before_lambda_binding(library):
    s = import_compat(library)
    x, y = s.symbols("x y")
    condition = s.ConditionSet(s.Tuple(x, y), x < y, s.ProductSet(s.S.Reals, s.S.Reals))

    class Variable:
        def __iter__(self):
            yield 1

        def _sympy_(self):
            raise AssertionError("shape validation must run first")

    with pytest.raises(Exception, match="takes exactly 2 arguments") as caught:
        condition.as_relational(Variable())
    assert type(caught.value).__name__ == "BadArgumentsError"


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_tuple_iterator_failure_identity(library):
    s = import_compat(library)
    x, y = s.symbols("x y")
    condition = s.ConditionSet(s.Tuple(x, y), x < y, s.ProductSet(s.S.Reals, s.S.Reals))
    failure = RuntimeError("actual tuple iterator")

    class Variable:
        def __iter__(self):
            raise failure

    with pytest.raises(RuntimeError) as caught:
        condition.as_relational(Variable())
    assert caught.value is failure
