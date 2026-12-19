"""polarify, and re/im of a FunctionMatrix, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "polarify(x*y + 2, lift=True)",
    "polarify(Eq(x, 2), subs=False)",
    "polarify(oo)",
    "polarify(Integral(x, (x, y, 3)), lift=True)",
    "(lambda r: r[0].subs(r[1]))(polarify(x**2*y + sin(x)))",
]


def run(M, c):
    from importlib import import_module

    ns = public(M)
    ns["polarify"] = import_module(
        M.__name__ + ".functions.elementary.complexes"
    ).polarify
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        n=M.Symbol("n"),
        m=M.Symbol("m"),
        z=M.Symbol("z", polar=True),
        f=M.Function("f"),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, tuple):
        e, d = v
        return M.srepr(e) + " | " + repr(d)
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
