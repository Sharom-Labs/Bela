"""Substituting an invalid derivative variable uses cached, fresh Dummies."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def substitutions(M, reverse=False):
    importlib.import_module(M.__name__ + ".core.cache").clear_cache()
    x = M.Symbol("x")
    f, g = M.Function("f"), M.Function("g")
    variable = f(x)
    orders = (2, 1) if reverse else (1, 2)
    derivatives = [M.Derivative(g(variable), (variable, n)) for n in orders]
    result = [d.subs(variable, x + 1) for d in derivatives]
    indices = [next(iter(e.atoms(M.Dummy))).dummy_index for e in result]
    repeated = derivatives[0].subs(variable, x + 1)
    repeated_index = next(iter(repeated.atoms(M.Dummy))).dummy_index
    # Clearing the cache must release the representative, rather than
    # synthesizing the same index from a hash of the inputs forever.
    importlib.import_module(M.__name__ + ".core.cache").clear_cache()
    fresh = derivatives[0].subs(variable, x + 1)
    fresh_index = next(iter(fresh.atoms(M.Dummy))).dummy_index
    return (
        indices[0] < indices[1],
        repeated_index == indices[0],
        fresh_index > indices[1],
        str(result[0] ** 2 + result[1]),
    )


@pytest.mark.parametrize("reverse", [False, True])
def test_derivative_substitution_dummy_order_matches_sympy(reverse):
    assert substitutions(sympy_bela, reverse) == substitutions(sympy, reverse)
