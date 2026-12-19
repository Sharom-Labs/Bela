"""Source-valid structural operators over genuine old polynomial domains."""

from _native_case_types import DMPV, OB, ST, D, E, T

RING = ST("Domain.old_poly_ring", D("QQ"), E("x"))
PARENT = OB("sympy.assumptions.cnf.CNF", base=RING)
OP = "DifferentialOperator.is_singular"


def operator(coefficients):
    return OB(
        "sympy.assumptions.cnf.CNF",
        parent=PARENT,
        listofpoly=[DMPV(coefficients, "QQ")],
        x=E("x"),
    )


CASES = [
    (OP, [operator(coefficients), point], {})
    for coefficients in [[1, 0], [1, 0, -1], [1, 0, 1], [2, -1], [1], []]
    for point in [0, 1, -1, False, 0.0, None, T("0"), E("I"), E("1/2"), []]
]
CASES += [
    (OP, [None, 0], {}),
    (OP, [1, 0], {}),
    (OP, [], {}),
    (OP, [None], {}),
    (OP, [None, 0, 1], {}),
    (OP, [None, 0], {"x0": 1}),
]
