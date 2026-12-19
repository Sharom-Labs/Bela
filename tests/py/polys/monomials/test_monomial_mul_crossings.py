"""Monomial products use arbitrary Python powers, without vector coercion."""

from fractions import Fraction

import pytest
from sympy.polys import distributedmodules as oracle_sdm
from sympy.polys import monomials as oracle
from sympy_bela.sympy.polys import distributedmodules as actual_sdm
from sympy_bela.sympy.polys import monomials as actual


@pytest.mark.parametrize(
    "a,b",
    [
        ((), ()),
        ((1, 2), ()),
        ((1,), (2, 3)),
        ((2, 1, 7), (3, 4, 5)),
        ((1,) * 1024, (2,) * 1024),
        ((2**63 - 1, 2**64), (1, 2**512)),
        ((-(2**512), 2**1024), (2**512, -(2**1023))),
        ((True, False), (True, True)),
        ((Fraction(1, 3),), (Fraction(2, 3),)),
        (("a", "b"), ("c", "d")),
        (([1],), ([2],)),
    ],
)
def test_values_types_and_module_component_identity(a, b):
    for container in (list, tuple):
        assert actual.monomial_mul(container(a), container(b)) == oracle.monomial_mul(
            container(a), container(b)
        )
        for component in [object(), -1, 2**1024]:
            m = container((component,) + a)
            observed = actual_sdm.sdm_monomial_mul(m, container(b))
            expected = oracle_sdm.sdm_monomial_mul(m, container(b))
            assert observed == expected
            assert observed[0] is component


@pytest.mark.parametrize(
    "a,b", [((), None), (None, ()), ((object(),), (1,)), ((1,), (object(),))]
)
def test_errors_match_without_coercing_unused_elements(a, b):
    def run(module):
        try:
            return module.monomial_mul(a, b)
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__

    assert run(actual) == run(oracle)


def test_generator_operands_and_empty_module_errors():
    assert actual.monomial_mul(iter([1, 2]), iter([3])) == (4,)
    assert actual_sdm.sdm_monomial_mul(("component", 1, 2), iter([3])) == (
        "component",
        4,
    )
    for module in (oracle_sdm, actual_sdm):
        with pytest.raises(IndexError):
            module.sdm_monomial_mul((), ())
        with pytest.raises(TypeError):
            module.sdm_monomial_mul(iter([0, 1]), (2,))
