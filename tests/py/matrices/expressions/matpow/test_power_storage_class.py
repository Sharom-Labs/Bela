"""An unevaluated power retains its original immutable storage class."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "kind",
    [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize("source", ["matrix**n", "MatPow(matrix,n).doit()"])
@pytest.mark.parametrize("integer", [False, True])
def test_power_storage_class(kind, source, integer):
    def run(module):
        ns = public(module)
        ns.update(
            n=module.Symbol("n", **({"integer": True} if integer else {})),
            matrix=getattr(module, kind)([[0, 1, 0], [-1, 0, 0], [0, 0, 0]]),
        )
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy)
