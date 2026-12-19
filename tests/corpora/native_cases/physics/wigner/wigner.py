"""Physics reference cases shared by both native adapters."""

from _native_case_types import E

CASES = [
    ("wigner_3j", [2, 6, 4, 0, 0, 0], {}),
    ("wigner_3j", [2, 6, 4, 0, 0, 1], {}),
    ("clebsch_gordan", [E("3 / 2"), E("1 / 2"), 2, E("3 / 2"), E("1 / 2"), 2], {}),
    ("clebsch_gordan", [E("3 / 2"), E("1 / 2"), 1, E("3 / 2"), E("-1 / 2"), 1], {}),
    ("clebsch_gordan", [E("3 / 2"), E("1 / 2"), 1, E("-1 / 2"), E("1 / 2"), 0], {}),
    ("racah", [3, 3, 3, 3, 3, 3], {}),
    ("wigner_6j", [3, 3, 3, 3, 3, 3], {}),
    ("wigner_6j", [5, 5, 5, 5, 5, 5], {}),
    ("gaunt", [1, 0, 1, 1, 0, E("-1")], {}),
    ("real_gaunt", [1, 1, 2, E("-1"), 1, E("-2")], {}),
    ("real_gaunt", [10, 10, 20, E("-9"), E("-9"), 0], {"prec": 64}),
]
CASES += [
    ("wigner_d_small", [E("1/2"), E("pi/2")], {}),
    ("wigner_d_small", [1, 2], {}),
    ("wigner_d", [1, E("a"), E("b"), E("g")], {}),
    ("wigner_3j", [E("1/3"), 1, 1, 0, 0, 0], {}),
    ("wigner_6j", [1, 1, 1, 1, 1, E("1/3")], {}),
    ("gaunt", [E("1/2"), 0, 0, 0, 0, 0], {}),
]
CASES += [
    ("wigner_d_small", [1, True], {}),
    ("wigner_d", [1, 0, True, 0], {}),
    ("wigner_d_small", [1, 10**400], {}),
]
