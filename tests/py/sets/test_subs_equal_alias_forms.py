"""Basic._subs must distinguish equality from _aresame of alias trees."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("point", [-1, 0, 1])
def test_subs_equal_real_alias_forms(reverse, point):
    def run(module):
        module.core.cache.clear_cache()
        x, z = module.symbols("x z")
        a = module.Complement(module.FiniteSet(x), module.S.Reals)
        b = module.Complement(
            module.FiniteSet(x), module.Interval(-module.oo, module.oo)
        )
        f = module.Tuple(a, b) if reverse else module.Tuple(b, a)
        return module.srepr(f.subs(z, point))

    assert run(sympy_bela) == run(sympy)


def test_nested_symmetric_difference_unused_substitution():
    def run(module):
        module.core.cache.clear_cache()
        x, z = module.symbols("x z")
        f = module.SymmetricDifference(
            module.SymmetricDifference(module.S.Reals, module.FiniteSet(0, x)),
            module.Interval(-1, 0),
        )
        return module.srepr(f.subs(z, 0))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("reverse", [False, True])
def test_subs_equal_bound_variable_forms(reverse):
    def run(module):
        module.core.cache.clear_cache()
        x, y, z = module.symbols("x y z")
        a = module.Subs(module.sin(x), x, 1)
        b = module.Subs(module.sin(y), y, 1)
        f = module.Tuple(a, b) if reverse else module.Tuple(b, a)
        return module.srepr(f.subs(z, 0))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("kind", ["subs", "reals", "complement", "given_symbol"])
def test_subs_old_requires_same_class_and_argument_tree(kind):
    def run(module):
        module.core.cache.clear_cache()
        x, y = module.symbols("x y")
        if kind == "subs":
            a = module.Subs(module.sin(x), x, 1)
            b = module.Subs(module.sin(y), y, 1)
        elif kind == "reals":
            a = module.S.Reals
            b = module.Interval(-module.oo, module.oo)
        elif kind == "complement":
            a = module.Complement(module.FiniteSet(x), module.S.Reals)
            b = module.Complement(
                module.FiniteSet(x), module.Interval(-module.oo, module.oo)
            )
        else:
            a = module.Symbol("x", integer=True)
            b = module.Symbol("x", integer=True, real=True)
        return module.srepr(a.subs(b, 0))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("order", [0, 1, 2, 3])
def test_subs_reals_leaf_keeps_its_own_key(order):
    # The _subs cache is typed: Reals and Interval(-oo, oo) are equal, but
    # only sets containing them share a key, never the two leaves.
    def run(module):
        module.core.cache.clear_cache()
        x, z = module.symbols("x z")
        reals, line = module.S.Reals, module.Interval(-module.oo, module.oo)
        parts = [
            module.Complement(module.FiniteSet(x), line),
            module.Complement(reals, module.FiniteSet(x)),
            module.Complement(module.FiniteSet(x), reals),
            module.Union(line, module.FiniteSet(x, evaluate=False), evaluate=False),
        ]
        parts = parts[order:] + parts[:order]
        return module.srepr(module.Tuple(*parts).subs(z, 0))

    assert run(sympy_bela) == run(sympy)


def test_symmetric_difference_unused_float_substitution():
    def run(module):
        module.core.cache.clear_cache()
        y, k = module.Symbol("y"), module.Symbol("k", integer=True)
        a = module.SymmetricDifference(
            module.Interval(-3, 2, False, True), module.FiniteSet(2**64 + 1)
        )
        b = module.SymmetricDifference(module.S.Reals, module.FiniteSet(y))
        return module.srepr(module.SymmetricDifference(a, b).subs(k, 1.0))

    assert run(sympy_bela) == run(sympy)
