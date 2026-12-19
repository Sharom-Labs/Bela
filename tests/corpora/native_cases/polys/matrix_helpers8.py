"""Stateless matrix helpers using existing domain and sparse-matrix codecs."""

from _native_case_types import DMX, E

CASES = []
for rows in (
    [[1]],
    [[0]],
    [[-1]],
    [[3, 2], [0, 2]],
    [[3, 3], [0, 2]],
    [[3, -1], [0, 2]],
    [[3, 2], [1, 2]],
    [[1, 0, 0]],
    [[3, 0], [0, 0]],
    [[2**60, 2**59], [0, 2]],
):
    for dom in ("ZZ", "QQ"):
        CASES.append(("is_sq_maxrank_HNF", [DMX(rows, dom)], {}))

x, y = E("x"), E("y")
for coeffs, rhs, syms in (
    ([], [], []),
    ([{}], [0], [x]),
    ([{x: 2, y: 3}], [4], [x, y]),
    ([{}, {x: 2}, {}], [0, 0, 0], [x]),
    ([{x: 0}, {y: 1}], [0, 2], [x, y]),
    ([{x: 1}], [1], [x, x]),
    ([{x: 1}, {y: E("sqrt(2)")}], [0], [x, y]),
    ([{x: E("sqrt(2)"), y: E("sqrt(3)")}], [E("sqrt(6)")], [x, y]),
    ([{x: E("1/3")}], [E("2/5")], [x]),
    ([{x: E("a")}], [E("1/a")], [x]),
    ([{x: 1.0}], [1], [x]),
    ([{x: E("1.0")}], [E("1")], [x]),
    ([{x: 1}], [0], [y]),
    ([{}], [1, 2], []),
):
    CASES.append(("sympy_dict_to_dm", [coeffs, rhs, syms], {}))
for c, r in (
    (E("1"), 1),
    (1.0, E("1")),
    (E("1.0"), 1),
    (E("I"), 2),
    (E("sin(a)"), E("cos(a)")),
    (E("sqrt(2) + sqrt(3)"), E("sqrt(5)")),
):
    CASES.append(("sympy_dict_to_dm", [[{x: c}], [r], [x]], {}))
