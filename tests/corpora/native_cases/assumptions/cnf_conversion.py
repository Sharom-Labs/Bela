"""Convert CNF through its Boolean projection, not unordered display text."""

from _native_case_types import ST, C, E

from .coverage_d1_cnf_fold import PROJECTION_CASES
from .coverage_d2_cnf_apply import PROJECTION_CASES as APPLY_PROJECTION_CASES

EXPRESSIONS = [
    "a",
    "a & b",
    "a | b",
    "~a",
    "(a & b) | c",
    "Xor(a,b)",
    "Implies(a,b)",
    "Equivalent(a,b)",
    "(a|b)&(~a|c)",
    "Xor(a,b,c)",
    "~(a|b)",
    "~(a&b)",
]
CASES = [
    (
        "CNF.CNF_to_cnf",
        [
            C("assumptions.cnf.CNF"),
            ST("CNF.to_CNF", C("assumptions.cnf.CNF"), E(expression)),
        ],
        {},
    )
    for expression in EXPRESSIONS
]

CASES += PROJECTION_CASES + APPLY_PROJECTION_CASES
