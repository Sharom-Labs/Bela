"""Algebraic-field conversion retains the general AlgebraicNumber state."""

from _native_case_types import D, X

CASES = [
    (
        "AlgebraicField.to_alg_num",
        [D("QQ<sqrt(2)>"), X("QQ<sqrt(2)>", "1+sqrt(2)")],
        {},
    ),
]
