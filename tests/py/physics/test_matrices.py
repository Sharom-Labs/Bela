"""Physical matrix factories compared against SymPy 1.14."""

import importlib
import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "code",
    [
        "msigma(1)",
        "msigma(2)",
        "msigma(3)",
        "msigma(0)",
        "msigma(4)",
        "msigma(True)",
        "msigma(1.0)",
        "msigma(M.Float(1))",
        "mgamma(0)",
        "mgamma(1)",
        "mgamma(2)",
        "mgamma(3)",
        "mgamma(5)",
        "mgamma(0,True)",
        "mgamma(1,True)",
        "mgamma(2,True)",
        "mgamma(3,True)",
        "mgamma(5,True)",
        "mgamma(4)",
        "mgamma(False)",
        "mgamma(1.0)",
        "mgamma(M.Float(1))",
        "pat_matrix(2,1,2,3)",
        "pat_matrix(m,x,y,z)",
        "pat_matrix(m,x+y,z,x)",
        "minkowski_tensor",
        "mdft(1)",
        "mdft(2)",
        "mdft(4)",
    ],
)
def test_physics_matrix_factories_match_sympy(code):
    def run(M):
        module = importlib.import_module(M.__name__ + ".physics.matrices")
        scope = {
            name: getattr(module, name)
            for name in ["msigma", "mgamma", "pat_matrix", "minkowski_tensor", "mdft"]
        }
        scope.update(M=M, **dict(zip(["m", "x", "y", "z"], M.symbols("m x y z"))))
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            try:
                result = eval(code, scope)
            except (TypeError, IndexError, ValueError) as error:
                return type(error).__name__, str(error)
        return (
            M.srepr(result),
            type(result).__name__,
            tuple((type(w.message).__name__, str(w.message)) for w in caught),
        )

    assert run(sympy_bela) == run(sympy)
