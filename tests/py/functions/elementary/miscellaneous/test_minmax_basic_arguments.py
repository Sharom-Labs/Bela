"""Min/Max reject Basic-only arguments before scalar assumption queries."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "argument",
    [
        "FiniteSet(1,2)",
        "FiniteSet(FiniteSet(1,2),FiniteSet(3))",
        "Point(1,2)",
        "Tuple(1,2)",
        "ImmutableDenseNDimArray([1,2])",
        "S.true",
        "S.false",
        "Basic()",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "Min(a)",
        "Max(a)",
        "Min(0,a)",
        "Max(0,a)",
        "Min(a,oo)",
        "Max(a,-oo)",
        "Min(-oo,a)",
        "Max(oo,a)",
    ],
)
def test_minmax_basic_arguments(argument, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns["a"] = eval(argument, ns)
        try:
            result = eval(operation, ns)
        except (ValueError, AttributeError, TypeError) as error:
            return type(error).__name__, str(error)
        return module.srepr(result)

    expected = sympy_reference.expected_value(
        ("minmax_basic_arguments", argument, operation), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize("name", ["Min", "Max"])
def test_minmax_rejects_basic_before_querying_assumptions(name):
    def run(module):
        class NonScalar(module.Basic):
            @property
            def is_extended_real(self):
                pytest.fail("Basic-only arguments must not receive scalar fact queries")

        with pytest.raises(ValueError) as error:
            getattr(module, name)(NonScalar())
        return str(error.value)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "source",
    [
        "FiniteSet(FiniteSet(FiniteSet(1,2),FiniteSet(3,4)))",
        "FiniteSet(FiniteSet(Point(0,0),Point(1,1)))",
        "Partition({FiniteSet(1,2,3),FiniteSet(4,5)})",
    ],
)
def test_non_scalar_infimum_ordering(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns["Partition"] = import_module(
            module.__name__ + ".combinatorics.partitions"
        ).Partition
        return module.srepr(eval(source, ns))

    expected = sympy_reference.expected_value(
        ("non_scalar_infimum_ordering", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected
