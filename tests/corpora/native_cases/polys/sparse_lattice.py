"""Sparse lattice reductions without Python dense intermediate matrices."""

from _native_case_types import MRX, E

CASES = []
for matrix in (
    MRX([[1, 2, 3], [3, 5, 7]], "ZZ", sparse=True),
    MRX([[1, 0], [0, 1]], "ZZ", sparse=True),
    MRX([[1, 2], [2, 4]], "ZZ", sparse=True),
    MRX([[1], [2]], "ZZ", sparse=True),
    MRX([[1, 2]], "QQ", sparse=True),
    MRX([], "ZZ", sparse=True, shape=(0, 2)),
):
    for delta in (None, E("Rational(1,2)"), E("Rational(1,4)"), 1):
        for name in ("SDM.lll", "SDM.lll_transform"):
            CASES.append((name, [matrix], {} if delta is None else {"delta": delta}))
