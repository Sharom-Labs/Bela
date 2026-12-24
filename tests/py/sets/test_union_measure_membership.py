"""Union.measure's sets-of-sets use symbolic membership, not index identity."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Union(Interval(-oo,x),Interval(-oo,0))",
        "Union(Interval(-oo,r),Interval(-oo,0))",
        "Union(Interval(-oo,p),Interval(-oo,0))",
        "Union(Interval(-oo,x),Interval(-oo,0),evaluate=False)",
        "Union(Interval(0,x),Interval(0,1),evaluate=False)",
        "Union(Interval(-oo,0),Interval(0,oo),evaluate=False)",
        "Union(Interval(-oo,1),Interval(-1,oo),evaluate=False)",
        "Union(Interval(0,2),Interval(1,3),evaluate=False)",
        "Union(Interval(0,2),Interval(1,3),Interval(2,4),evaluate=False)",
        "Union(Interval(0,1),Interval(2,3),Interval(4,5),evaluate=False)",
        "Union(Interval(0,1),FiniteSet(1,2),evaluate=False)",
        "Union(FiniteSet(1),FiniteSet(2),evaluate=False)",
        "Union(Interval(0,1),EmptySet,evaluate=False)",
        "Union(FiniteSet(1),ProductSet(FiniteSet(1),FiniteSet(2)),evaluate=False)",
        "Union(FiniteSet(1),ProductSet(FiniteSet(1),Interval(0,1)),evaluate=False)",
        "Union(FiniteSet(1),ProductSet(FiniteSet(1),Interval(0,Float(1))),evaluate=False)",
    ],
)
def test_union_measure_membership(source):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            r=module.Symbol("r", real=True),
            p=module.Symbol("p", positive=True),
        )
        try:
            result = eval(source, ns).measure
            return "ok", type(result).__name__, module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    actual, expected = run(sympy_bela), run(sympy)
    if expected == ("err", "TypeError"):
        # SymPy wants to know whether the intervals are equal. The measure
        # doesn't depend on it, and fails for the intersection instead.
        assert actual == ("err", "NotImplementedError"), source
        return
    assert actual == expected, source
