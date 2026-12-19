"""The shared Add/Mul construction cache tells apart arguments that are
equal but differ in ``is_commutative``.

``Add(x/2, O(x**2))`` is commutative (``Add.flatten`` classifies the terms
without their Order terms) while ``Add._from_args`` of the same terms has
``fuzzy_and`` of theirs, None. They compare equal, but ``Mul`` distributes a
Rational only over the commutative one. A cache keyed on equality alone
returns whichever product was built first, so a result depended on the
operations before it (``loggamma(x).series(x).cancel()`` once gave
``(... + O(x**6))/360``). Each product must be what a fresh SymPy builds.
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


def _clear(module):
    __import__(module.__name__ + ".core.cache", fromlist=["clear_cache"]).clear_cache()


def _build(module, source, raw):
    ns = public(module)
    x, y = module.Symbol("x"), module.Symbol("y")
    ns.update(x=x, y=y)
    e = eval(source, ns)
    return module.Add._from_args(e.args) if raw else e


@pytest.mark.parametrize(
    "source",
    ["x/2 + O(x**2)", "x/3 + y/6 + O(x**3, x, y)", "log(x)/2 + O(x)", "x/2 + y"],
)
@pytest.mark.parametrize("factor", ["Rational(1, 2)", "Integer(3)", "y"])
@pytest.mark.parametrize("raw_first", [False, True])
def test_product_does_not_depend_on_earlier_equal_sum(
    source, factor, raw_first, sympy_reference
):
    def fresh(module, raw):
        _clear(module)
        s = _build(module, source, raw)
        c = eval(factor, public(module) | {"y": module.Symbol("y")})
        return module.srepr(module.Mul(c, s))

    expected = sympy_reference.expected_value(
        ("test_product_does_not_depend_on_earlier_equal_sum", source, factor),
        lambda: (fresh(sympy, False), fresh(sympy, True)),
    )
    _clear(sympy_bela)
    c = eval(factor, public(sympy_bela) | {"y": sympy_bela.Symbol("y")})
    first, second = (True, False) if raw_first else (False, True)
    got = {}
    for raw in (first, second):
        s = _build(sympy_bela, source, raw)
        got[raw] = sympy_bela.srepr(sympy_bela.Mul(c, s))
    assert (got[False], got[True]) == tuple(expected)
