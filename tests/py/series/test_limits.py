"""Bessel limits against SymPy that SymPy's own suite does not pin exactly:
the exact value of issue 7224's limit at 1 (upstream checks only evalf) and a
gruntz Bessel ratio. The other upstream limit cases run in the SymPy suite."""

import importlib
import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

# Module-level setup of each SymPy test file.
PRELUDES = {
    "test_gruntz": "x = Symbol('x', real=True)\nm = Symbol('m', real=True)\nrunslow = False",
    "test_limits": "x = Symbol('x')\ny = Symbol('y')\nz = Symbol('z')\nk = Symbol('k')\nn = Symbol('n', integer=True, positive=True)",
}

# (file, test, setup, expression)
CASES = [
    (
        "test_limits",
        "test_issue_7224",
        "expr = sqrt(x)*besseli(1, sqrt(8*x))",
        "limit(x*diff(expr, x, x)/expr, x, 1)",
    ),
    (
        "test_gruntz",
        "test_issue_7224",
        "",
        "gruntz(besseli(1, 2*sqrt(2)*sqrt(x + 1))/besseli(3, 2*sqrt(2)*sqrt(x + 1)), x, 0)",
    ),
]


def run(M, file, setup, expr):
    ns = public(M)
    G = importlib.import_module(f"{M.__name__}.series.gruntz")
    ns.update(
        {
            k: getattr(G, k)
            for k in ("compare", "mrv", "rewrite", "mrv_leadterm", "sign")
        }
    )
    exec(PRELUDES[file], ns)  # noqa: S102
    exec(setup, ns)  # noqa: S102
    r = eval(expr, ns)
    if isinstance(r, tuple):
        return tuple(M.srepr(t) if hasattr(t, "args") else repr(t) for t in r)
    return M.srepr(r) if hasattr(r, "args") else repr(r)


@pytest.mark.parametrize(
    "file, test, setup, expr", CASES, ids=[f"{c[1]}:{c[3]}" for c in CASES]
)
def test_same_as_sympy(file, test, setup, expr, sympy_reference):
    case = [file, test, setup, expr]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, file, setup, expr))
    encoded = sympy_reference.expected(
        case, lambda: json.dumps(run(sympy, file, setup, expr))
    )
    expected = json.loads(encoded)
    # run returns either a string or a flat tuple of strings; restore the
    # tuple after JSON round-tripping, preserving the original comparison.
    if isinstance(expected, list):
        expected = tuple(expected)
    assert got == expected
