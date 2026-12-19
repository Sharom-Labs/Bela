"""Numbered clauses with retained mutable encoding state."""

from _native_case_types import OB, ST, E, T

HOME = "sympy.assumptions.cnf."


def encoded():
    return OB(HOME + "EncodedCNF")


def literal(name, negated=False):
    return OB(HOME + "Literal", E(name), negated)


def cnf():
    return OB(HOME + "CNF", [[literal("x"), literal("y", True)]])


CASES = [
    ("EncodedCNF.__init__", [encoded()], {}),
    ("EncodedCNF.__init__", [encoded(), [], {}], {}),
    ("EncodedCNF.__init__", [encoded(), [{1}], {E("x"): 1}], {}),
    ("EncodedCNF.from_cnf", [encoded(), cnf()], {}),
    ("EncodedCNF.add_from_cnf", [encoded(), cnf()], {}),
    ("EncodedCNF.add_prop", [encoded(), E("x & ~y")], {}),
    ("EncodedCNF.copy", [encoded()], {}),
    (
        "EncodedCNF.copy",
        [OB(HOME + "EncodedCNF", [{1, -2}], {E("x"): 1, E("y"): 2})],
        {},
    ),
]
CASES += [
    ("EncodedCNF.encode_arg", [encoded(), literal(name, negated)], {})
    for name in ["x", "False"]
    for negated in [False, True]
]
CASES += [
    ("EncodedCNF.encode", [encoded(), values], {})
    for values in [[], [literal("x")], [literal("False"), literal("False", True)]]
]
SET_CHECK_CASES = [
    (
        "_obj_call",
        [
            ST("EncodedCNF.encode", encoded(), values),
            T("symmetric_difference"),
            expected,
        ],
        {},
    )
    for values, expected in [
        ([literal("x"), literal("y", True)], {1, -2}),
        ([literal("x"), literal("x", True)], {1, -1}),
    ]
]
SET_CHECK_CASES += [
    (
        "_obj_call",
        [
            ST(
                "EncodedCNF.encode",
                ST("EncodedCNF.copy", OB(HOME + "EncodedCNF", [{7}], {E("x"): 7})),
                [literal("x"), literal("y", True)],
            ),
            T("symmetric_difference"),
            {7, -2},
        ],
        {},
    )
]
