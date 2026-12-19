"""Boolean classes' declared normal forms and `eval` classmethods, against SymPy."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from relational_display import assert_relational_display


@pytest.mark.parametrize(
    "owner,method,text",
    [
        ("And", "to_anf", "And(x,Or(y,z))"),
        ("Or", "to_anf", "Or(x,And(y,z))"),
        ("Not", "to_anf", "Not(And(x,y))"),
        ("Not", "to_nnf", "Not(And(x,y))"),
        ("Equivalent", "to_anf", "Equivalent(x,y,z)"),
        ("Equivalent", "to_nnf", "Equivalent(x,y,z)"),
        ("Implies", "to_anf", "Implies(x,Or(y,z))"),
        ("Implies", "to_nnf", "Implies(x,Or(y,z))"),
        ("ITE", "to_nnf", "ITE(x,y,z)"),
        ("Xor", "to_nnf", "Xor(x,y,z)"),
    ],
)
@pytest.mark.parametrize("flag", [False, True])
def test_declared_normal_form(owner, method, text, flag):
    def result(lib):
        obj = lib.sympify(text)
        return str(getattr(getattr(lib, owner), method)(obj, flag))

    assert result(sr) == result(sp)


@pytest.mark.parametrize(
    "owner,args",
    [
        ("Not", ("x",)),
        ("Not", ("Not(x)",)),
        ("Not", ("2",)),
        ("Not", ("Eq(x,y)",)),
        ("Implies", ("x", "y")),
        ("Implies", ("x<1", "y<2")),
        ("Implies", ("x<1", "x>=1")),
        ("Implies", ("true", "x")),
        ("ITE", ("x", "y", "z")),
        ("ITE", ("x", "true", "false")),
        ("ITE", ("x", "false", "true")),
        ("ITE", ("x", "y", "y")),
        ("Exclusive", ("x", "y", "z")),
        ("Nand", ("x", "y")),
        ("Nor", ("x", "y")),
        ("Xnor", ("x", "y", "z")),
    ],
)
def test_eval(owner, args):
    def result(lib):
        module = importlib.import_module(f"{lib.__name__}.logic.boolalg")
        value = getattr(module, owner).eval(*(lib.sympify(s) for s in args))
        return None if value is None else str(value)

    assert_relational_display(result(sr), result(sp))


@pytest.mark.parametrize("condition", [False, True])
def test_ite_raw_bool(condition):
    def result(lib):
        x, y = lib.symbols("x y")
        return str(lib.ITE.eval(condition, x, y))

    assert result(sr) == result(sp)


def test_ite_preserves_branch_values():
    marker = object()
    assert sr.ITE.eval(sr.true, marker, None) is marker
    assert sr.ITE.eval(sr.false, None, marker) is marker


def test_univariate():
    sb = importlib.import_module("sympy_bela.sympy.logic.boolalg")
    pb = importlib.import_module("sympy.logic.boolalg")
    x = sr.Symbol("x")
    px = sp.Symbol("x")
    assert_relational_display(
        str(sb.simplify_univariate((x > 0) & (x < 2))),
        str(pb.simplify_univariate((px > 0) & (px < 2))),
    )
