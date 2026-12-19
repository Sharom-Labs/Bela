"""Matrix row/column selectors, including negative and sequence indices."""

from _native_case_types import E, M

CASES = [
    (f"{cls}.{method}", [M("((1,2),(3,4))"), index], {})
    for cls in ["MatrixBase", "MatrixShaping"]
    for method in ["row", "col"]
    for index in [
        0,
        -1,
        2,
        -3,
        True,
        False,
        [1, 0, 1],
        [True, False],
        [],
        1.5,
        E("i"),
        E("Tuple(1, 0)"),
    ]
]
