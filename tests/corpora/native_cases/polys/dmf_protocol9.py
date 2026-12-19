"""Dense-fraction operator slots share the object's source dispatch."""

from _native_case_types import OB, D

F = OB("sympy.polys.polyclasses.DMF", ([1, 0], [1, 1]), D("ZZ"))
G = OB("sympy.polys.polyclasses.DMF", ([1], [1]), D("ZZ"))
CASES = [(f"DMF.{name}", [F, G], {}) for name in ["__add__", "__sub__", "__mul__"]]
CASES += [("DMF.__pow__", [F, -2], {}), ("DMF.__neg__", [F], {})]
