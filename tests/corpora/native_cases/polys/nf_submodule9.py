"""Pending numberfield object-model cases; source-validated, not C-certified yet."""

from _native_case_types import DMX, OB, P, X

A = OB("sympy.polys.numberfields.modules.PowerBasis", P("x**2 - 2"))
B = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[2, 0], [0, 2]], "ZZ"))
U = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[1, 0], [0, 1]], "ZZ"))
E0 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[1], [0]], "ZZ"))
E1 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[0], [1]], "ZZ"))
BE = OB("sympy.polys.numberfields.modules.ModuleElement", B, DMX([[1], [2]], "ZZ"))

CASES = [
    ("Submodule.add", [B, U], {}),
    ("Submodule.basis_element_pullbacks", [B], {}),
    ("Submodule.compute_mult_tab", [B], {}),
    ("Submodule.discard_before", [B, 1], {}),
    ("Submodule.element_from_rational", [U, X("QQ", "3/2")], {}),
    ("Submodule.is_compat_submodule", [B, U], {}),
    ("Submodule.is_power_basis_submodule", [B], {}),
    ("Submodule.is_sq_maxrank_HNF", [B], {}),
    ("Submodule.mul", [B, U], {}),
    ("Submodule.mult_tab", [B], {}),
    ("Submodule.reduce_element", [B, E1], {}),
    (
        "Submodule.reduced",
        [
            OB(
                "sympy.polys.numberfields.modules.Submodule",
                A,
                DMX([[2, 0], [0, 2]], "ZZ"),
                2,
            )
        ],
        {},
    ),
    (
        "Submodule.represent",
        [
            B,
            OB(
                "sympy.polys.numberfields.modules.PowerBasisElement",
                A,
                DMX([[2], [4]], "ZZ"),
            ),
        ],
        {},
    ),
    ("Submodule.starts_with_unity", [B], {}),
    ("Submodule.__init__", [B, A, DMX([[3, 0], [0, 3]], "ZZ")], {"denom": 2}),
    ("Submodule.__repr__", [B], {}),
    ("Submodule.__eq__", [B, U], {}),
    ("Submodule._first_power", [B], {}),
]
