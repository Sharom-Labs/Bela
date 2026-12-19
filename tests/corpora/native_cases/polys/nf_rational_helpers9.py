"""Live-SymPy and standalone C cases for numberfield utility frames."""

from _native_case_types import DMX, OB, E, P, X

A = OB("sympy.polys.numberfields.modules.PowerBasis", P("x**2 - 2"))
B = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[2, 0], [0, 2]], "ZZ"))
U = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[1, 0], [0, 1]], "ZZ"))
E0 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[1], [0]], "ZZ"))
E1 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[0], [1]], "ZZ"))
BE = OB("sympy.polys.numberfields.modules.ModuleElement", B, DMX([[1], [2]], "ZZ"))

CASES = [
    ("is_rat", [X("QQ", "2/3")], {}),
    ("is_rat", [E("sqrt(2)")], {}),
    ("get_num_denom", [X("QQ", "-2/3")], {}),
]
