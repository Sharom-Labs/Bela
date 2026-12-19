"""Real mutable builtin containers in an ordinary Source-legal receiver."""

from _native_case_types import OB, T


def receiver():
    return OB(
        "sympy.physics.quantum.matrixcache.MatrixCache",
        labels=[],
        inits={},
    )


CASES = [
    ("Qasm.qubit", [receiver(), T("q0"), init], {})
    for init in (None, 0, False, T("+"), 1, [1])
]
CASES += [
    ("Qasm.qubit", [receiver(), [1], True], {}),
    ("Qasm.qubit", [receiver(), ([1],), True], {}),
    ("Qasm.qubit", [None, T("q0")], {}),
    ("Qasm.qubit", [receiver()], {}),
]
