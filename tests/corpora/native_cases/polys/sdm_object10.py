"""SDM's general dict-subclass state and structural operations."""

from _native_case_types import FH, OB, ST, D

KEY = "sympy.polys.matrices.sdm.SDM"
A = OB(KEY, {0: {1: 2}, 1: {0: 3}}, (2, 2), D("ZZ"))
EMPTY = OB(KEY, {}, (0, 3), D("ZZ"))
CASES = [
    ("SDM.new", [ST("_obj_class", A), {0: {1: 7}}, (2, 2), D("ZZ")], {}),
    ("SDM.new", [ST("_obj_class", A), {2: {1: 7}}, (2, 2), D("ZZ")], {}),
    ("SDM.applyfunc", [A, FH("f(x)"), D("QQ")], {}),
    ("SDM.applyfunc", [EMPTY, 3, D("ZZ")], {}),
    ("SDM.setitem", [A, 0, 1, 7], {}),
    ("SDM.setitem", [A, -1, -1, 9], {}),
    ("SDM.setitem", [A, 0, 1, 0], {}),
    ("SDM.setitem", [A, 3, 0, 7], {}),
    ("SDM.__init__", [A, {0: {0: 4}}, [2, 2], D("QQ")], {}),
    ("SDM.__init__", [A, {1: {0: 4}}, (1, 2), D("ZZ")], {}),
    ("SDM.__init__", [A, {0: {2: 4}}, (1, 2), D("ZZ")], {}),
    ("SDM.__str__", [A], {}),
    ("SDM.__repr__", [A], {}),
]
