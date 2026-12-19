"""Recursive strategy trees with ordinary owned classes and callbacks."""

from _native_case_types import ST, E, T


def kind(value):
    return ST("_obj_class", value)


ADD = E("Lambda((x,y),x+y)")
MUL = E("Lambda((x,y),x*y)")
JOIN = {kind([]): ADD, kind(()): MUL}
CASES = [
    ("treeapply", [17, {}], {}),
    ("treeapply", [T("untouched"), {}], {}),
    ("treeapply", [[1, 2], {}], {}),
    ("treeapply", [[1, 2], JOIN], {}),
    ("treeapply", [(3, 4), JOIN], {}),
    ("treeapply", [[(3, 2), (4, 1)], JOIN], {}),
    ("treeapply", [([1, 2], [3, 4]), JOIN], {}),
    ("treeapply", [[(3, 2), (4, 1)], JOIN, E("Lambda(x,2*x)")], {}),
    ("treeapply", [[], {kind([]): E("Lambda((),42)")}], {}),
    ("treeapply", [(), {kind(()): E("Lambda((),42)")}], {}),
    ("treeapply", [1, None], {}),
    ("treeapply", [1, {}], {"leaf": E("Lambda(x,x+1)")}),
]
