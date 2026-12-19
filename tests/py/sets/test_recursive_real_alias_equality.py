"""Direct intersection subset proofs restore 1.14's compound Reals forms."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("source", ["complement", "symmetric", "finite", "interval"])
@pytest.mark.parametrize("replacement", [False, True])
@pytest.mark.parametrize("operation", ["subset", "complement", "intersection"])
def test_recursive_real_alias_equality(source, replacement, operation):
    def run(module):
        module.core.cache.clear_cache()
        x = module.Symbol("x")
        iv = module.Interval(-module.oo, module.oo)
        base = iv if replacement else module.S.Reals
        if source == "complement":
            a = module.Complement(base, module.FiniteSet(x))
        elif source == "symmetric":
            a = module.SymmetricDifference(module.FiniteSet(x, x), base)
        elif source == "finite":
            a = module.FiniteSet(x, 0)
        else:
            a = module.Interval(-1, 0)
        if operation == "subset":
            return a.is_subset(iv)
        if operation == "complement":
            return module.srepr(module.Complement(a, iv))
        return module.srepr(module.Intersection(a, iv))

    reference = run(sympy)
    # A direct operand proof removes the empty difference without constructing
    # an intersection during a subset query. No master-result overlay is needed.
    assert run(sympy_bela) == reference, (source, replacement, operation)
