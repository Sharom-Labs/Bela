"""Read-only subresultant row helpers, using shared Poly construction."""

from _native_case_types import E, M

CASES = []
for row in (
    [],
    [0, 0],
    [0, 1, 2, 3, 0],
    [E("0.0"), 1, 2],
    [E("a"), 1],
    M("((0,1,2,3,0),)"),
):
    for degree in (-1, 0, 1, 2, 5):
        CASES.append(("row2poly", [row, degree, E("x")], {}))
for matrix in (
    M("()"),
    M("((0,0),)"),
    M("((0,2,3),)"),
    M("((0.0,2,3),)"),
    M("((a,0),)"),
):
    for degree in (-2, 0, 3, True, 2**90, 1.5, E("a")):
        CASES.append(("find_degree", [matrix, degree], {}))

for degree in (True, 1.5, 2**90):
    CASES.append(("row2poly", [[0, 1, 2], degree, E("x")], {}))
CASES.append(("row2poly", [[E("x"), 1], 1, E("x")], {}))
