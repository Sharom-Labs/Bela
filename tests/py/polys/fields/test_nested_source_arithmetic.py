"""Equal Python types still dispatch from a ground to an enclosing field."""

import operator

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("operation", [operator.add, operator.sub, operator.mul, operator.truediv])
def test_ground_fraction_left_operand(operation):
    ground, u, v = s.field("u,v", s.QQ)
    field, x = s.field("x", ground)
    result = operation(u*v, x)
    assert result == operation(field(u*v), x)
    assert result.field is field


def test_field_domain_retains_supplied_source_parent():
    ground, _, _ = s.field("u,v", s.QQ)
    field, _ = s.field("x", ground)
    assert field.domain.field is ground
