"""Low-level dense lattice kernels and bound DDM aliases."""

from _native_case_types import MRX, E, T

CASES = [
    (name, [MRX(rows, "ZZ")], options)
    for name in ["ddm_lll", "ddm_lll_transform", "DDM.lll", "DDM.lll_transform"]
    for rows, options in [
        ([[1, 0], [0, 1]], {}),
        ([[1, 2, 3], [4, 5, 6]], {}),
        ([[1, 2, 3], [4, 5, 6]], {"delta": E("2/3")}),
        ([[1, 2], [2, 4]], {}),
        ([[1], [2]], {}),
        ([[1, 2], [0, 1]], {"delta": E("1/4")}),
        ([[1, 2], [0, 1]], {"delta": E("1")}),
        ([[1, 2], [0, 1]], {"delta": None}),
        ([[1, 2], [0, 1]], {"delta": T("bad")}),
        ([[1, 2], [0, 1]], {"delta": E("a")}),
        ([[1, 2], [0, 1]], {"delta": E("oo")}),
    ]
]
CASES += [
    (name, [MRX([[1, 2], [0, 1]], "QQ")], {})
    for name in ["ddm_lll", "ddm_lll_transform", "DDM.lll", "DDM.lll_transform"]
]
