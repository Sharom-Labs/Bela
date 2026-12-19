"""``Set.kind`` (``SetKind``) and ``Tuple.kind`` (``TupleKind``) against
SymPy, for every set class and for unevaluated set operations."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Interval(1, 2).kind",
    "Interval(1, 2).kind.element_kind",
    "FiniteSet(1, 2).kind",
    "FiniteSet().kind",
    "FiniteSet(1, Matrix([1, 2])).kind",
    "FiniteSet(FiniteSet(1), FiniteSet(2)).kind",
    "FiniteSet((1, 2), (3, 4)).kind",
    "FiniteSet(x, Eq(x, 1)).kind",
    "S.EmptySet.kind",
    "S.UniversalSet.kind",
    "S.Reals.kind",
    "S.Naturals.kind",
    "S.Naturals0.kind",
    "S.Integers.kind",
    "S.Rationals.kind",
    "S.Complexes.kind",
    "Range(3).kind",
    "Range(0).kind",
    "Set(1).kind",
    "Union(FiniteSet(Matrix([1, 2])), Interval(1, 2)).kind",
    "Union(Interval(1, 2), Interval(4, 7)).kind",
    "Union(FiniteSet(1), S.EmptySet, evaluate=False).kind",
    "Union(FiniteSet(1), S.UniversalSet, evaluate=False).kind",
    "Intersection(FiniteSet(1), S.UniversalSet, evaluate=False).kind",
    "Intersection(FiniteSet(1), S.EmptySet, evaluate=False).kind",
    "Intersection(Interval(x, y), FiniteSet(Matrix([1])), evaluate=False).kind",
    "Complement(S.UniversalSet, FiniteSet(1, 2), evaluate=False).kind",
    "Complement(S.EmptySet, FiniteSet(1, 2), evaluate=False).kind",
    "SymmetricDifference(Interval(1, 2), FiniteSet(5), evaluate=False).kind",
    "DisjointUnion(FiniteSet(1, 2, 3), Interval(0, 5)).kind",
    "ProductSet(Interval(1, 2), FiniteSet(Matrix([1, 2]))).kind",
    "ProductSet().kind",
    "ProductSet(Interval(1, 2)).kind",
    "ConditionSet(x, Eq(sin(x), 0), Interval(0, 2*pi)).kind",
    "ConditionSet(x, x < 0).kind",
    "ImageSet(Lambda(x, x**2), Interval(1, 4)).kind",
    "ImageSet(Lambda(x, Tuple(x, x)), S.Reals).kind",
    "ComplexRegion(Interval(2, 3)*Interval(4, 6)).kind",
    "ComplexRegion(Interval(0, 1)*Interval(0, pi), polar=True).kind",
    "Tuple(1, 2).kind",
    "Tuple().kind",
    "Tuple(1, Matrix([1])).kind",
    "Tuple(Tuple(1), Interval(0, 1)).kind",
    "Tuple(1, 2).kind.element_kind",
]


def run(M, c):
    ns = public(M)
    ns.update(S=M.S, x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        return repr(eval(c, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
