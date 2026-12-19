"""Direct Riccati helpers, including exact redundant-solution returns."""

from _native_case_types import E, M

CASES = [
    ("compute_m_ybar", [E("x"), [], [[2, 3]], 0], {}),
    ("compute_m_ybar", [E("x"), [0], [[1, 2], [3, 5]], 0], {}),
    ("compute_m_ybar", [E("x"), [0, 1], [[1], [2], [3, 4, 9]], 1], {}),
    ("compute_m_ybar", [E("x"), [], [[7]], -1], {}),
    ("compute_m_ybar", [E("x"), [], [], 0], {}),
    ("compute_m_ybar", [E("x"), [], [[]], 0], {}),
    ("compute_m_ybar", [E("x"), [], [[1]], 1], {}),
    ("linsolve_dict", [[E("x+y-3"), E("x-y-1")], [E("x"), E("y")]], {}),
    ("linsolve_dict", [[E("x+y-3")], [E("x"), E("y")]], {}),
    ("linsolve_dict", [[E("x-1"), E("x-2")], [E("x")]], {}),
    ("linsolve_dict", [[], [E("x")]], {}),
    ("linsolve_dict", [M("((1, 1, 3), (1, -1, 1))"), [E("x"), E("y")]], {}),
    ("remove_redundant_sols", [E("1/x"), E("1/x"), E("x")], {}),
    ("remove_redundant_sols", [E("1/x"), E("2/x"), E("x")], {}),
    ("remove_redundant_sols", [E("-1/(x+C1)"), E("-1/x"), E("x")], {}),
    ("remove_redundant_sols", [E("-1/x"), E("-1/(x+C1)"), E("x")], {}),
    ("remove_redundant_sols", [E("a*x"), E("b*x"), E("x")], {}),
]

CASES += [
    ("get_gen_sol_from_part_sol", [[], 1, E("x")], {}),
    ("get_gen_sol_from_part_sol", [[], None, None], {}),
    ("get_gen_sol_from_part_sol", [[0], 1, E("x")], {}),
    ("get_gen_sol_from_part_sol", [[0], 2, E("x")], {}),
    ("get_gen_sol_from_part_sol", [[E("1/x")], 0, E("x")], {}),
    ("get_gen_sol_from_part_sol", [[E("1/x"), E("2/x")], 1, E("x")], {}),
    ("get_gen_sol_from_part_sol", [[E("1/x"), E("2/x")], None, E("x")], {}),
    (
        "get_gen_sol_from_part_sol",
        [[E("1/x"), E("-1/x"), E("2/x"), None], None, None],
        {},
    ),
    ("get_gen_sol_from_part_sol", [[E("1/x"), E("-1/x"), E("2/x")], 1, E("x")], {}),
]
