"""Live contracts for remaining lane-B object-model call sites."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import builtins
import copy
import gc
import importlib
import pickle
import types
import weakref

import pytest
from sympy import Basic, Matrix, Rational
from sympy.stats import DiscreteMarkovChain
from sympy.stats.frv import FinitePSpace


@pytest.mark.parametrize("started", [False, True])
def test_markov_sample_generator_owner_cycle_collects(started):
    owner = DiscreteMarkovChain("X", [0, 1], Matrix.eye(2))
    iterator = owner.sample()
    assert type(iterator) is types.GeneratorType
    if started:
        assert next(iterator) in (0, 1)
    owner.iterator = iterator
    reference = weakref.ref(owner)
    del owner, iterator
    gc.collect()
    assert reference() is None


def test_markov_sample_is_lazy_and_rejects_transfer():
    events = []

    class Probe(DiscreteMarkovChain):
        @property
        def transition_probabilities(self):
            events.append("matrix")
            return Matrix.eye(2)

    owner = Probe("X", [0, 1], Matrix.eye(2))
    iterator = owner.sample()
    assert events == []
    assert next(iterator) in (0, 1)
    assert events == ["matrix", "matrix"]
    for copier in (copy.copy, copy.deepcopy):
        with pytest.raises(TypeError, match="cannot pickle 'generator' object"):
            copier(iterator)
    for protocol in range(6):
        with pytest.raises(TypeError, match="cannot pickle 'generator' object"):
            pickle.dumps(iterator, protocol)
    iterator.close()


def test_finite_pspace_sorted_cdf_passes_an_actual_local_function(monkeypatch):
    module = importlib.import_module("sympy.stats.frv")
    captured = []

    class Probe(FinitePSpace):
        def compute_cdf(self, expr):
            return {2: 1, 1: Rational(1, 2)}

    def sorted_spy(items, *, key):
        captured.append(key)
        return builtins.sorted(items, key=key)

    monkeypatch.setattr(module, "sorted", sorted_spy, raising=False)
    owner = Basic.__new__(Probe)
    assert owner.sorted_cdf(0) == [(1, Rational(1, 2)), (2, 1)]
    assert len(captured) == 1
    key = captured[0]
    assert type(key) is types.FunctionType
    assert key.__name__ == "<lambda>"
    assert key.__qualname__ == "FinitePSpace.sorted_cdf.<locals>.<lambda>"
    assert key.__closure__ is None
    assert key(("ignored", 9)) == 9
    assert copy.copy(key) is key and copy.deepcopy(key) is key
    for protocol in range(6):
        with pytest.raises((AttributeError, pickle.PicklingError)):
            pickle.dumps(key, protocol)


def test_tensor_data_evaluator_reduce_receives_actual_local_function(monkeypatch):
    module = importlib.import_module("sympy.tensor.tensor")
    captured = []

    def reduce_spy(function, values):
        captured.append(function)
        from functools import reduce

        return reduce(function, values)

    monkeypatch.setattr(module, "reduce", reduce_spy)
    key = Basic.__new__(module.TensAdd, 1, 2)
    evaluator = module._TensorDataLazyEvaluator()
    assert evaluator._get(key) == 3
    assert len(captured) == 1
    function = captured[0]
    assert type(function) is types.FunctionType
    assert function.__name__ == "<lambda>"
    assert function.__qualname__ == "_TensorDataLazyEvaluator._get.<locals>.<lambda>"
    assert function.__closure__ is None
    assert function(4, 5) == 9
    assert copy.copy(function) is function and copy.deepcopy(function) is function
    for protocol in range(6):
        with pytest.raises((AttributeError, pickle.PicklingError)):
            pickle.dumps(function, protocol)
