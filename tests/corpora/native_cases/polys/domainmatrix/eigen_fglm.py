"""Domain eigenvectors and FGLM over owned matrix/ring elements."""

from _native_case_types import DMX, DP, RG, E, O, T, X

CASES = [
    ("dom_eigenvects", [DMX(rows, domain)], options)
    for rows, domain in [
        ([[1, 0], [0, 2]], "QQ"),
        ([[1, 1], [0, 1]], "QQ"),
        ([[0, -1], [1, 0]], "QQ"),
        ([[0, 2], [1, 0]], "QQ"),
        ([[1, 0, 0], [0, 2, 0], [0, 0, 2]], "QQ"),
        ([[1, 0], [0, 2]], "ZZ"),
        ([[1, 2]], "QQ"),
    ]
    for options in [{}, {"l": E("z")}]
]
CASES += [
    ("dom_eigenvects", [DMX(rows, "QQ")], {"l": generator})
    for rows in [[[1, 0], [0, 2]], [[0, -1], [1, 0]]]
    for generator in [None, 0, T("z")]
]
CASES += [
    (
        "matrix_fglm",
        [[X(DP(domain, "x", "y"), f) for f in basis], RG(domain + "[x,y]"), O(order)],
        {},
    )
    for domain in ["QQ", "GF(5)"]
    for basis in [["x-y**2", "y**3-1"], ["x**2-1", "y**2-1"]]
    for order in ["lex", "grlex", "grevlex"]
]
