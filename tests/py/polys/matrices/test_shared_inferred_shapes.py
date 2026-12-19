"""Inference preserves parents; polynomial composition preserves result types."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_inferred_parent_identity(library):
    lib = import_compat(library)
    x, y = lib.symbols("x y")
    for module, name, exprs in (
        ("rings", "sring", [x + 2 * y, x**2 + 1]),
        ("fields", "sfield", [1 / (x + 1), (x + y) / (x - 1)]),
    ):
        constructor = getattr(
            importlib.import_module(library + ".polys." + module), name
        )
        parent, values = constructor(exprs)
        assert (
            all(value.ring is parent for value in values)
            if name == "sring"
            else all(value.field is parent for value in values)
        )
        assert [value.as_expr() for value in values] == exprs


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_polynomial_coupled_classes_and_zero(library):
    lib = import_compat(library)
    x = lib.Symbol("x")
    for cls in (lib.Poly, lib.PurePoly):
        f, g = cls(x**2 / 2 + lib.Rational(1, 3), x), cls(x + 1, x)
        p, q = f.rat_clear_denoms(g)
        assert type(p) is cls and type(q) is cls
        assert (
            p.as_expr() * g.as_expr() == q.as_expr() * f.as_expr()
            or lib.expand(p.as_expr() * g.as_expr() - q.as_expr() * f.as_expr()) == 0
        )
        assert cls(0, x).rat_clear_denoms(g)[0].is_zero
        assert cls(x**2 - 2, x).root(0) == -lib.sqrt(2)
