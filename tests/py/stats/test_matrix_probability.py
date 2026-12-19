"""Matrix-valued stats construction, ordered expansion and Gaussian densities.

Every expectation is obtained independently from live SymPy 1.14.
"""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

PRELUDE = """
from {M} import *
from {M}.stats import *
from {M}.stats.rv import RandomMatrixSymbol
from {M}.stats.random_matrix import RandomMatrixPSpace
from {M}.stats.symbolic_multivariate_probability import ExpectationMatrix, VarianceMatrix, CrossCovarianceMatrix
k = Symbol('k')
A, B, C = [MatrixSymbol(s,k,k) for s in ('A','B','C')]
a, b = MatrixSymbol('a',k,1), MatrixSymbol('b',k,1)
X, Y, Z = [RandomMatrixSymbol(s,k,1) for s in ('X','Y','Z')]
x, y = symbols('x y')
N = Normal('N',2,1)
mat = Matrix([[1, N], [N + 1, 0]])
"""

CASES = [
    "X.args",
    "X.shape",
    "X.rows",
    "X.cols",
    "(X.is_commutative, X.is_real, X.is_finite, X.is_number)",
    "X.free_symbols",
    "(A*X).shape",
    "(X*X.T).shape",
    "(X*X.T).args",
    "X.doit()",
    "(2*X).xreplace({X:Y})",
    "Expectation(X)",
    "Expectation(X).args",
    "Expectation(X).shape",
    "Expectation(a)",
    "Expectation(a).expand()",
    "Expectation(X).expand()",
    "Expectation(A*X+b).expand()",
    "Expectation(A*X*B).expand()",
    "Expectation((X+Y)*(X-Y).T).expand()",
    "Expectation(A*X+B*Y).expand()",
    "Expectation(X, x>0).args",
    "Expectation(mat).doit()",
    "Expectation(Expectation(mat)).doit(deep=False)",
    "Expectation(Expectation(mat)).doit()",
    "Variance(X)",
    "Variance(X).shape",
    "Variance(X).args",
    "Variance(a).expand()",
    "Variance(a.T).shape",
    "Variance(a.T).expand()",
    "Variance(A)",
    "Variance(X).expand()",
    "Variance(A*X).expand()",
    "Variance(A*B*X).expand()",
    "Variance(A*X+B*Y).expand()",
    "Covariance(X,Y)",
    "Covariance(X,Y).shape",
    "Covariance(Y,X).args",
    "Covariance(a,b).expand()",
    "Covariance(a.T,b.T).shape",
    "Covariance(a.T,b.T).expand()",
    "Covariance(X,Y.T)",
    "Covariance(X,A)",
    "Covariance(X,X).expand()",
    "Covariance(X+Y,Z).expand()",
    "Covariance(A*X,Y).expand()",
    "Covariance(X,B*Y).expand()",
    "Covariance(A*X+a,B.T*Y+b).expand()",
    "ExpectationMatrix(X).func(*ExpectationMatrix(X).args)",
    "VarianceMatrix(X).func(*VarianceMatrix(X).args)",
    "CrossCovarianceMatrix(X,Y).func(*CrossCovarianceMatrix(X,Y).args)",
]
for factory in (
    "GaussianUnitaryEnsemble",
    "GaussianOrthogonalEnsemble",
    "GaussianSymplecticEnsemble",
):
    for dim in (1, 2, 3):
        model = f"{factory}('G',{dim})"
        CASES.extend(
            [
                f"{model}.shape",
                f"density({model}).normalization_constant",
                f"density({model})(MatrixSymbol('H',{dim},{dim}))",
                f"density({model})(RandomMatrixSymbol('H',{dim},{dim}))",
                f"{model}.pspace.compute_density({model})",
                f"{model}.pspace.compute_density(2*{model})",
            ]
        )


def normalize(M, value):
    if isinstance(value, (set, frozenset)):
        return sorted(normalize(M, v) for v in value)
    if isinstance(value, (list, tuple)):
        return [normalize(M, v) for v in value]
    if hasattr(value, "args"):
        return re.sub(r", dummy_index=\d+", "", M.srepr(value))
    return repr(value)


def run(M, code):
    ns = {}
    exec(PRELUDE.format(M=M.__name__), ns)  # noqa: S102 - fixed test prelude
    try:
        value = eval(code, ns)
    except (ValueError, TypeError, AttributeError, NotImplementedError) as error:
        return type(error).__name__, str(error)
    return normalize(M, value)


@pytest.mark.parametrize("code", CASES)
def test_matrix_probability_matches_live_sympy(code):
    assert run(sympy_bela, code) == run(sympy, code)


def test_random_matrix_density_preserves_custom_model_callback():
    def run_model(M):
        rv = __import__(M.__name__ + ".stats.rv", fromlist=["RandomMatrixSymbol"])
        spaces = __import__(
            M.__name__ + ".stats.random_matrix", fromlist=["RandomMatrixPSpace"]
        )
        calls = []

        class Model(M.Basic):
            def density(self, expr):
                calls.append(expr)
                return M.Tuple(expr, M.Integer(7))

        ps = spaces.RandomMatrixPSpace("P", Model())
        matrix = rv.RandomMatrixSymbol("H", 2, 2, ps)
        result = ps.compute_density(matrix)
        return normalize(M, result), len(calls), calls[0] == matrix

    assert run_model(sympy_bela) == run_model(sympy)
