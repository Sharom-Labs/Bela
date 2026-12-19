"""Secondquant's native policy preserves extraction order and subclasses."""
import copy
import pickle

import pytest
from sympy_bela.sympy import Symbol
from sympy_bela.sympy.physics.secondquant import CreateBoson


@pytest.mark.parametrize("protocol", range(2, 6))
def test_node_copy_and_pickle(protocol):
    op = CreateBoson(Symbol("ph2_mode"))
    for clone in (copy.copy(op), copy.deepcopy(op), pickle.loads(pickle.dumps(op, protocol))):
        assert type(clone) is CreateBoson
        assert clone == op
        assert clone.state == op.state


def test_constructor_subclass():
    class Operator(CreateBoson):
        pass

    op = Operator(Symbol("ph2_subclass_mode"))
    assert type(op) is Operator
    assert op.state == Symbol("ph2_subclass_mode")
