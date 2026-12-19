"""Vector dot's scalar, dyadic, zero, callable and invalid-argument branches."""

from _native_case_types import ST, T
from _native_cases_data.vector.vector5.cases import DEL, ZERO, D, I, J, V, X

CASES = [
    ("Vector.dot", [a, b], {})
    for a, b in (
        (I, J),
        (I, I),
        (V, I),
        (I, D),
        (ZERO, D),
        (ZERO, I),
        (I, 2),
        (I, None),
    )
]
# Evaluate the captured function through the public callable slot in a fixture.
# A bare function's repr contains an address, not a stable reference value.
CASES.append(
    (
        "Vector.dot",
        [
            ST(
                "_obj_slot",
                ST("Vector.dot", I, DEL),
                T("call"),
                ST("vector.vector.VectorMul", X, I),
            ),
            J,
        ],
        {},
    )
)
