"""Predicate-head handler combinators and matrix structural queries."""

from _native_case_types import FH, ST, C, E

A = "MatrixSymbol('A',2,2)"
CASES = [
    ("test_closed_group", [E("Tuple(1,2)"), True, E("Q.integer")], {}),
    ("test_closed_group", [E("Tuple(pi,1)"), True, E("Q.rational")], {}),
    ("test_closed_group", [E("Tuple(pi,E,1)"), True, E("Q.rational")], {}),
    ("test_closed_group", [E("Tuple(x,1)"), E("Q.integer(x)"), E("Q.integer")], {}),
    ("test_closed_group", [E("Tuple()"), "unused", None], {}),
    ("test_closed_group", [E("Tuple(1)"), True, None], {}),
    ("test_closed_group", [E("Tuple(1)"), True, C("sin")], {}),
    (
        "test_closed_group",
        [E("Tuple(1)"), True, FH("provided_function(x)")],
        {},
    ),
    ("test_closed_group", [E("Tuple(1)"), True, E("Lambda(x,True)")], {}),
    (
        "MS_elements",
        [
            E("Q.integer_elements"),
            ST("_matrix_slice", E(A), E("Tuple(0,1,1)"), E("Tuple(0,1,1)")),
            E(f"Q.integer_elements({A})"),
        ],
        {},
    ),
    (
        "MS_elements",
        [
            E("Q.real_elements"),
            ST("_matrix_slice", E(A), E("Tuple(0,1,1)"), E("Tuple(0,1,1)")),
            True,
        ],
        {},
    ),
    (
        "BM_elements",
        [
            E("Q.integer_elements"),
            E(f"BlockDiagMatrix({A},Identity(2))"),
            E(f"Q.integer_elements({A})"),
        ],
        {},
    ),
    (
        "BM_elements",
        [E("Q.integer_elements"), E(f"BlockDiagMatrix({A},Identity(2))"), True],
        {},
    ),
    (
        "MatMul_elements",
        [
            E("Q.integer_elements"),
            E("Q.integer"),
            E(f"2*{A}"),
            E(f"Q.integer_elements({A})"),
        ],
        {},
    ),
    (
        "MatMul_elements",
        [E("Q.integer_elements"), E("Q.integer"), E(f"pi*{A}"), True],
        {},
    ),
]
