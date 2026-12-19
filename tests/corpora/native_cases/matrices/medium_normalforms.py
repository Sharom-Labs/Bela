"""Integer Hermite forms, modular/rank paths and source conversions."""

from _native_case_types import MM, D, E, M, T

CASES = [
    ("hermite_normal_form", [matrix], kwargs)
    for matrix in [
        M("((12,6,4),(3,9,6),(2,16,14))"),
        MM("((2,4),(6,8))"),
        E("ImmutableMatrix([[1,2,3],[4,5,6]])"),
        M("((1,2),(2,4))"),
        M("((1,),(2,))"),
        E("ImmutableMatrix(0,3,[])"),
        M("((x,1),(0,1))"),
    ]
    for kwargs in [{}, {"D": 8}, {"D": 8, "check_rank": True}]
]
CASES += [
    ("hermite_normal_form", [M("((2,4),(6,8))")], {"D": modulus})
    for modulus in [
        None,
        0,
        -1,
        True,
        False,
        8.5,
        E("Rational(17,2)"),
        E("Integer(8)"),
        T("8"),
        E("x"),
    ]
]

CASES += [
    ("smith_normal_form", [matrix], kwargs)
    for matrix in [
        M("((12,6,4),(3,9,6),(2,16,14))"),
        MM("((2,4),(6,8))"),
        E("ImmutableMatrix([[1,2,3],[4,5,6]])"),
        M("((1,2),(2,4))"),
        M("((x,1),(0,x**2))"),
        E("ImmutableMatrix(0,3,[])"),
    ]
    for kwargs in [{}, {"domain": D("ZZ")}, {"domain": D("QQ")}, {"domain": D("QQ[x]")}]
]
CASES += [("smith_normal_form", [bad], {}) for bad in [None, 1, [], E("x")]]

CASES += [
    ("smith_normal_form", [], {}),
    ("smith_normal_form", [M("((1,2),(3,4))"), None, None], {}),
    ("smith_normal_form", [], {"m": M("((1,2),(3,4))"), "domain": D("ZZ")}),
    ("smith_normal_form", [M("((1,2),(3,4))")], {"unknown": True}),
    ("smith_normal_form", [E("ImmutableSparseMatrix([[0,2],[0,0]])")], {}),
]

CASES += [
    ("smith_normal_decomp", args, kwargs)
    for op, args, kwargs in list(CASES)
    if op == "smith_normal_form"
]
