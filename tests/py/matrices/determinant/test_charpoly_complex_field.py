"""SCC-factor sorting cannot order mpmath complex coefficients."""

import pytest
import sympy
import sympy.polys.matrices
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.polys.matrices as _bela_sympy_polys_matrices  # noqa: F401 - load the submodule
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Matrix(3,3,[-1,0,0,1,Float('0.5'),I,0,0,0])",
        "diag(Float('0.5'),I)",
        "diag(Float('0.5')+I,Float('0.5')+I)",
        "diag(Float('0.5'),-I)",
        "Matrix([[Float('0.5'),I],[1,1]])",  # single SCC: no ordering
        "diag(Float('0.5'),1)",  # real field: ordering exists
        "diag(I,1)",  # Gaussian integer domain: different ordering rule
        "Matrix([[Float('0.5')+I]])",
    ],
)
@pytest.mark.parametrize("operation", ["matrix", "domain", "domain_dense"])
def test_complex_field_charpoly(source, operation):
    def run(M):
        ns = public(M)
        matrix = eval(source, ns)
        try:
            if operation == "matrix":
                return "ok", M.srepr(matrix.charpoly(M.Symbol("lamda")).as_expr())
            dm = M.polys.matrices.DomainMatrix.from_Matrix(matrix)
            if operation == "domain_dense":
                dm = dm.to_dense()
            return "ok", tuple(M.srepr(dm.domain.to_sympy(v)) for v in dm.charpoly())
        except Exception as error:  # noqa: BLE001 - exceptions are oracle results
            return "error", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
