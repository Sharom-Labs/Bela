"""Pending numberfield object-model cases; source-validated, not C-certified yet."""

from _native_case_types import DMX, OB, ST, D, P

A = OB("sympy.polys.numberfields.modules.PowerBasis", P("x**2 - 2"))
B = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[2, 0], [0, 2]], "ZZ"))
U = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[1, 0], [0, 1]], "ZZ"))
E0 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[1], [0]], "ZZ"))
E1 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[0], [1]], "ZZ"))
BE = OB("sympy.polys.numberfields.modules.ModuleElement", B, DMX([[1], [2]], "ZZ"))

CASES = [
    ("NFModuleElement.column", [E1], {"domain": D("QQ")}),
    ("NFModuleElement.equiv", [E1, E1], {}),
    ("NFModuleElement.from_int_list", [ST("_obj_class", E1), A, [1, 2]], {"denom": 3}),
    ("NFModuleElement.is_compat", [E1, E0], {}),
    ("NFModuleElement.over_power_basis", [BE], {}),
    (
        "NFModuleElement.reduced",
        [
            OB(
                "sympy.polys.numberfields.modules.PowerBasisElement",
                A,
                DMX([[2], [4]], "ZZ"),
                2,
            )
        ],
        {},
    ),
    ("NFModuleElement.reduced_mod_p", [BE, 3], {}),
    ("NFModuleElement.to_ancestor", [BE, A], {}),
    ("NFModuleElement.to_parent", [BE], {}),
    ("NFModuleElement.unify", [E1, BE], {}),
    ("NFModuleElement.__init__", [E1, A, DMX([[3], [4]], "ZZ")], {"denom": 2}),
    ("NFModuleElement.__repr__", [BE], {}),
    ("NFModuleElement.__len__", [BE], {}),
    ("NFModuleElement.__eq__", [E1, E0], {}),
    ("NFModuleElement.__add__", [E1, E0], {}),
    ("NFModuleElement.__neg__", [BE], {}),
    ("NFModuleElement.__sub__", [E1, E0], {}),
    ("NFModuleElement.__rsub__", [E1, 2], {}),
    ("NFModuleElement.__mul__", [E1, E1], {}),
    ("NFModuleElement._zeroth_power", [BE], {}),
    ("NFModuleElement._first_power", [BE], {}),
    ("NFModuleElement.__floordiv__", [E1, 2], {}),
    ("NFModuleElement.__rfloordiv__", [BE, 0], {}),
    ("NFModuleElement.__mod__", [E1, 3], {}),
]
