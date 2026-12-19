"""``PowerSet`` and ``Set.powerset()`` against SymPy: construction,
rewriting to and from ``FiniteSet``, membership, subsets, iteration,
properties and printing."""

import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "PowerSet(FiniteSet(1, 2))",
    "PowerSet(S.EmptySet)",
    "PowerSet(PowerSet(S.EmptySet))",
    "PowerSet(S.Reals)",
    "PowerSet(Interval(0, 1), evaluate=False)",
    "PowerSet(123)",
    "PowerSet({1, 2})",
    "PowerSet(FiniteSet(1, 2)).arg",
    "PowerSet(FiniteSet(1, 2)).rewrite(FiniteSet)",
    "PowerSet(FiniteSet(1, 2, 3)).rewrite(FiniteSet)",
    "PowerSet(S.EmptySet).rewrite(FiniteSet)",
    "PowerSet(S.Naturals).rewrite(FiniteSet)",
    "PowerSet(FiniteSet(x, y)).rewrite(FiniteSet)",
    "FiniteSet(S.EmptySet).rewrite(PowerSet)",
    "FiniteSet(S.EmptySet, FiniteSet(1), FiniteSet(2), FiniteSet(1, 2)).rewrite(PowerSet)",
    "FiniteSet(S.EmptySet, FiniteSet(1), FiniteSet(3), FiniteSet(1, 2)).rewrite(PowerSet)",
    "FiniteSet(1, 2, 3).rewrite(PowerSet)",
    "FiniteSet(1, 2).rewrite(PowerSet)",
    "FiniteSet().powerset()",
    "S.EmptySet.powerset()",
    "FiniteSet(1, 2).powerset()",
    "FiniteSet(3, 1, 2).powerset()",
    "FiniteSet(x, 1).powerset()",
    "Interval(0, 1).powerset()",
    "S.Integers.powerset()",
    "len(FiniteSet(1, 2).powerset())",
    "len(PowerSet(FiniteSet(1, 2, 3)))",
    "len(PowerSet(PowerSet(S.EmptySet, evaluate=False), evaluate=False))",
    "PowerSet(FiniteSet(1), evaluate=False).contains(2)",
    "PowerSet(FiniteSet(x), evaluate=False).contains(FiniteSet(1))",
    "PowerSet(FiniteSet(1, 2)).contains(FiniteSet(1))",
    "PowerSet(FiniteSet(1, 2)).contains(FiniteSet(3))",
    "PowerSet(S.Reals).contains(Interval(0, 1))",
    "PowerSet(S.Reals).contains(S.Complexes)",
    "FiniteSet(1) in PowerSet(FiniteSet(1, 2))",
    "S.Naturals in PowerSet(S.Integers)",
    "S.Rationals in PowerSet(S.Naturals)",
    "PowerSet(FiniteSet(1)).is_subset(PowerSet(FiniteSet(1, 2)))",
    "PowerSet(FiniteSet(1, 2)).is_subset(PowerSet(FiniteSet(2, 3)))",
    "PowerSet(FiniteSet(1, 2)).is_subset(S.Reals)",
    "PowerSet(S.Reals).is_empty",
    "PowerSet(S.Reals).is_finite_set",
    "PowerSet(FiniteSet(1, 2)).kind",
    "PowerSet(S.Reals).kind",
    "PowerSet(FiniteSet(1, 2)).free_symbols",
    "PowerSet(FiniteSet(x, 2)).subs(x, 1)",
    "str(PowerSet(FiniteSet(1, 2)))",
    "latex(PowerSet(FiniteSet(1, 2)))",
    "pretty(PowerSet(FiniteSet(1, 2)))",
    "pretty(PowerSet(FiniteSet(1, 2)), use_unicode=False)",
    "srepr(PowerSet(S.Reals))",
]


def run(M, c):
    ns = public(M)
    ns.update(S=M.S, x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, M.Basic):
        return M.srepr(v)
    return repr(v) if not isinstance(v, (set, frozenset)) else sorted(map(str, v))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize(
    "src",
    ["PowerSet(FiniteSet(1, 2, 3))", "PowerSet(S.Naturals)", "PowerSet(S.EmptySet)"],
)
def test_iteration(src):
    def first(M):
        s = eval(src, {"PowerSet": M.PowerSet, "FiniteSet": M.FiniteSet, "S": M.S})
        return [M.srepr(e) for e in itertools.islice(s, 12)]

    assert first(sympy_bela) == first(sympy)
