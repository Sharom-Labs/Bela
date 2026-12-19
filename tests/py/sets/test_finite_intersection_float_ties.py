"""Finite intersection materializes Python sets before rebuilding remainders.

Equal-valued Floats with different precisions are distinct set elements;
their colliding numeric hashes make that traversal visible in srepr.
"""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("value", ["-2.5", "-0.25", "1.5", "2.5", "1.0"])
@pytest.mark.parametrize("precisions", [(15, 30), (30, 15), (30, 50), (10, 40)])
@pytest.mark.parametrize(
    "source",
    [
        "FiniteSet(a,b)",
        "Intersection(FiniteSet(x,0),FiniteSet(a,b))",
        "Complement(S.Integers,Intersection(FiniteSet(x,0),FiniteSet(a,b)))",
        "Intersection(FiniteSet(x,0),FiniteSet(a,b),S.Reals)",
    ],
)
@pytest.mark.parametrize("rational_symbol", [False, True])
def test_same_as_fresh_reference(value, precisions, source, rational_symbol):
    def run(M):
        importlib.import_module(M.__name__ + ".core.cache").clear_cache()
        ns = {
            name: getattr(M, name)
            for name in ("FiniteSet", "Intersection", "Complement", "S")
        }
        ns.update(
            x=M.Symbol("q", rational=True) if rational_symbol else M.Symbol("x"),
            a=M.Float(value, precisions[0]),
            b=M.Float(value, precisions[1]),
        )
        return M.srepr(eval(source, ns))

    assert run(sympy_bela) == run(sympy)
