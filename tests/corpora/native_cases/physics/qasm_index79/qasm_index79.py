"""Source-legal unbound field receivers; no nominal Qasm owner."""

from _native_case_types import OB, T

CASES = [
    (
        "Qasm.index",
        [OB("sympy.physics.quantum.matrixcache.MatrixCache", labels=labels), target],
        {},
    )
    for labels, target in (
        ([T("q0"), T("q1"), T("q2")], T("q0")),
        ([T("q0"), T("q1"), T("q2")], T("q2")),
        ((T("q0"), T("q1")), T("q1")),
        (T("αb"), T("b")),
        ([], T("missing")),
        (None, T("q0")),
    )
]
CASES += [
    ("Qasm.index", [None, T("q0")], {}),
    ("Qasm.index", [], {}),
    ("Qasm.index", [None, T("q0")], {"unexpected": True}),
]
