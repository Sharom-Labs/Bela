"""SymPy 1.14 sorts EXRAW block coefficients by symbolic inequalities."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from tests.py.support.verified_sympy_bugs import corrected


def outcome(module, matrix_class, case):
    x = module.Symbol("x")
    offdiagonal = module.sqrt(x) if case == "sqrt-offdiagonal" else module.GoldenRatio
    matrix = getattr(module, matrix_class)([[x, offdiagonal], [0, 1]])
    try:
        return "ok", module.srepr(matrix.charpoly(module.Symbol("lamda")).as_expr())
    except TypeError as error:
        return type(error).__name__, str(error)


@pytest.mark.parametrize(
    "matrix_class",
    ["Matrix", "ImmutableMatrix", "SparseMatrix", "ImmutableSparseMatrix"],
)
@pytest.mark.parametrize("case", ["sqrt-offdiagonal", "golden-offdiagonal"])
def test_valid_triangular_charpoly_has_no_coefficient_ordering_requirement(
    matrix_class, case
):
    key = "charpoly.symbolic-block-order", case
    reference = outcome(sympy, matrix_class, case)
    actual = outcome(sympy_bela, matrix_class, case)
    assert actual == corrected(key, reference)
    assert actual[0] == "ok"
    x, lamda = sympy.symbols("x lamda")
    # Independent definition: the offdiagonal cannot affect det(lamda*I-A).
    offdiagonal = sympy.sqrt(x) if case == "sqrt-offdiagonal" else sympy.GoldenRatio
    matrix = sympy.Matrix([[x, offdiagonal], [0, 1]])
    definition = (lamda * sympy.eye(2) - matrix).det()
    assert sympy.expand(sympy.sympify(actual[1]) - definition) == 0


def test_charpoly_reference_correction_is_narrow_and_fails_closed():
    drifted = "ok", "upstream now computes a polynomial"
    with pytest.raises(AssertionError, match="reference drifted"):
        corrected(("charpoly.symbolic-block-order", "sqrt-offdiagonal"), drifted)
    assert (
        corrected(("charpoly.symbolic-block-order", "unreviewed"), drifted) == drifted
    )


def test_ordinary_polynomial_domain_charpoly_needs_no_correction():
    def ordinary(module):
        x = module.Symbol("x")
        matrix = module.Matrix([[x, 1], [0, 1]])
        return module.srepr(matrix.charpoly(module.Symbol("lamda")).as_expr())

    assert ordinary(sympy_bela) == ordinary(sympy)
