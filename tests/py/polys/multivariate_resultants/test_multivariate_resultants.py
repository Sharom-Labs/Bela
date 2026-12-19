"""``DixonResultant`` and ``MacaulayResultant`` against SymPy's."""

import importlib

import pytest
from compat_imports import import_compat

CASES = [
    # Dixon
    "D([x + y, x**2 + y**3, x**2 + y], [x, y]).get_dixon_polynomial().as_expr().expand()",
    "D([x + y, x**2 + y**3, x**2 + y], [x, y])._max_degrees",
    "(lambda d: d.get_max_degrees(d.get_dixon_polynomial()))(D([x*y - a, x + y**2, x**2 - b*y], [x, y]))",
    "(lambda d: d.get_dixon_matrix(d.get_dixon_polynomial()))(D([x*y - a, x + y**2, x**2 - b*y], [x, y]))",
    "(lambda d: d.get_dixon_matrix(d.get_dixon_polynomial()).det().expand())(D([x**2 + y**2 - 1, x**2 + z**2 - 1, y**2 + z**2 - 1], [y, z]))",
    "(lambda d: d.get_KSY_Dixon_resultant(d.get_dixon_matrix(d.get_dixon_polynomial())))(D([x*y*z, x**2 - z**2, x + y + z], [x, y]))",
    "(lambda d: d.get_KSY_Dixon_resultant(d.get_dixon_matrix(d.get_dixon_polynomial())))(D([x + a*y - 1, x - y + b, x*y - a], [x, y]))",
    "D([a*x + y, x + b*y], [x, y]).get_dixon_polynomial()",
    "D([a*x + y, x + b*y], [x, y]).KSY_precondition(Matrix([[a**2, 0, 1], [a, 1, 1/a]]))",
    "D([a*x + y, x + b*y], [x, y]).KSY_precondition(Matrix([[5, 1], [2, b], [0, 1], [0, 0]]))",
    "D([a*x + y, x + b*y], [x, y]).KSY_precondition(Matrix([[0, 0], [0, 0]]))",
    "D([a*x + y, x + b*y], [x, y]).delete_zero_rows_and_columns(Matrix([[0, 0, a], [b, 0, 0], [0, 0, 0]]))",
    "D([a*x + y, x + b*y], [x, y]).product_leading_entries(Matrix([[0, 0, a], [1, 2, 3], [b, 0, 0]]))",
    "D([a*x + y, x + b*y], [x, y]).dummy_variables",
    # Macaulay
    "(lambda m: (m.degrees, m.degree_m, m.monomials_size, m.monomial_set))(M([a*x + y, x + b*y], [x, y]))",
    "M([a*x**2 + y**2, x*y - b*y**2 + x**2, x + y + z], [x, y, z]).get_row_coefficients()",
    "M([a*x**2 + y**2, x*y - b*y**2 + x**2, x + y + z], [x, y, z]).get_matrix()",
    "(lambda m: m.get_submatrix(m.get_matrix()))(M([a*x**2 + y**2, x*y - b*y**2 + x**2, x + y + z], [x, y, z]))",
    "M([a*x**2 + y**2, x*y - b*y**2 + x**2, x + y + z], [x, y, z]).get_reduced_nonreduced()",
    "M([a*x + y, x + b*y], [x, y]).get_monomials_of_certain_degree(3)",
    "(lambda m: m.get_submatrix(m.get_matrix()))(M([a*x + y, x + b*y], [x, y]))",
    "(lambda m: (m.degrees, m.degree_m, m.monomials_size, m.monomial_set))(M([0, x + y], [x, y]))",
    "M([0, x + y], [x, y]).get_matrix()",
    "M([x + y], [x, y]).get_matrix()",
]


def run(name, src):
    S = import_compat(name)
    mr = importlib.import_module(name + ".polys.multivariate_resultants")
    ns = dict(zip("abxyz", S.symbols("a b x y z")))
    ns.update(D=mr.DixonResultant, M=mr.MacaulayResultant, Matrix=S.Matrix)
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)
    return str(r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run("sympy_bela", src) == run("sympy", src)
