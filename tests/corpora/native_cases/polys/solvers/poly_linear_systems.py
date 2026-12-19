"""Linear ring systems, inferred fields, coefficient matrix edge cases."""

from _native_case_types import DP, RG, D, E, X

CASES = []
for domain in ["QQ", "GF(5)", "RR"]:
    parent = DP(domain, "x", "y")
    for equations in [
        ["x+y-2", "x-y"],
        ["x+y-2"],
        ["x-1", "x-2"],
        ["x*y-1"],
        [],
        ["0"],
    ]:
        for raw in [True, False]:
            CASES.append(
                (
                    "solve_lin_sys",
                    [[X(parent, e) for e in equations], RG(domain + "[x,y]")],
                    {"_raw": raw},
                )
            )
CASES += [
    ("solve_lin_sys", [[X(DP("QQ", "x", "y"), "x+y-1")], D("QQ[x,y]")], {}),
    ("solve_lin_sys", [[X(DP("ZZ", "x"), "x-1")], RG("ZZ[x]")], {}),
    (
        "eqs_to_matrix",
        [
            [{E("x"): 1, E("y"): 1}, {E("x"): 1, E("y"): -1}],
            [0, -1],
            [E("x"), E("y")],
            D("ZZ"),
        ],
        {},
    ),
    ("eqs_to_matrix", [[{E("x"): 2}, {E("y"): 3}], [4], [E("x"), E("y")], D("ZZ")], {}),
    ("eqs_to_matrix", [[{E("x"): 2}], [4], [E("x"), E("x")], D("ZZ")], {}),
    ("eqs_to_matrix", [[{E("z"): 2}], [4], [E("x")], D("ZZ")], {}),
    ("eqs_to_matrix", [[], [], [], D("QQ")], {}),
]
CASES += [
    ("sympy_eqs_to_ring", [[E(e) for e in equations], [E("x"), E("y")]], {})
    for equations in [
        ["x-y", "x+a*y"],
        ["x+y-2", "x-y"],
        ["sqrt(2)*x+y-1"],
        ["sin(a)*x+y"],
    ]
]
