"""Characteristic polynomials over CC, whose factors SymPy can't put in order."""

import pytest
import sympy
import sympy.polys.matrices
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.polys.matrices as _bela_sympy_polys_matrices  # noqa: F401 - load the submodule
from module_namespace import public

# The coefficients where SymPy compares complex numbers, from the products
# (t + 1)*(t - 1/2)*t, (t - 1/2)*(t - I), and (t - 1/2)*(t + I).
WITHOUT_ORDER = {
    "Matrix(3,3,[-1,0,0,1,Float('0.5'),I,0,0,0])": (1, 0.5, -0.5, 0),
    "diag(Float('0.5'),I)": (1, -0.5 - 1j, 0.5j),
    "diag(Float('0.5'),-I)": (1, -0.5 + 1j, -0.5j),
}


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

    expected = run(sympy)
    if source in WITHOUT_ORDER:
        assert expected[:2] == ("error", "TypeError")
        M = sympy_bela
        matrix = eval(source, public(M))
        if operation == "matrix":
            found = matrix.charpoly(M.Symbol("lamda")).all_coeffs()
        else:
            dm = M.polys.matrices.DomainMatrix.from_Matrix(matrix)
            dm = dm.to_dense() if operation == "domain_dense" else dm
            found = [dm.domain.to_sympy(v) for v in dm.charpoly()]
        assert tuple(complex(v) for v in found) == WITHOUT_ORDER[source]
        return
    assert run(sympy_bela) == expected
