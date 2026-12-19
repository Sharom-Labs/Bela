"""Prime fields, composite rings, empty matrices, validation order and errors."""

from _native_case_types import MM, E, M, T

CASES = [
    ("RepMatrix.inv_mod", [matrix, modulus], {})
    for matrix in [
        M("((1,2),(3,4))"),
        MM("((1,2),(3,4))"),
        E("ImmutableMatrix([[1,2],[3,4]])"),
    ]
    for modulus in [
        3,
        5,
        6,
        9,
        1,
        0,
        -5,
        True,
        5.0,
        T("5"),
        E("x"),
        E("2**80+7"),
        E("1208925819614629174706183"),
        1208925819614629174706183,
    ]
]
CASES += [
    ("RepMatrix.inv_mod", [matrix, modulus], {})
    for matrix in [
        M("((1,2),)"),
        M("((1/2,0),(0,1))"),
        M("((1.0,0),(0,1))"),
        M("((x,0),(0,1))"),
        M("((0,0),(0,0))"),
        E("ImmutableMatrix(0,0,[])"),
    ]
    for modulus in [1, 5, 6]
]
