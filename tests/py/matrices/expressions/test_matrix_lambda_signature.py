"""Matrix symbols and elements have is_symbol=True in Lambda signatures."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("signature", ["X", "X[0,0]", "(X,Y)"])
def test_matrix_lambda_signature_matches_live_sympy(signature):
    def build(M):
        X = M.MatrixSymbol("X", 2, 2)
        Y = M.MatrixSymbol("Y", 2, 2)
        variables = eval(signature, {"X": X, "Y": Y})
        return M.srepr(M.Lambda(variables, M.Trace(X) + M.Trace(Y)))

    assert build(sympy_bela) == build(sympy)
