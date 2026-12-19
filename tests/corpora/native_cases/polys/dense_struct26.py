"""Raw dense structure; mutable inputs use existing general DDM list owners."""

from _native_case_types import OB, D, E


def matrix(rows, cols=None):
    return OB(
        "sympy.polys.matrices.ddm.DDM",
        rows,
        (len(rows), len(rows[0]) if rows else (cols or 0)),
        D("ZZ"),
    )


CASES = [
    ("ddm_transpose", [data], {})
    for data in (
        [],
        [[]],
        [[1, 2], [3, 4]],
        [[1, 2, 3], [4]],
        ((1, 2), (3, 4)),
        [[E("x"), None, True]],
    )
]
CASES += [
    (name, [matrix(left), right], {})
    for name in ("ddm_iadd", "ddm_isub")
    for left, right in (
        ([[1, 2], [3, 4]], [[5, 6], [7, 8]]),
        ([[1, 2]], [[3]]),
        ([], []),
        ([[1]], [[2, 3]]),
        ([[E("x"), 2**100]], [[E("y"), 2**100]]),
    )
]
CASES += [
    ("ddm_ineg", [matrix(rows)], {})
    for rows in ([[1, -2], [0, 3]], [], [[True, False]], [[E("x"), E("y")]])
]
CASES += [
    (name, [matrix(rows), factor], {})
    for name in ("ddm_imul", "ddm_irmul")
    for rows, factor in (
        ([[1, 2], [3, 4]], 3),
        ([], 2),
        ([[E("x"), E("y")]], E("z")),
        ([[1, 2]], 0),
    )
]
