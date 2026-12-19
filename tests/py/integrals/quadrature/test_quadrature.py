"""sympy.integrals.quadrature: the points and weights of every Gaussian
rule, compared with SymPy as printed strings and srepr (precision
included)."""

import pytest
import sympy
import sympy.integrals.quadrature
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.integrals.quadrature as _bela_sympy_integrals_quadrature  # noqa: F401 - load the submodule

CASES = [
    "gauss_legendre(4, 10)",
    "gauss_legendre(5, 30)",
    "gauss_laguerre(3, 12)",
    "gauss_hermite(4, 15)",
    "gauss_hermite(5, 20)",
    "gauss_gen_laguerre(3, -S.Half, 10)",
    "gauss_gen_laguerre(2, S(2), 15)",
    "gauss_chebyshev_t(3, 12)",
    "gauss_chebyshev_u(4, 12)",
    "gauss_jacobi(3, S.Half, -S.Half, 10)",
    "gauss_jacobi(4, S(1), S(2), 15)",
    "gauss_lobatto(3, 10)",
    "gauss_lobatto(5, 15)",
]


def run(M, src):
    q = M.integrals.quadrature
    ns = {k: getattr(q, k) for k in dir(q) if k.startswith("gauss_")}
    ns["S"] = M.S
    try:
        xi, w = eval(src, ns)
        return [repr(type(v).__name__) + M.srepr(v) for v in xi + w]
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_quadrature(src):
    assert run(sympy_bela, src) == run(sympy, src)
