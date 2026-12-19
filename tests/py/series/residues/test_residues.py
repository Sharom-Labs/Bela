"""residue against SymPy, on the cases of SymPy's
sympy/series/tests/test_residues.py and a few more."""

import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

PRELUDE = "x, z, a, s, k = symbols('x z a s k')"

CASES = [
    "residue(exp(z)/z**3, z, 0)",
    "residue(cos(x)/(x - 1)**2, x, 1)",
    "residue(gamma(x), x, -2)",
]


def run(M, expr):
    ns = public(M)
    exec(PRELUDE, ns)  # noqa: S102
    try:
        r = eval(expr, ns)
    except NotImplementedError as e:
        return f"NotImplementedError: {e}"
    return M.srepr(r)


@pytest.mark.parametrize("expr", CASES)
def test_same_as_sympy(expr, sympy_reference):
    case = ["residue", expr]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, expr))
    expected = json.loads(
        sympy_reference.expected(case, lambda: json.dumps(run(sympy, expr)))
    )
    assert got == expected
