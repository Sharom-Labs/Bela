"""An inexact zero is retained during matrix domain inference."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("precision", [5, 30, 60])
@pytest.mark.parametrize(
    "entries", ["[[z]]", "[[0,0],[0,z]]", "[[0,z],[0,2]]", "[[0,0,2],[2,z,0],[1,1,0]]"]
)
@pytest.mark.parametrize("kind", ["Matrix", "SparseMatrix", "ImmutableMatrix"])
@pytest.mark.parametrize("operation", ["M.charpoly(lamda).as_expr()", "M.inv()"])
def test_float_zero_matrix_domain(precision, entries, kind, operation):
    def run(module):
        ns = public(module)
        ns.update(z=module.Float("-0.0", precision), lamda=module.Symbol("lamda"))
        ns["M"] = getattr(module, kind)(eval(entries, ns))
        try:
            return module.srepr(eval(operation, ns))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
