"""Real owned field records, Source-legal unbound receivers, no Qasm stand-ins."""

from _native_case_types import MM, OB, E

CASES = [
    (
        "Qasm.get_circuit",
        [OB("sympy.physics.quantum.matrixcache.MatrixCache", circuit=circuit)],
        {},
    )
    for circuit in (
        [],
        [2, 3, 4],
        (2, 5),
        [E("x"), E("y"), E("x")],
        [E("Symbol('A',commutative=False)"), E("Symbol('B',commutative=False)")],
        [MM("((1,2),(0,1))"), MM("((2,0),(3,1))")],
        [E("x"), MM("((1,2),(0,1))")],
        [MM("((1,2),(0,1))"), MM("((1,2,3),)")],
        [2.5, 2],
        [None],
        None,
    )
]
CASES += [
    ("Qasm.get_circuit", [None], {}),
    ("Qasm.get_circuit", [], {}),
    ("Qasm.get_circuit", [None], {"extra": True}),
]
