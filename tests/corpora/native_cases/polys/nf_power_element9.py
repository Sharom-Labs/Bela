"""Pending numberfield object-model cases; source-validated, not C-certified yet."""

from _native_case_types import DMX, OB, D, E, P

A = OB("sympy.polys.numberfields.modules.PowerBasis", P("x**2 - 2"))
B = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[2, 0], [0, 2]], "ZZ"))
U = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[1, 0], [0, 1]], "ZZ"))
E0 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[1], [0]], "ZZ"))
E1 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[0], [1]], "ZZ"))
BE = OB("sympy.polys.numberfields.modules.ModuleElement", B, DMX([[1], [2]], "ZZ"))

CASES = [
    ("PowerBasisElement.as_expr", [E1], {}),
    ("PowerBasisElement.inverse", [E1], {}),
    ("PowerBasisElement.norm", [E1], {}),
    ("PowerBasisElement.numerator", [E1], {"x": E("y")}),
    ("PowerBasisElement.poly", [E1], {}),
    ("PowerBasisElement.to_ANP", [E1], {}),
    (
        "PowerBasisElement.to_alg_num",
        [
            OB(
                "sympy.polys.numberfields.modules.PowerBasisElement",
                OB("sympy.polys.numberfields.modules.PowerBasis", D("QQ<sqrt(2)>")),
                DMX([[1], [2]], "ZZ"),
            )
        ],
        {},
    ),
    ("PowerBasisElement.__rfloordiv__", [E1, 2], {}),
    ("PowerBasisElement._negative_power", [E1, -3], {}),
]
