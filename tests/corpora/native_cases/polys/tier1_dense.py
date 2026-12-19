"""Dense kernels use existing general DDM list owners for mutable C inputs."""

from _native_case_types import OB, ST, D


def matrix(rows, domain="ZZ"):
    if domain != "ZZ":
        rows = [[ST("Domain.convert", D(domain), x) for x in row] for row in rows]
    return OB(
        "sympy.polys.matrices.ddm.DDM",
        rows,
        (len(rows), len(rows[0]) if rows else 0),
        D(domain),
    )


CASES = []
for rows in (
    [],
    [[0]],
    [[5]],
    [[1, 2], [3, 4]],
    [[0, 1], [2, 3]],
    [[2, 4], [1, 2]],
    [[2, 0, 1], [0, 3, 0], [1, 0, 4]],
):
    for domain in ("ZZ", "QQ"):
        for name in ("ddm_berk", "ddm_idet", "ddm_irref_den"):
            CASES.append((name, [matrix(rows, domain), D(domain)], {}))
for rows in (
    [[1]],
    [[1, 2], [3, 4]],
    [[0, 1], [2, 3]],
    [[2, 0, 1], [0, 3, 0], [1, 0, 4]],
):
    CASES.append(
        (
            "ddm_iinv",
            [
                matrix([[0] * len(rows) for _ in rows], "QQ"),
                matrix(rows, "QQ"),
                D("QQ"),
            ],
            {},
        )
    )
for rows in (
    [[1]],
    [[1, 2], [3, 4]],
    [[0, 1], [2, 3]],
    [[1, 2, 3], [2, 4, 6]],
    [[1, 2], [3, 4], [5, 6]],
):
    for domain in ("ZZ", "QQ"):
        CASES.append(
            (
                "ddm_ilu_split",
                [
                    matrix([[0] * len(rows) for _ in rows], domain),
                    matrix(rows, domain),
                    D(domain),
                ],
                {},
            )
        )
for rows in ([], [[1, 2]], [[1, 2], [3, 4]], [[2**80, -3], [0, 1]]):
    for i, j in ((0, 1), (1, 0), (0, 0)):
        CASES.append(("add_columns", [matrix(rows), i, j, 2, 3, 4, 5], {}))

# Invalid shapes must become ordinary adapter errors, never native unwinds.
for name in ("ddm_berk", "ddm_idet"):
    CASES.append((name, [matrix([[1, 2, 3], [4, 5, 6]], "QQ"), D("QQ")], {}))
CASES.append(
    (
        "ddm_iinv",
        [matrix([[0, 0], [0, 0]], "QQ"), matrix([[1, 2, 3], [4, 5, 6]], "QQ"), D("QQ")],
        {},
    )
)
