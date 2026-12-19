"""Eigenvector elimination uses the DomainMatrix sparse field pivot order."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Matrix([[0,0,-1],[1,0,-1],[0,1,0]])",
        "Matrix([[x,1,0],[0,x,0],[0,0,2]])",
        "Matrix([[0,1,0],[0,0,1],[x,1,0]])",
        "Matrix([[x*y*I,k+2**64+1,y/x],[5,q+12,1],[0,nan,5]])",
        "Matrix([[-1,x+zoo,3],[sin(n),besseli(EulerGamma,z),1],[-1,Abs(o),I]])",
    ],
)
def test_sparse_field_eigenvectors(source):
    def run(M):
        ns = public(M)
        ns.update(
            k=M.Symbol("k", integer=True),
            q=M.Symbol("q", rational=True),
            n=M.Symbol("n", negative=True),
            o=M.Symbol("o", odd=True),
        )
        try:
            return "ok", M.srepr(eval(source, ns).eigenvects())
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
