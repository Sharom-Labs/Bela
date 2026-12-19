"""Cases of `sympy.polys.matrices.normalforms` (Smith and Hermite normal
forms of a `DomainMatrix`)."""

from _native_case_types import DMX, T

A = DMX([[12, 6, 4], [3, 9, 6], [2, 16, 14]], "ZZ")
B = DMX([[2, 0], [0, 6]], "ZZ")
R = DMX([[1, 2, 3], [4, 5, 6]], "ZZ")
Q = DMX([[2, 4], [6, 8]], "QQ")
S = DMX([[3, 0], [0, 2]], "ZZ")
Z = DMX([[0, 0], [0, 0]], "ZZ")
W = DMX([[2, 0], [1, 6]], "ZZ")
F = DMX([[1.5, 2.0], [3.0, 4.0]], "RR")

CASES = [
    ("dm_normalforms.smith_normal_form", [A], {}),
    ("dm_normalforms.smith_normal_form", [B], {}),
    ("dm_normalforms.smith_normal_form", [R], {}),
    ("dm_normalforms.smith_normal_form", [Q], {}),
    ("dm_normalforms.smith_normal_form", [S], {}),
    ("dm_normalforms.smith_normal_form", [Z], {}),
    ("dm_normalforms.smith_normal_form", [F], {}),
    ("dm_normalforms.smith_normal_form", [T("m")], {}),
    ("dm_normalforms.invariant_factors", [A], {}),
    ("dm_normalforms.invariant_factors", [R], {}),
    ("dm_normalforms.invariant_factors", [Q], {}),
    ("dm_normalforms.invariant_factors", [Z], {}),
    ("dm_normalforms.invariant_factors", [F], {}),
    ("dm_normalforms.smith_normal_decomp", [A], {}),
    ("dm_normalforms.smith_normal_decomp", [B], {}),
    ("dm_normalforms.smith_normal_decomp", [R], {}),
    ("dm_normalforms.smith_normal_decomp", [Q], {}),
    ("dm_normalforms.smith_normal_decomp", [F], {}),
    ("dm_normalforms.is_smith_normal_form", [A], {}),
    ("dm_normalforms.is_smith_normal_form", [B], {}),
    ("dm_normalforms.is_smith_normal_form", [S], {}),
    ("dm_normalforms.is_smith_normal_form", [Z], {}),
    ("dm_normalforms.is_smith_normal_form", [W], {}),
    ("dm_normalforms.is_smith_normal_form", [Q], {}),
    ("dm_normalforms.is_smith_normal_form", [T("m")], {}),
    ("dm_normalforms.hermite_normal_form", [A], {}),
    ("dm_normalforms.hermite_normal_form", [R], {}),
    ("dm_normalforms.hermite_normal_form", [B], {}),
    ("dm_normalforms.hermite_normal_form", [Z], {}),
    ("dm_normalforms.hermite_normal_form", [A], {"D": 30}),
    ("dm_normalforms.hermite_normal_form", [A], {"D": 30, "check_rank": True}),
    ("dm_normalforms.hermite_normal_form", [R], {"D": 6}),
    ("dm_normalforms.hermite_normal_form", [R], {"D": 6, "check_rank": True}),
    ("dm_normalforms.hermite_normal_form", [A], {"D": 0}),
    ("dm_normalforms.hermite_normal_form", [A], {"D": -3}),
    ("dm_normalforms.hermite_normal_form", [A], {"D": T("d")}),
    ("dm_normalforms.hermite_normal_form", [Q], {}),
    ("dm_normalforms.hermite_normal_form", [Q], {"D": 2}),
    ("dm_normalforms.hermite_normal_form", [T("m")], {}),
]

# Exercise determinant-certified dispatch and both inconclusive-minor fallbacks.
H32 = [
    [
        0
        if i > j
        else -(i + 2)
        if i == j == 0
        else i + 2
        if i == j
        else (i * 17 + j * 5) % 13 - 6
        for j in range(32)
    ]
    for i in range(32)
]
H32_singular = [row[:] for row in H32]
H32_singular[-1][-1] = 0
for rows in (
    H32,
    [[0] * 3 + row for row in H32],
    [row + [0] * 3 for row in H32],
    H32_singular,
):
    CASES.append(("dm_normalforms.hermite_normal_form", [DMX(rows, "ZZ")], {}))

S32 = [
    [(-1 if i % 2 else 1) * (i + 2) if i == j else 0 for j in range(32)]
    for i in range(32)
]
S32_singular = [row[:] for row in S32]
S32_singular[-1][-1] = 0
for rows in (
    S32,
    [[0] * 3 + row for row in S32],
    [row + [0] * 3 for row in S32],
    S32_singular,
):
    CASES.append(("dm_normalforms.smith_normal_form", [DMX(rows, "ZZ")], {}))
    CASES.append(("dm_normalforms.invariant_factors", [DMX(rows, "ZZ")], {}))
