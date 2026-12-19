"""General wrappers accept arbitrary parent/data protocols, as Source does."""

from _native_case_types import OB, D, E

PARENT = OB(
    "sympy.polys.orderings.MonomialOrder",
    ring=D("ZZ"),
    killed_module=E("FiniteSet(0, 2)"),
)


def free(data):
    return OB("sympy.polys.agca.modules.FreeModuleElement", PARENT, data)


def quotient(data):
    return OB("sympy.polys.agca.modules.QuotientModuleElement", PARENT, data)


CASES = [
    ("ModuleElement.__init__", [free((1, 2)), None, [3, 4]], {}),
    ("ModuleElement.__add__", [free((1, 2)), free((3, 4))], {}),
    ("ModuleElement.__radd__", [free((1, 2)), free((3, 4))], {}),
    ("ModuleElement.__neg__", [free((1, 2))], {}),
    ("ModuleElement.__sub__", [free((5, 6)), free((1, 2))], {}),
    ("ModuleElement.__rsub__", [free((5, 6)), free((1, 2))], {}),
    ("ModuleElement.__mul__", [free((1, 2)), 3], {}),
    ("ModuleElement.__rmul__", [free((1, 2)), 3], {}),
    ("ModuleElement.__truediv__", [free((2, 4)), 2], {}),
    ("ModuleElement.__eq__", [free((1, 2)), free((1, 2))], {}),
    ("ModuleElement.__ne__", [free((1, 2)), free((1, 3))], {}),
    ("ModuleElement.__add__", [free((1, 2, 3)), free((4, 5))], {}),
    ("FreeModuleElement.__repr__", [free((1, 2))], {}),
    ("FreeModuleElement.__repr__", [free([])], {}),
    ("QuotientModuleElement.eq", [quotient(None), 4, 2], {}),
    ("QuotientModuleElement.eq", [quotient(None), 4, 1], {}),
    ("QuotientModuleElement.__repr__", [quotient((1, 2))], {}),
]
