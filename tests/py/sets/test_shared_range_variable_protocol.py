"""Range variable operators are actual customization, not eager sympification."""

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("stop", [1, 5])
def test_actual_variable_arithmetic_and_comparison_order(library, stop):
    s = import_compat(library)
    z = s.Symbol("z")

    class Variable:
        def __sub__(self, other):
            return z - other

        def __ge__(self, other):
            return z >= other

        def __le__(self, other):
            return z <= other

        def _sympy_(self):
            return z

    assert s.Range(stop).as_relational(Variable()) == s.Range(stop).as_relational(z)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_arithmetic_failure_precedes_conversion_and_retains_identity(library):
    s = import_compat(library)
    failure = RuntimeError("variable subtraction")

    class Variable:
        def __sub__(self, other):
            raise failure

        def _sympy_(self):
            raise AssertionError("conversion is not subtraction")

    with pytest.raises(RuntimeError) as caught:
        s.Range(5).as_relational(Variable())
    assert caught.value is failure
