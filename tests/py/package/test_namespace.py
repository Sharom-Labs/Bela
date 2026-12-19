"""Contracts of the compatibility dialect and opt-in installer."""

import builtins
import importlib
import types

import pytest
import sympy
import sympy_bela.sympy as dialect


def public(module) -> set:
    return {n for n in dir(module) if not n.startswith("_")}


def test_dialect_all_is_sympys_in_sympys_order():
    have = set(dialect.__all__)
    assert dialect.__all__ == [n for n in sympy.__all__ if n in have]
    assert have <= set(dir(dialect))


def test_dialect_advertises_only_sympy_names():
    extra = {
        name
        for name in public(dialect) - public(sympy)
        if not (
            isinstance(getattr(dialect, name), types.ModuleType)
            and importlib.util.find_spec(f"sympy.{name}") is not None
        )
    }
    assert not extra


def test_star_import_keeps_builtins():
    ns: dict = {}
    exec("from sympy_bela.sympy import *", ns)  # noqa: S102
    assert ns.get("pow", builtins.pow) is builtins.pow
    assert eval("pow(2, 3, 5)", ns) == 3
    shadowed = {n for n in ns if hasattr(builtins, n) and n != "__builtins__"}
    ref: dict = {}
    exec("from sympy import *", ref)  # noqa: S102
    assert shadowed == {n for n in ref if hasattr(builtins, n) and n != "__builtins__"}
    # Existing star imports can use the compatibility subpackages too.
    point = ns["geometry"].Point
    assert point(0, 0).distance(point(3, 4)) == 5


@pytest.mark.parametrize(
    ("name", "module"),
    [
        ("Pi", "sympy_bela.sympy.core.numbers"),
        ("Zero", "sympy_bela.sympy.core.numbers"),
        ("Half", "sympy_bela.sympy.core.numbers"),
        ("fuzzy_and", "sympy_bela.sympy.core.logic"),
        ("Relational", "sympy_bela.sympy.core.relational"),
        ("is_eq", "sympy_bela.sympy.core.relational"),
        ("Application", "sympy_bela.sympy.core.function"),
        ("AssocOp", "sympy_bela.sympy.core.operations"),
        ("Singleton", "sympy_bela.sympy.core.singleton"),
        ("BooleanTrue", "sympy_bela.sympy.logic.boolalg"),
        ("NumberKind", "sympy_bela.sympy.core.kind"),
        ("Str", "sympy_bela.sympy.core.symbol"),
        (
            "TrigonometricFunction",
            "sympy_bela.sympy.functions.elementary.trigonometric",
        ),
        ("nc_simplify", "sympy_bela.sympy.simplify.simplify"),
        ("MatrixError", "sympy_bela.sympy.matrices.exceptions"),
    ],
)
def test_names_outside_sympys_root_stay_in_their_modules(name, module):
    assert not hasattr(dialect, name)
    assert hasattr(importlib.import_module(module), name)
    with pytest.raises(ImportError):
        exec(f"from sympy_bela.sympy import {name}", {})  # noqa: S102


def test_pi_is_exported_but_not_the_class():
    from sympy_bela.sympy import pi

    assert pi is dialect.S.Pi
    with pytest.raises(ImportError):
        from sympy_bela.sympy import Pi  # noqa: F401


@pytest.mark.parametrize(
    "package",
    ["functions", "matrices", "polys", "sets", "simplify", "solvers", "tensor"],
)
def test_subpackage_all_has_only_sympys_names(package):
    ours = importlib.import_module(f"sympy_bela.sympy.{package}")
    theirs = importlib.import_module(f"sympy.{package}")
    assert set(ours.__all__) <= set(theirs.__all__)


def test_engine_stats_coexists_with_dialect_statistics():
    from sympy_bela._engine import stats
    from sympy_bela.sympy.stats import Normal

    assert Normal("x", 0, 1).symbol.name == "x"
    x = dialect.Symbol("x")
    assert stats(x**2)["dag_nodes"] == 3
