"""`sympy.printing.rust.TypeCast`: its arguments, `explicit` flag and
precedence, and the facts it shares with its expression
(`self._assumptions = expr._assumptions`), against SymPy."""

import importlib
import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

FACTS = ["integer", "positive", "real", "commutative", "zero", "finite", "even"]
EXPRS = ["x", "n", "n + 1", "2*n", "x + n", "pi"]
_fresh = itertools.count()


def run(M, expr, type_name, first):
    rust = importlib.import_module(M.__name__ + ".printing.rust")
    ast = importlib.import_module(M.__name__ + ".codegen.ast")
    # Fresh names: SymPy's answers depend on what its caches already know.
    k = next(_fresh)
    ns = {
        "x": M.Symbol(f"x_tc{k}"),
        "n": M.Symbol(f"n_tc{k}", integer=True, positive=True),
        "pi": M.pi,
    }
    e = eval(expr, ns)
    if first:
        getattr(e, f"is_{first}")
    t = rust.TypeCast(e, getattr(ast, type_name))
    return (
        M.srepr(t).replace(f"_tc{k}", ""),
        t.explicit,
        getattr(t, "precedence", None),
        [getattr(t, f"is_{f}") for f in FACTS],
        t.func(*t.args) == t,
        t.expr == e,
    )


@pytest.mark.parametrize("first", [None, "positive"])
@pytest.mark.parametrize("type_name", ["real", "integer"])
@pytest.mark.parametrize("expr", EXPRS)
def test_same_as_sympy(expr, type_name, first):
    assert run(sympy_bela, expr, type_name, first) == run(sympy, expr, type_name, first)
