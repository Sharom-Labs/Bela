"""``Tuple(..., sympify=False)`` against SymPy: a string argument stays a
Python ``str`` (as the plotting module's labels), printed as itself by
``str`` and quoted by ``srepr``; an object bela has no expression for (a
dict, a callable) is kept as itself, as the plotting functions'
``_plot_sympify`` needs."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "str(T)",
    "srepr(T)",
    "[type(a).__name__ for a in T.args]",
    "[type(a).__name__ for a in T[2].args]",
    "T[1]",
    "T == Tuple(x, 'a $', Tuple(x + 1, 'b', sympify=False), sympify=False)",
    "T.has(x)",
    "len(T)",
    "str(Tuple(x, 'y'))",
    "[type(a).__name__ for a in Tuple(x, 'y').args]",
    "[type(a).__name__ for a in Tuple(x, 'y', sympify=True).args]",
    'str(Tuple("it\'s", sympify=False))',
    "srepr(Tuple(\"it's\", 'q\"', sympify=False))",
    # raw objects bela has no expression for (a dict, a callable) stay
    # themselves, as the plotting functions' _plot_sympify relies on
    "str(Tuple(x, {'color': 'r'}, sympify=False))",
    "type(Tuple(x, {'color': 'r'}, sympify=False)).__name__",
    "type(Tuple(x, {'color': 'r'}, sympify=False)[1]).__name__",
    "str(Tuple(x, {'color': 'r'}, sympify=False)[1])",
    "(lambda d: Tuple(x, d, sympify=False)[1] is d)({'a': 1})",
    "(lambda d: Tuple(x, d, sympify=False).args[1] is d)({'a': 1})",
    "str((lambda d: (lambda t: (d.update(b=2), t[0])[1])(Tuple(d, sympify=False)))({'a': 1}))",
    "srepr(Tuple(x, {'color': 'r'}, sympify=False))",
    "len(Tuple(x, {'color': 'r'}, sympify=False))",
    "type(Tuple(1, 2.5, sympify=False)[0]).__name__",
    "str(Tuple(1, 2.5, sympify=False))",
    "(lambda f: Tuple(f, sympify=False)[0] is f)(len)",
    "str(Tuple(x, 'label', sympify=False))",
    "str(Tuple(x, {'color': 'r'}))",
    "[type(a).__name__ for a in _plot_sympify([(x, (x, 0, 1), 'lbl', {'c': 'r'})])]",
    "[str(a) for a in _plot_sympify([(x, (x, 0, 1), 'lbl', {'c': 'r'})])]",
    "[type(i).__name__ for i in _plot_sympify([(x, (x, 0, 1), {'c': 'r'})])[0]]",
]


def run(M, src):
    ns = public(M)
    x = M.Symbol("x")
    ns["x"] = x
    utils = import_module(M.__name__ + ".plotting.utils")
    ns["_plot_sympify"] = utils._plot_sympify
    ns["T"] = M.Tuple(x, "a $", M.Tuple(x + 1, "b", sympify=False), sympify=False)
    try:
        return eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_tuple_sympify_false_as_sympy(src, sympy_reference):
    want = sympy_reference.expected_value(("tuple-raw", src), lambda: run(sympy, src))
    assert run(sympy_bela, src) == want
