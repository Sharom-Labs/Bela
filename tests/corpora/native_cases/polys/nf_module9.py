"""Pending numberfield object-model cases; source-validated, not C-certified yet."""

from _native_case_types import DMX, OB, P

A = OB("sympy.polys.numberfields.modules.PowerBasis", P("x**2 - 2"))
B = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[2, 0], [0, 2]], "ZZ"))
U = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[1, 0], [0, 1]], "ZZ"))
E0 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[1], [0]], "ZZ"))
E1 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[0], [1]], "ZZ"))
BE = OB("sympy.polys.numberfields.modules.ModuleElement", B, DMX([[1], [2]], "ZZ"))

CASES = [
    ("NFModule.ancestors", [B], {"include_self": True}),
    ("NFModule.basis_elements", [A], {}),
    ("NFModule.endomorphism_ring", [A], {}),
    ("NFModule.is_compat_col", [A, DMX([[1], [2]], "ZZ")], {}),
    ("NFModule.nearest_common_ancestor", [B, U], {}),
    ("NFModule.one", [A], {}),
    ("NFModule.power_basis_ancestor", [B], {}),
    ("NFModule.submodule_from_gens", [A, [E0, E1]], {}),
    ("NFModule.submodule_from_matrix", [A, DMX([[2, 0], [0, 3]], "ZZ")], {"denom": 2}),
    ("NFModule.whole_submodule", [A], {}),
    ("NFModule.zero", [B], {}),
    ("NFModule.__call__", [A, 1], {"denom": 3}),
]
