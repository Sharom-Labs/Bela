"""General AGCA module orders, including inherited ProductOrder operations."""

from _native_case_types import OB

LEX = OB("sympy.polys.orderings.LexOrder")
GRLEX = OB("sympy.polys.orderings.GradedLexOrder")
INVERSE = OB("sympy.polys.orderings.InverseOrder", LEX)


def order(top=True, first=LEX, second=GRLEX):
    return OB("sympy.polys.agca.modules.ModuleOrder", first, second, top)


CASES = [
    ("ModuleOrder.__init__", [order(), LEX, GRLEX, True], {}),
    ("ModuleOrder.__init__", [order(), INVERSE, LEX, False], {}),
]
