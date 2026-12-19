"""Real generic field records, not nominal Qasm stand-ins or canned callbacks."""

from _native_case_types import OB, E, T

CASES = [
    (
        "Qasm.get_labels",
        [OB("sympy.physics.quantum.matrixcache.MatrixCache", labels=labels)],
        {},
    )
    for labels in (
        [],
        [T("q0"), T("q1"), T("q2")],
        (T("a"), T("b")),
        T("abc"),
        [E("x"), None, 3],
        None,
    )
]
CASES += [
    ("Qasm.get_labels", [None], {}),
    ("Qasm.get_labels", [], {}),
    ("Qasm.get_labels", [None], {"unexpected": True}),
]
