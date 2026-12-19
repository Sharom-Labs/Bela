"""General dense/sparse traversal, stored zero entries and slice structure."""

from _native_case_types import OB, ST, D

DENSE = OB("sympy.polys.matrices.ddm.DDM", [[0, 2, 3], [4, 0, 6]], (2, 3), D("ZZ"))
SPARSE = OB(
    "sympy.polys.matrices.sdm.SDM", {1: {2: 6, 0: 4}, 0: {1: 2, 0: 0}}, (2, 3), D("ZZ")
)
DE = OB("sympy.polys.matrices.ddm.DDM", [], (0, 3), D("ZZ"))
SE = OB("sympy.polys.matrices.sdm.SDM", {}, (0, 3), D("ZZ"))
ALL = ST("_slice_new", None, None, None)
REVERSE = ST("_slice_new", None, None, -1)
SKIP = ST("_slice_new", 0, 3, 2)
ZERO = ST("_slice_new", None, None, 0)
CASES = [
    ("DDM.flatiter", [DENSE], {}),
    ("DDM.flatiter", [DE], {}),
    ("DDM.iter_values", [DENSE], {}),
    ("DDM.iter_values", [DE], {}),
    ("DDM.iter_items", [DENSE], {}),
    ("DDM.iter_items", [DE], {}),
    ("SDM.iter_values", [SPARSE], {}),
    ("SDM.iter_values", [SE], {}),
    ("SDM.iter_items", [SPARSE], {}),
    ("SDM.iter_items", [SE], {}),
    ("DDM.extract_slice", [DENSE, REVERSE, SKIP], {}),
    ("DDM.extract_slice", [DE, ALL, REVERSE], {}),
    ("DDM.extract_slice", [DENSE, ALL, ZERO], {}),
    ("SDM.extract_slice", [SPARSE, REVERSE, SKIP], {}),
    ("SDM.extract_slice", [SE, ALL, REVERSE], {}),
    ("SDM.extract_slice", [SPARSE, ALL, ZERO], {}),
]

CASES.append(
    (
        "SDM.extract_slice",
        [
            OB("sympy.polys.matrices.sdm.SDM", {1.0: {2.0: 7}}, (3, 4), D("ZZ")),
            ALL,
            ALL,
        ],
        {},
    )
)
