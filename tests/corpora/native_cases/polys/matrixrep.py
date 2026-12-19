"""DDM/SDM shapes, reference-checked in Python and generated C clients."""

from _native_case_types import MRX, D, K, X

CASES = []
for cls, sparse in (("DDM", False), ("SDM", True)):
    a = MRX([[1, 2], [3, 4]], "QQ", sparse)
    b = MRX([[2, 1], [1, 3]], "QQ", sparse)
    rectangular = MRX([[1, 2, 3], [0, 0, 1]], "QQ", sparse)
    for method in (
        "copy",
        "to_ddm",
        "to_sdm",
        "to_list",
        "to_list_flat",
        "to_dod",
        "to_dok",
        "transpose",
        "neg",
        "nnz",
        "scc",
        "is_zero_matrix",
        "is_upper",
        "is_lower",
        "is_diagonal",
        "diagonal",
        "det",
        "inv",
        "charpoly",
        "rref",
        "nullspace",
        "rref_den",
        "lu",
    ):
        CASES.append((f"{cls}.{method}", [a], {}))
    for method in ("add", "sub", "matmul", "mul_elementwise"):
        CASES.append((f"{cls}.{method}", [a, b], {}))
    for method in ("mul", "rmul"):
        CASES.append((f"{cls}.{method}", [a, X("QQ", "2/3")], {}))
    CASES += [
        (f"{cls}.convert_to", [a, D("ZZ")], {}),
        (f"{cls}.particular", [rectangular], {}),
        (f"{cls}.particular", [MRX([[1, 0, 3], [0, 1, 2]], "QQ", sparse)], {}),
        (f"{cls}.from_list", [K(cls), [[1, 2], [0, 3]], (2, 2), D("ZZ")], {}),
        (f"{cls}.from_list_flat", [K(cls), [1, 2, 0, 3], (2, 2), D("ZZ")], {}),
        (f"{cls}.from_list", [K(cls), [], (0, 3), D("QQ")], {}),
        (f"{cls}.from_list_flat", [K(cls), [], (2, 0), D("QQ")], {}),
        (f"{cls}.rref", [rectangular], {}),
        (f"{cls}.nullspace", [MRX([[0, 1, 2], [0, 0, 1]], "QQ", sparse)], {}),
        (f"{cls}.det", [rectangular], {}),
        (f"{cls}.inv", [MRX([[1, 2], [2, 4]], "QQ", sparse)], {}),
        (f"{cls}.convert_to", [MRX([[X("QQ", "1/2")]], "QQ", sparse), D("ZZ")], {}),
    ]
    for method in (
        "to_list",
        "to_list_flat",
        "to_dod",
        "to_dok",
        "transpose",
        "nnz",
        "diagonal",
    ):
        for shape, cells in (
            ((0, 3), []),
            ((2, 0), [[], []]),
            ((2, 2), [[0, 0], [0, 0]]),
        ):
            CASES.append((f"{cls}.{method}", [MRX(cells, "QQ", sparse, shape)], {}))
    CASES.append((f"{cls}.rref_den", [MRX([[2, 1], [0, 3]], "ZZ", sparse)], {}))
