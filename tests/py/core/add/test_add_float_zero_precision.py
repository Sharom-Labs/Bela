"""Array operators must not be confused with Add's constructor flattening."""

import pytest
import sympy as reference
import sympy_bela.sympy as target


@pytest.mark.parametrize("precision", [15, 30, 80])
@pytest.mark.parametrize("reverse", [False, True])
def test_add_constructor_retains_source_order_and_numeric_precision(precision, reverse):
    def expression(module):
        terms = [module.Float(0.0, precision), module.Integer(1)]
        if reverse:
            terms.reverse()
        return module.Add(*terms)

    assert target.srepr(expression(target)) == reference.srepr(expression(reference))


def test_float_zero_sum_and_symbolic_identity_still_collapse():
    assert target.Add(target.Float(0), target.Float(0)) == target.S.Zero
    x = target.Symbol("x")
    assert target.Add(target.Float(0), x) == x


@pytest.mark.parametrize("precision", [15, 30, 80])
@pytest.mark.parametrize("reverse", [False, True])
def test_array_operator_uses_scalar_dispatch_not_constructor(precision, reverse):
    def expression(module):
        left = module.MutableDenseNDimArray([module.Float(0.0, precision)])
        right = module.MutableDenseNDimArray([module.Integer(1)])
        return (right + left if reverse else left + right)[0]

    assert target.srepr(expression(target)) == reference.srepr(expression(reference))
