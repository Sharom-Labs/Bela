"""Berkowitz charpoly forwards x and deliberately ignores simplify."""

from _native_case_types import E, M, T

CASES = [
    ("MatrixBase.berkowitz_charpoly", [matrix], {})
    for matrix in [M([[1, 2], [3, 4]]), M([[1]]), M([]), M([[1, 2, 3]])]
]
CASES.extend(
    [
        ("MatrixBase.berkowitz_charpoly", [M([[1, 2], [3, 4]]), E("z")], {}),
        ("MatrixBase.berkowitz_charpoly", [M([[1, 2], [3, 4]]), T("t"), None], {}),
        ("MatrixBase.berkowitz_charpoly", [M([[1, 2], [3, 4]])], {"simplify": 7}),
        ("MatrixBase.berkowitz_charpoly", [M([[1]])], {"unknown": 1}),
        ("MatrixBase.berkowitz_charpoly", [None], {}),
        ("MatrixBase.berkowitz_charpoly", [1], {}),
        ("MatrixBase.berkowitz_charpoly", [T("x")], {}),
        ("MatrixBase.berkowitz_charpoly", [], {}),
    ]
)
