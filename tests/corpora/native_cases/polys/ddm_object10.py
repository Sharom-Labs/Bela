"""DDM's general list-subclass storage and structural methods."""

from _native_case_types import FH, OB, D, T

KEY = "sympy.polys.matrices.ddm.DDM"
A = OB(KEY, [[1, 0], [2, 3]], (2, 2), D("ZZ"))
EMPTY = OB(KEY, [], (0, 3), D("ZZ"))
CASES = [
    ("DDM.applyfunc", [A, FH("f(x)"), D("QQ")], {}),
    ("DDM.applyfunc", [EMPTY, 3, D("ZZ")], {}),
    ("DDM.flat", [A], {}),
    ("DDM.flat", [EMPTY], {}),
    ("DDM.setitem", [A, 0, 1, 7], {}),
    ("DDM.setitem", [A, -1, -1, 9], {}),
    ("DDM.setitem", [A, 3, 0, 7], {}),
    ("DDM.__init__", [A, [[4, 5]], (1, 2), D("QQ")], {}),
    ("DDM.__init__", [A, [[4]], (1, 2), D("ZZ")], {}),
    ("DDM.__init__", [A, ((4,),), (1, 1), D("ZZ")], {}),
    ("DDM.__init__", [A, [], (0, -1), D("ZZ")], {}),
    ("DDM.__str__", [A], {}),
    ("DDM.__repr__", [A], {}),
    ("DDM.__eq__", [A, A], {}),
    ("DDM.__eq__", [A, OB(KEY, [[1, 0], [2, 3]], (2, 2), D("QQ"))], {}),
    ("DDM.__eq__", [A, T("not a matrix")], {}),
    ("DDM.__ne__", [A, EMPTY], {}),
]
