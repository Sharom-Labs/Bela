"""``DFT``/``IDFT`` and the factorization factors (``LofLU``, ``QofQR``,
...): against SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "str(DFT(3))",
    "latex(DFT(3))",
    "latex(IDFT(n))",
    "srepr(DFT(3))",
    "DFT(3).as_explicit()",
    "IDFT(2).as_explicit()",
    "DFT(3).inverse()",
    "Inverse(IDFT(4)).doit()",
    "DFT(n).shape",
    "DFT(n)[1, 2]",
    "DFT(-1)",
    "DFT(2.5)",
    "(DFT(2)*IDFT(2)).doit()",
    "ask(Q.unitary(DFT(n)))",
    "ask(Q.unitary(IDFT(n)))",
    "ask(Q.complex_elements(DFT(n)))",
    "[f.shape for f in lu(X)]",
    "[ask(Q.lower_triangular(f)) for f in lu(X)]",
    "[ask(Q.upper_triangular(f)) for f in lu(X)]",
    "[ask(Q.orthogonal(f)) for f in qr(X)]",
    "[ask(Q.diagonal(f)) for f in svd(X)]",
    "[ask(Q.orthogonal(f)) for f in svd(X)]",
    "[ask(Q.diagonal(f)) for f in eig(X)]",
    "ask(Q.lower_triangular(LofCholesky(X)))",
    "ask(Q.upper_triangular(UofCholesky(X)))",
    "LofLU(X).arg",
    "str(QofQR(X))",
    "srepr(SofSVD(X))",
    "LofLU(X).func(*LofLU(X).args) == LofLU(X)",
    "LofLU(X)*X",
    "LofLU(X)[0, 0]",
]


def run(M, src):
    ns = public(M)
    for mod in ("fourier", "factorizations"):
        m = importlib.import_module(f"{M.__name__}.matrices.expressions.{mod}")
        ns.update(public(m))
    ns.update(
        n=M.Symbol("n", integer=True, positive=True),
        X=M.MatrixSymbol("X", 3, 3),
    )
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return M.srepr(v) if isinstance(v, M.Basic) else repr(v)


@pytest.mark.parametrize("src", CASES)
def test_fourier_factorizations(src):
    assert run(sympy_bela, src) == run(sympy, src)
