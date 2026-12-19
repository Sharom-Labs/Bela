"""Matrix LPs, source bound branches, malformed dimensions and LP failures."""

from _native_case_types import E, M

CASES = [
    ("linprog", [[-1, -2], [[1, 1]], [3]], {"bounds": bounds})
    for bounds in [
        None,
        {},
        (0, None),
        (-1, 2),
        (None, None),
        (None, 2),
        (-1, None),
        [(0, None), (None, 3)],
        {0: (-2, 3)},
        {-1: (1, 2)},
        [(0, None), (0, None)],
        [],
        1,
        [[0, 1], [0, 2]],
        {4: (0, 1)},
        {0: [0, 1]},
        (3, 1),
    ]
]
CASES += [
    ("linprog", [[-1, -2], [[1, 1]], [3], [[1, -1]], [1]], {}),
    ("linprog", [M("((-1,-2),)"), M("((1,1),)"), M("((3,),)")], {}),
    ("linprog", [[1, 2]], {}),
    ("linprog", [[1, 2], None, [1]], {}),
    ("linprog", [[1, 2], [[1, 1]], [1], None, [1]], {}),
    ("linprog", [[1, 2], [[1]], [1]], {}),
    ("linprog", [[[1, 2], [3, 4]], [[1, 1]], [1]], {}),
    ("linprog", [[], [], []], {}),
    ("linprog", [[-1], [[-1]], [-1]], {}),
    ("linprog", [[1], [[1], [-1]], [0, -1]], {}),
    ("linprog", [[1], [[E("x")]], [1]], {}),
    ("linprog", [[1, 2], [[1, 1], [2, 1]], [1]], {}),
    ("linprog", [[1, 2], [[1, 1]], [1, 2]], {}),
    ("linprog", [[1, 2], [[1, 1]], [1], [[1]], [0]], {}),
]

CASES += [
    ("linprog", [objective], kwargs)
    for objective in [[1], [1, 2], [-1]]
    for kwargs in [{"bounds": None}, {"bounds": (0, None)}]
]
CASES += [("linprog", [value], {}) for value in [None, 1, True, "x", E("x"), {}]]
CASES += [
    ("_simplex", [[[2], [1]], [1, 1], [[-4]], [-1]], {"dual": dual})
    for dual in [False, True]
]
