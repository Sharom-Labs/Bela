"""Real field receivers and canonical iterable/label domains."""

from _native_case_types import OB, T

CASES = [
    (
        "Qasm.indices",
        [OB("sympy.physics.quantum.matrixcache.MatrixCache", labels=labels), targets],
        {},
    )
    for targets, labels in (
        ([T("q0"), T("q2")], [T("q0"), T("q1"), T("q2")]),
        ((T("q1"), T("q0"), T("q1")), (T("q0"), T("q1"))),
        (T("bα"), T("αb")),
        ([], None),
        ([], []),
        ([T("q0"), T("missing")], [T("q0")]),
        (None, []),
    )
]
CASES += [
    ("Qasm.indices", [None, []], {}),
    ("Qasm.indices", [], {}),
    ("Qasm.indices", [None, []], {"unexpected": True}),
]
