"""Constructor, extraction, stacking and factorization shapes for DDM/SDM."""

from _native_case_types import DMX, MRX, D, K

CASES = []
for cls, sparse in (("DDM", False), ("SDM", True)):
    a = MRX([[1, 2], [3, 4]], "QQ", sparse)
    b = MRX([[2, 1], [1, 3]], "QQ", sparse)
    data = (((0, 0), (1, 1)), (2, 2))
    CASES += [
        (f"{cls}.from_ddm", [K(cls), MRX([[1, 0], [0, 2]], "QQ")], {}),
        (f"{cls}.from_dod", [K(cls), {0: {0: 1}, 1: {1: 2}}, (2, 2), D("ZZ")], {}),
        (f"{cls}.from_dok", [K(cls), {(0, 0): 1, (1, 1): 2}, (2, 2), D("ZZ")], {}),
        (f"{cls}.from_flat_nz", [K(cls), [1, 2], data, D("ZZ")], {}),
        (f"{cls}.to_flat_nz", [a], {}),
        (f"{cls}.zeros", [K(cls), (2, 3), D("QQ")], {}),
        (f"{cls}.ones", [K(cls), (2, 3), D("QQ")], {}),
        (f"{cls}.eye", [K(cls), (2, 3), D("QQ")], {}),
        (f"{cls}.eye", [K(cls), 3, D("ZZ")], {}),
        (f"{cls}.diag", [K(cls), [1, 0, 3], D("ZZ")], {}),
        (f"{cls}.getitem", [a, 0, 1], {}),
        (f"{cls}.getitem", [a, -1, -1], {}),
        (f"{cls}.getitem", [a, 2, 1], {}),
        (
            f"{cls}.extract",
            [a, [0, 1] if sparse else [1, 0, 1], [0, 1] if sparse else [1, 0]],
            {},
        ),
        (f"{cls}.extract", [a, [], [0, 1]], {}),
        (f"{cls}.hstack", [a, b], {}),
        (f"{cls}.vstack", [a, b], {}),
        (f"{cls}.hstack", [a], {}),
        (f"{cls}.vstack", [a], {}),
        (f"{cls}.to_dfm_or_ddm", [a], {}),
        (f"{cls}.fflu", [MRX([[2, 1], [0, 3]], "ZZ", sparse)], {}),
        (f"{cls}.qr", [a], {}),
        (f"{cls}.lu_solve", [a, b], {}),
        (f"{cls}.nullspace_from_rref", [MRX([[1, 0], [0, 1]], "QQ", sparse)], {}),
        (f"{cls}.nullspace_from_rref", [MRX([[0, 1, 0]], "QQ", sparse), [1]], {}),
    ]
    for method in ("zeros", "ones", "eye"):
        CASES.append((f"{cls}.{method}", [K(cls), (0, 3), D("ZZ")], {}))
    CASES.append(("DomainMatrix.from_rep", [K("DomainMatrix"), a], {}))
CASES += [
    ("SDM.diag", [K("SDM"), [1, 2], D("ZZ")], {"shape": (3, 4)}),
    ("DomainMatrix.to_ddm", [DMX([[1, 2], [3, 4]], "QQ")], {}),
    ("DomainMatrix.to_sdm", [DMX([[1, 2], [3, 4]], "QQ")], {}),
    ("DomainMatrix.to_dfm_or_ddm", [DMX([[1, 2], [3, 4]], "QQ")], {}),
    ("DomainMatrix.from_rep", [K("DomainMatrix"), DMX([[1]], "ZZ")], {}),
]
