"""PH6 Linearizer spike: real state, callbacks, copy and pickle frontiers."""

import importlib
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def make(module, cls=None, solver="LU"):
    mechanics = importlib.import_module(module.__name__ + ".physics.mechanics")
    q, u = mechanics.dynamicsymbols("q u")
    cls = cls or mechanics.Linearizer
    return cls(
        [u],
        [-q.diff()],
        [0],
        [0],
        [0],
        [],
        [],
        [],
        [q],
        [u],
        [q],
        [],
        [u],
        [],
        linear_solver=solver,
    )


@pytest.mark.parametrize("protocol", range(6))
def test_pickle_failure_frontier(protocol):
    # The default local solver and dynamically created dims type are not
    # globally pickleable. A move must not turn that into a different failure.
    results = []
    for module in (sympy_bela, sympy):
        obj = make(module)
        try:
            pickle.dumps(obj, protocol)
        except (pickle.PickleError, AttributeError, TypeError) as exc:
            results.append(type(exc).__name__)
        else:
            results.append("ok")
    assert results[0] == results[1]
