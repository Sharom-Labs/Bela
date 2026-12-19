"""Genuine owned matrices with exact square-root and trace calculations."""

from _native_case_types import MM, OB, E

CASES = [
    ("fidelity", [MM(a), MM(b)], {})
    for a, b in (
        ("((1,0),(0,0))", "((1,0),(0,0))"),
        ("((1,0),(0,0))", "((0,0),(0,1))"),
        ("((1,0),(0,0))", "((1/2,1/2),(1/2,1/2))"),
        ("((1/2,0),(0,1/2))", "((1/2,0),(0,1/2))"),
        ("((1/2,I/4),(-I/4,1/2))", "((1/2,0),(0,1/2))"),
        ("((1,0),(0,1))", "((1,),)"),
        ("((1,2,3),(4,5,6))", "((1,2,3),(4,5,6))"),
    )
]
CASES += [
    ("fidelity", [a, b], {})
    for a, b in (
        (None, 3),
        (OB("sympy.physics.quantum.matrixcache.MatrixCache"), None),
        (E("x"), MM("((1,),)")),
        (MM("((1,),)"), E("ImmutableMatrix(((1,),))")),
    )
]
CASES += [("fidelity", [], {}), ("fidelity", [None, None], {"extra": True})]
