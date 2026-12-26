"""singularityintegrate and integrate of SingularityFunction terms
(indefinite and definite, where meijerint_definite gives up): against
SymPy."""

import pytest
import sympy
import sympy.integrals.singularityfunctions
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.integrals.singularityfunctions as _bela_sympy_integrals_singularityfunctions  # noqa: F401 - load the submodule
import verified_sympy_bugs
from module_namespace import public

CASES = [
    "singularityintegrate(SingularityFunction(x, a, n), x)",
    "integrate(SingularityFunction(x, 0, -1), (x, 0, oo))",
    "integrate(x*SingularityFunction(x, 2, 1), x)",
]


def run(M, src):
    ns = public(M)
    ns["singularityintegrate"] = M.integrals.singularityfunctions.singularityintegrate
    x, y, a, n = M.symbols("x y a n")
    ns.update(x=x, y=y, a=a, n=n, f=M.Function("f"))
    try:
        r = eval(src, ns)
        return None if r is None else M.srepr(r)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_singularity(src):
    expected, actual = run(sympy, src), run(sympy_bela, src)
    # docs/known-differences/definite-integrals-jump-between-the-ends.md
    expected = verified_sympy_bugs.replaced(("test_singularity", src), expected, actual)
    assert actual == expected


def test_singularity_series_truncates_at_requested_order():
    s = sympy_bela
    x = s.Symbol("x", real=True)
    active = s.SingularityFunction(x, -1, 2)
    assert (x**2 + active).nseries(x, n=6).removeO().expand() == 1 + 2*x + 2*x**2
