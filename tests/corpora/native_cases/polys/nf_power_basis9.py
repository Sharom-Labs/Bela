"""Pending numberfield object-model cases; source-validated, not C-certified yet."""

from _native_case_types import DMX, OB, ST, D, E, P, X

A = OB("sympy.polys.numberfields.modules.PowerBasis", P("x**2 - 2"))
B = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[2, 0], [0, 2]], "ZZ"))
U = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[1, 0], [0, 1]], "ZZ"))
E0 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[1], [0]], "ZZ"))
E1 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[0], [1]], "ZZ"))
BE = OB("sympy.polys.numberfields.modules.ModuleElement", B, DMX([[1], [2]], "ZZ"))

CASES = [
    ("PowerBasis.compute_mult_tab", [A], {}),
    ("PowerBasis.element_from_ANP", [A, ST("PowerBasisElement.to_ANP", E1)], {}),
    (
        "PowerBasis.element_from_alg_num",
        [
            OB("sympy.polys.numberfields.modules.PowerBasis", D("QQ<sqrt(2)>")),
            OB("sympy.core.numbers.AlgebraicNumber", E("sqrt(2)")),
        ],
        {},
    ),
    ("PowerBasis.element_from_poly", [A, P("x**4 + 2*x + 1")], {}),
    ("PowerBasis.element_from_rational", [A, X("QQ", "5/3")], {}),
    ("PowerBasis.mult_tab", [A], {}),
    ("PowerBasis.represent", [A, E1], {}),
    ("PowerBasis.starts_with_unity", [A], {}),
    ("PowerBasis.__init__", [A, P("x**3 - x - 1")], {}),
    ("PowerBasis.__repr__", [A], {}),
    ("PowerBasis.__eq__", [A, A], {}),
    ("PowerBasis._element_from_rep_and_mod", [A, [1, 2], [1, 0, -2]], {}),
]
