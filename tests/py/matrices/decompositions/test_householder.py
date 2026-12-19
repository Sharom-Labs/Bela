"""Householder reductions (``bidiagonalize``, ``bidiagonal_decomposition``,
``upper_hessenberg_decomposition``) and the singular value decomposition:
against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Matrix([[3, 4], [1, 2]]).bidiagonalize()",
    "Matrix([[3, 4], [1, 2]]).bidiagonal_decomposition()",
    "Matrix([[3, 4], [1, 2]]).bidiagonalize(upper=False)",
    "Matrix([[3, 4], [0, 2]]).bidiagonalize()",
    "Matrix([[1, 2], [3, 4]]).upper_hessenberg_decomposition()",
    "Matrix([[1, 2, 10], [8, 2, 5], [3, 12, 34]]).upper_hessenberg_decomposition()",
    "Matrix([[1, 0, 0], [0, 2, 0], [0, 0, 3]]).upper_hessenberg_decomposition()",
    "Matrix([[1, 2], [2, 1]]).singular_value_decomposition()",
    "ImmutableMatrix([[3, 4], [1, 2]]).bidiagonalize()",
    "Matrix([[3, 4], [1, 2]]).bidiagonalize(upper=1)",
    "Matrix([[1, 2, 3]]).upper_hessenberg_decomposition()",
]


def run(M, src):
    ns = public(M)
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, tuple):
        return tuple((type(m).__name__, M.srepr(m)) for m in v)
    return type(v).__name__, M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_householder(src):
    assert run(sympy_bela, src) == run(sympy, src)
