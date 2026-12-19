"""PolyMatrix's ring, domain and gens, nested rings included, against
SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "PolyMatrix([[x, y]], ring=QQ[x, y]).ring",
    "PolyMatrix([[x, y]], ring=QQ[x][y]).ring",
    "PolyMatrix([[x, y]], ring=QQ[x][y]).ring == QQ[x][y]",
    "PolyMatrix([[x, y]], ring=QQ[x][y]).domain",
    "PolyMatrix([[x, y]], ring=QQ[x][y]).gens",
    "list(PolyMatrix([[x, y]], ring=QQ[x][y]))",
    "PolyMatrix([[x, y]], y).ring",
    "PolyMatrix([[x, y]], y) == PolyMatrix([[x, y]], ring=ZZ.frac_field(x)[y])",
    "PolyMatrix([[x, y]], ring='ZZ[x,y]').ring",
    "PolyMatrix([[x, 1]], ring='QQ[x]').ring",
    "PolyMatrix(ring=QQ[x, y]).ring",
    "PolyMatrix([Poly(y, x), 1]).ring",
]


def run(M, c):
    from importlib import import_module

    ns = public(M)
    # bela exports it from sympy_bela.polys; SymPy only from its submodule
    mod = "sympy_bela.polys" if M is sympy_bela else "sympy.polys.polymatrix"
    ns["PolyMatrix"] = import_module(mod).PolyMatrix
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return repr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def test_ground_domain_ring_is_rejected():
    # SymPy fails here with an incidental CoercionFailed/AttributeError.
    from sympy_bela.sympy.polys import PolyMatrix

    x = sympy_bela.Symbol("x")
    with pytest.raises(NotImplementedError, match="PolyMatrix over QQ"):
        PolyMatrix([[x, 1]], ring="QQ")
