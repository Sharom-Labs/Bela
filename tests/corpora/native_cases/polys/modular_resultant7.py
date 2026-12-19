"""Recursive modular resultant, including unlucky evaluation images."""

from _native_case_types import RG, D, X

CASES = []
for p in (0, 2, 3, 4, 5, 7, 11, 2**67 - 1):
    for f, g in (([1, 0, -2], [1, -1]), ([], [1, 1]), ([2], [3])):
        CASES.append(("dmp_zz_modular_resultant", [f, g, p, 0, D("ZZ")], {}))
    for f, g in (([[1], [1, 2]], [[2, 1], [3]]), ([[]], [[1], [1]]), ([[1]], [[2]])):
        CASES.append(("dmp_zz_modular_resultant", [f, g, p, 1, D("ZZ")], {}))
    CASES.append(
        (
            "IPolys.dmp_zz_modular_resultant",
            [RG("ZZ[x,y]"), X("ZZ[x,y]", "x+y+2"), X("ZZ[x,y]", "2*x*y+x+3"), p],
            {},
        )
    )
for p in (3, 5, 7, 11):
    CASES.append(
        (
            "dmp_zz_modular_resultant",
            [[[[1]], [[1], [1, 2]]], [[[1], [1]], [[1]]], p, 2, D("ZZ")],
            {},
        )
    )
    CASES.append(
        (
            "IPolys.dmp_zz_modular_resultant",
            [
                RG("ZZ[x,y,z]"),
                X("ZZ[x,y,z]", "x+y+z+2"),
                X("ZZ[x,y,z]", "(y+1)*x+1"),
                p,
            ],
            {},
        )
    )
