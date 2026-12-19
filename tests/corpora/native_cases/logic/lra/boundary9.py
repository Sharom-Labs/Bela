"""Boundary state and relations through ordinary object-model fixtures."""

from _native_case_types import FH, OB, E

KEY = "sympy.logic.algorithms.lra_theory.Boundary"


def variable():
    return OB(
        "sympy.core.expr.ExprBuilder",
        FH("f(x)"),
        [],
        var=E("x"),
        upper=(2, 1),
        lower=(-2, 0),
        upper_from_neg=False,
        lower_from_neg=True,
        upper_from_eq=False,
        lower_from_eq=False,
    )


def boundary(var=1, bound=2, upper=True, equality=False, strict=False):
    return OB(KEY, var, bound, upper, equality, strict)


CASES = [
    ("Boundary.__init__", [boundary(), 1, 2, True, False, False], {}),
    ("Boundary.__init__", [boundary(), 1, (2, 1), True, False, False], {}),
    ("Boundary.__init__", [boundary(), 1, (2, 0), True, False, True], {}),
    ("Boundary.__init__", [boundary(), 1, 2, True, False], {}),
    ("Boundary.__init__", [boundary(), 1, 2, True, "invalid", False], {}),
    ("Boundary.from_upper", [variable()], {}),
    ("Boundary.from_lower", [variable()], {}),
    ("Boundary.get_negated", [boundary(var=variable())], {}),
    ("Boundary.__eq__", [boundary(), boundary()], {}),
    ("Boundary.__eq__", [boundary(), boundary(bound=3)], {}),
    ("Boundary.__eq__", [boundary(), 1], {}),
    ("Boundary.__hash__", [boundary()], {}),
    ("Boundary.__hash__", [boundary(var=[])], {}),
    ("Boundary.__repr__", [boundary(var=variable())], {}),
    *[
        (
            "Boundary.get_inequality",
            [boundary(variable(), 2, upper, equality, strict)],
            {},
        )
        for upper, equality, strict in [
            (True, False, True),
            (True, False, False),
            (False, False, True),
            (False, False, False),
            (True, True, False),
        ]
    ],
]
