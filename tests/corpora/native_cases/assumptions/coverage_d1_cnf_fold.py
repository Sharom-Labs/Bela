"""CNF's source folds: results, binding/errors and full clause projections."""

from _native_case_types import ST, C, E

CLASS = C("assumptions.cnf.CNF")


def cnf(expression):
    return ST("CNF.to_CNF", CLASS, E(expression))


CASES = []
PROJECTION_CASES = []
for operation in ["CNF.all_and", "CNF.all_or"]:
    # The receiver class is ignored, but an empty tuple must still raise.
    CASES.extend(
        [
            (operation, [CLASS], {}),
            (operation, [CLASS, None], {}),
            (operation, [CLASS, 1], {}),
            (operation, [CLASS, [1, 2]], {}),
            (operation, [CLASS, []], {}),
            (operation, [CLASS, {1: 2}], {}),
            (operation, [CLASS, [1], None], {}),
            (operation, [CLASS], {"cnfs": []}),
        ]
    )
    # Project returned clauses with the existing public conversion: avoid
    # comparing the arbitrary iteration order of CNF's set-based __str__.
    PROJECTION_CASES.extend(
        (
            "CNF.CNF_to_cnf",
            [CLASS, ST(operation, CLASS, *[cnf(e) for e in expressions])],
            {},
        )
        for expressions in [
            ["a"],
            ["a", "b"],
            ["a | b", "~a | c", "d"],
            ["a & b", "c & d"],
            ["True", "a"],
            ["False", "a"],
            ["True", "False"],
        ]
    )
