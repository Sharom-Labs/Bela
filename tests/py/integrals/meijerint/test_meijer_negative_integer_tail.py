"""Integer uppergamma tails use logarithmic residues, not a bare seed."""

import module_namespace
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good
from reference_cache import source_digest


@pytest.mark.parametrize("power", [-2, -1, 0, 1, 2])
@pytest.mark.parametrize("scale", [-2, -1, 1, 2])
@pytest.mark.parametrize("positive", [False, True])
def test_exponential_reciprocal_primitive(power, scale, positive, sympy_reference):
    def run(module):
        x = module.Symbol("x", positive=True) if positive else module.Symbol("x")
        result = module.integrate(x**power * module.exp(module.Integer(scale) / x), x)
        return module.srepr(result)

    expected = sympy_reference.expected(
        [["reciprocal", power, scale, positive], source_digest(module_namespace)],
        lambda: run(sympy),
    )
    x = sympy_bela.Symbol("x", positive=True) if positive else sympy_bela.Symbol("x")
    integrand = x**power * sympy_bela.exp(sympy_bela.Integer(scale) / x)
    assert_same_or_as_good(integrand, x, run(sympy_bela), expected)


@pytest.mark.parametrize("index", [-1, 0, 1, 2, 3])
def test_meijer_integer_tail_hyperexpand(index, sympy_reference):
    def run(module):
        z = module.Symbol("z")
        value = module.meijerg([], [index + 1], [0, index], [], z)
        return module.srepr(module.hyperexpand(value))

    expected = sympy_reference.expected(
        [["tail", index], source_digest(module_namespace)], lambda: run(sympy)
    )
    assert run(sympy_bela) == expected
