"""Borrowed differential operator composition, callbacks and lookup errors."""

from _native_case_types import OB, C, E, P

KEY = "sympy.simplify.hyperexpand.Operator"
CASES = [
    ("Operator.apply", [OB(KEY, _poly=P("x**2 + 2*x + 3")), E("z"), C("sin")], {}),
    ("Operator.apply", [OB(KEY, _poly=P("2*x + 5")), E("z"), C("cos")], {}),
    ("Operator.apply", [OB(KEY, _poly=P("x**3")), E("z"), C("exp")], {}),
    ("Operator.apply", [OB(KEY), E("z"), None], {}),
    ("Operator.apply", [OB(KEY, _poly=None), E("z"), None], {}),
    ("Operator.apply", [OB(KEY, _poly=P("x")), E("z"), None], {}),
    ("Operator.apply", [None, E("z"), None], {}),
]
