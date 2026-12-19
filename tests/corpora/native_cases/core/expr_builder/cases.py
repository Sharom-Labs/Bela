"""Plain ExprBuilder objects, including borrowed nested builders."""

from _native_case_types import FH, OB, C, E

KEY = "sympy.core.expr.ExprBuilder"


def builder(*args):
    return OB(KEY, FH("f(x)"), list(args))


CASES = [
    ("ExprBuilder.build", [builder(0)], {}),
    ("ExprBuilder.build", [builder(E("x"))], {}),
    ("ExprBuilder.build", [builder(builder(0))], {}),
    ("ExprBuilder.validate", [builder(0)], {}),
    ("ExprBuilder.append_argument", [builder(), 0], {}),
    ("ExprBuilder._build_args", [C("core.expr.ExprBuilder"), [builder(0), 2]], {}),
    ("ExprBuilder.__getitem__", [builder(2), 1], {}),
    ("ExprBuilder.__getitem__", [builder(2), 5], {}),
    ("ExprBuilder.__repr__", [builder(0)], {}),
    ("ExprBuilder.search_element", [builder(2), None], {}),
    ("ExprBuilder.search_element", [builder(None), None], {}),
    ("ExprBuilder.__init__", [builder(), FH("f(x)"), [0]], {}),
]
