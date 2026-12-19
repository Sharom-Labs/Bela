"""Physics reference cases shared by both native adapters."""

from _native_case_types import E

CASES = [
    ("msigma", [1], {}),
    ("mgamma", [1], {}),
    ("pat_matrix", [2, 1, 0, 0], {}),
]
CASES += [
    ("mdft", [1], {}),
    ("mdft", [2], {}),
    ("mdft", [3], {}),
    ("msigma", [1.0], {}),
    ("msigma", [True], {}),
    ("msigma", [E("1.0")], {}),
    ("msigma", [0], {}),
    ("mgamma", [4], {}),
]

# PH1's formula-path regressions share the existing matrix API group.
CASES += [
    ("msigma", [1], {}),
    ("mgamma", [3], {}),
    ("pat_matrix", [E("m"), E("x"), E("y"), E("z")], {}),
]
