"""Recursive apart uses MatrixBase.applyfunc, not the matrix's tuple args."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "kind", ["Matrix", "ImmutableDenseMatrix", "ImmutableSparseMatrix"]
)
@pytest.mark.parametrize(
    "source",
    [
        "apart(matrix**n,n)",
        "Sum(matrix**n,(n,1,1)).doit()",
        "Sum(matrix**n,(n,1,4)).doit()",
        "Sum(matrix**n,(n,1,4)).doit(deep=False)",
    ],
)
def test_apart_recursive_matrix_threading(kind, source):
    def run(module):
        ns = public(module)
        ns.update(
            n=module.Symbol("n"),
            matrix=getattr(module, kind)([[0, 1, 0], [-1, 0, 0], [0, 0, 0]]),
        )
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (kind, source)
