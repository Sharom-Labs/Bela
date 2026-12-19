"""Owned function/class constructor fixtures, not textual undefined heads."""

from _native_case_types import ST, C, E


def applied(function, expression):
    return ST(
        "matrices.expressions.applyfunc.ElementwiseApplyFunction",
        C(function),
        E(expression),
    )


CASES = [
    ("ElementwiseApplyFunction.doit", [applied("sin", "MatrixSymbol('X', 2, 2)")], {}),
    (
        "ElementwiseApplyFunction.doit",
        [applied("cos", "ImmutableMatrix([[0, 1], [2, 3]])")],
        {},
    ),
    (
        "ElementwiseApplyFunction.doit",
        [applied("sin", "MatrixSymbol('X', 2, 2)")],
        {"deep": False},
    ),
]
