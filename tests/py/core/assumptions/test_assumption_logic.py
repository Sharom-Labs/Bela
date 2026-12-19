"""The assumption-logic API is distinct from symbolic Boolean algebra."""

import pickle

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.core import logic


def test_labels_remain_strings_and_are_not_parsed():
    labels = ["a+b", "foo(", "None", "x**2", "α"]
    expr = logic.And(*labels)
    assert set(expr.args) == set(labels)
    assert all(isinstance(arg, str) for arg in expr.args)
    assert not isinstance(expr, sympy_bela.Basic)
    assert logic.And is not sympy_bela.And
    assert logic.Not(True) is False
    assert logic.Not(False) is True
    assert pickle.loads(pickle.dumps(expr)) == expr


@pytest.mark.parametrize("cls", [logic.And, logic.Or])
def test_large_flattening_duplicates_and_complements(cls):
    labels = [f"label_{i}" for i in range(2000)]
    expr = cls(*(cls(*labels[i : i + 10]) for i in range(0, len(labels), 10)))
    assert set(expr.args) == set(labels)
    assert cls(expr, expr) == expr
    assert cls(expr, logic.Not(labels[-1])) is cls.op_x_notx


@pytest.mark.parametrize("name", ["fuzzy_and", "fuzzy_or", "fuzzy_xor", "fuzzy_nand"])
def test_fuzzy_truth_tables(name):
    import importlib
    import itertools

    actual = getattr(logic, name)
    expected = getattr(importlib.import_module("sympy.core.logic"), name)
    for length in range(5):
        for values in itertools.product([True, False, None, 0, 1, 2], repeat=length):
            assert actual(iter(values)) is expected(iter(values))
