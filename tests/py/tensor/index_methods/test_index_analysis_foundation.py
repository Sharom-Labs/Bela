"""Exact recursive contraction structures against independently run SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from ..indexed.test_indexed_foundation import evaluate

EXPRESSIONS = [
    "0",
    "1",
    "x",
    "x+y",
    "Idx('q')",
    "Function('f')(Idx('q'))*Idx('r')",
    "A[i,j]",
    "A[i,i]",
    "A[i,i,i]",
    "A[1,1]",
    "A[i,j,j]",
    "A[i]*B[j]",
    "A[i]*B[i]",
    "A[i,j]*B[j,k]",
    "A[i,j]*B[j,j]",
    "x+A[i]",
    "A[i]+B[j]",
    "A[i]+B[i]",
    "A[i]+B[j,j]",
    "A[i]*B[j]*(A[j]+B[k]*A[j,k])",
    "A[i,i]*B[j,j]",
    "A[i,j,i,j]",
    "A[i,j]*B[i,j]",
    "A[i,j]+A[i,j]*B[k,k]",
    "A[i]**2",
    "A[i]**B[i]",
    "A[i,j]**B[j,k]",
    "2**A[i]",
    "exp(A[i])",
    "(A[i]*B[i])**(A[j]*B[j])",
    "(A[i,i]+B[j,j])**2",
    "Function('f')(A[i],B[i])",
    "sin(A[i]*B[i])",
    "exp(A[i,i])",
    "Function('f')(A[i]*B[i],A[j,j])",
    "(A[i,i]+B[j,j])*A[k,k]",
    "A[i]*(B[j,j]+A[k]*B[k])",
    "Piecewise((A[i],x>0),(B[j],True))",
]


@pytest.mark.parametrize("expression", EXPRESSIONS)
@pytest.mark.parametrize("method", ["get_indices", "get_contraction_structure"])
def test_analysis_live(method, expression):
    source = f"{method}({expression})"
    assert evaluate(sympy_bela, source) == evaluate(sympy, source)


@pytest.mark.parametrize(
    "source",
    [
        "get_indices(None)",
        "get_indices(S.Zero)",
        "get_indices(S.One)",
        "get_contraction_structure(S.Zero)",
        "get_contraction_structure(S.One)",
    ],
)
def test_empty_analysis(source):
    assert evaluate(sympy_bela, source) == evaluate(sympy, source)


@pytest.mark.parametrize(
    "source",
    [
        "get_contraction_structure(x+Piecewise((A[i],x>0),(B[j],True)))",
        "get_contraction_structure(x*Piecewise((A[i],x>0),(B[j],True)))",
    ],
)
def test_piecewise_refusals(source):
    assert evaluate(sympy_bela, source) == evaluate(sympy, source)
