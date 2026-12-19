"""Lazy maximum of genuine DMP degrees on source-valid structural receivers."""

from _native_case_types import DMPV, OB

OP = "HolonomicFunction.degree"
CASES = [
    (
        OP,
        [
            OB(
                "sympy.assumptions.cnf.CNF",
                annihilator=OB(
                    "sympy.assumptions.cnf.CNF",
                    listofpoly=[DMPV(c, "QQ") for c in coefficients],
                ),
            )
        ],
        {},
    )
    for coefficients in [
        [],
        [[]],
        [[1]],
        [[1, 0]],
        [[], [1]],
        [[1, 0, 1], [1]],
        [[1], [1, 0, 0, 0]],
        [[1, 0], [1, 1], [1]],
        [[], [], []],
    ]
]
CASES += [
    (OP, [None], {}),
    (OP, [1], {}),
    (OP, [OB("sympy.assumptions.cnf.CNF")], {}),
    (OP, [], {}),
    (OP, [None, None], {}),
    (OP, [None], {"extra": 1}),
    (OP, [None], {"self": None}),
]
