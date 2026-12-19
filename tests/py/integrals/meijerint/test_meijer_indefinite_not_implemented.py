"""_eval_integral calls meijerint_indefinite under `except
NotImplementedError`: "Gammas partially over the strip" leaves h None and
the remaining methods run."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "integrate(sin(x)**3/x,x)",
    "integrate(sin(x)**3/x,(x,0,1))",
    "integrate(sin(x)**5/x,x)",
    "integrate(cos(x)**3/x,x)",
    "meijerint_indefinite(sin(x)**3/x,x)",
]


def run(M, src):
    import importlib

    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        meijerint_indefinite=importlib.import_module(
            M.__name__ + ".integrals.meijerint"
        ).meijerint_indefinite,
    )
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
