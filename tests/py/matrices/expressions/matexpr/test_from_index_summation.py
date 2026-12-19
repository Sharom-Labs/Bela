"""``MatrixExpr.from_index_summation`` against SymPy."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    ("Sum(A[i, j]*B[j, k], (j, 0, N-1))", None, None),
    ("Sum(A[j, i]*B[j, k], (j, 0, N-1))", None, None),
    ("Sum(A[i, j]*B[k, j]*A[l, k], (j, 0, N-1), (k, 0, N-1))", None, None),
    ("Sum(A[i, j]*B[j, k], (j, 0, N-1))", "k", None),
    ("Sum(A[i, j]*B[j, k], (j, 0, N-1))", "i", "k"),
    ("Sum(A[i, j]*B[j, k], (j, 0, N-1))", "i", None),
    ("Sum(A[i, j]*B[j, k], (j, 0, N-1))", "k", "i"),
    ("A[i, j] + B[i, j]", None, None),
    ("A[i, j]*x", None, None),
    ("(A*B)[i, j]", None, None),
    ("A[i, j]", "j", None),
    ("x", None, None),
]


def run(mod, expr, first, last):
    m = import_module(mod)
    ns = {
        "Sum": m.Sum,
        "N": m.Symbol("N"),
        "x": m.Symbol("x"),
        **{n: m.Symbol(n) for n in "ijkl"},
    }
    ns["A"] = m.MatrixSymbol("A", ns["N"], ns["N"])
    ns["B"] = m.MatrixSymbol("B", ns["N"], ns["N"])
    try:
        e = eval(expr, ns)
        r = m.MatrixExpr.from_index_summation(
            e,
            None if first is None else ns[first],
            None if last is None else ns[last],
        )
    except Exception as ex:  # noqa: BLE001
        return ("err", type(ex).__name__, str(ex))
    return ("ok", m.srepr(r))


@pytest.mark.parametrize(("expr", "first", "last"), CASES)
def test_matches_sympy(expr, first, last, sympy_reference):
    expected = sympy_reference.expected_value(
        ("from_index_summation", expr, first, last),
        lambda: run(sympy.__name__, expr, first, last),
    )
    assert run(sympy_bela.__name__, expr, first, last) == expected
