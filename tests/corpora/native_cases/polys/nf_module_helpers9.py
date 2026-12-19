"""Pending numberfield object-model cases; source-validated, not C-certified yet."""

from _native_case_types import DMX, OB, D, E, P

A = OB("sympy.polys.numberfields.modules.PowerBasis", P("x**2 - 2"))
B = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[2, 0], [0, 2]], "ZZ"))
U = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[1, 0], [0, 1]], "ZZ"))
E0 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[1], [0]], "ZZ"))
E1 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[0], [1]], "ZZ"))
BE = OB("sympy.polys.numberfields.modules.ModuleElement", B, DMX([[1], [2]], "ZZ"))

CASES = [
    ("make_mod_elt", [A, DMX([[1], [2]], "ZZ")], {"denom": 3}),
    ("find_min_poly", [E1, D("QQ")], {"x": E("x")}),
]
