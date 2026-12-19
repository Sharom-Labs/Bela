"""Native constructor/argument crossings preserve ordering and object semantics."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "source",
    [
        "Add(z, x, y)",
        "Mul(z, x, y)",
        "Add(z, x, y, evaluate=False)",
        "Mul(z, x, y, evaluate=False)",
        "Mul(B, x, A)",
        "Mul(B, A, x, evaluate=False)",
        "Pow(x, y)",
        "sin(x + y)",
        "Tuple(z, x, y)",
        "Basic()",
        "Basic(x, y)",
        "Expr()",
        "Expr(x, y)",
        "Basic(1, 2)",
        "Expr(1, 2)",
    ],
)
def test_args_match_sympy(source):
    def build(engine):
        ns = vars(engine).copy()
        ns.update(zip(("x", "y", "z"), engine.symbols("x y z")))
        ns.update(zip(("A", "B"), engine.symbols("A B", commutative=False)))
        return eval(source, ns)

    actual, expected = build(sympy_bela), build(sympy)
    for _ in range(3):
        assert isinstance(actual.args, tuple)
        assert tuple(map(str, actual.args)) == tuple(map(str, expected.args))
        kwargs = {"evaluate": False} if "evaluate=False" in source else {}
        assert actual.func(*actual.args, **kwargs) == actual


def test_basic_freshness_and_own_slots():
    class Slotted(sympy_bela.Basic):
        __slots__ = ("label",)

    x = sympy_bela.Symbol("x")
    first, second = Slotted(x), Slotted(x)
    assert first is not second
    assert first == second
    first.label, second.label = "first", "second"
    assert first.label == "first" and second.label == "second"
    assert first.args[0] is x
    assert sympy_bela.Basic(x) is not sympy_bela.Basic(x)


def test_coordinate_system_args_remain_public_subset():
    from sympy.vector import CoordSys3D as Reference
    from sympy_bela.sympy.vector import CoordSys3D as Native

    for factory in (Native, Reference):
        root = factory("R")
        child = root.locate_new("C", root.i)
        assert len(root.args) == 2
        assert len(child.args) == 3
        assert child.func(*child.args) == child
