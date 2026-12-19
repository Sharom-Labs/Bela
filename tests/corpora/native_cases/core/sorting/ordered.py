"""Lazy conservative ordering and node-count fixtures."""

from _native_case_types import E, M, T

CASES = [
    ("ordered", [values], {})
    for values in (
        [],
        [3, 1, 2, 1],
        [T("b"), T("a"), T("a")],
        [E("x+y"), E("x"), E("Float('1.2')")],
        [[1, 2], [1], []],
    )
]
CASES += [
    ("ordered", [[3, 1, 2], E("Lambda(x, 0)")], {"default": False}),
    ("ordered", [[3, 1, 2], E("Lambda(x, 0)")], {"default": False, "warn": True}),
    ("ordered", [[1, 1], E("Lambda(x, 0)")], {"default": False, "warn": True}),
    (
        "ordered",
        [[3, 1, 2], [E("Lambda(x, 0)"), E("Lambda(x, -x)")]],
        {"default": False},
    ),
    ("ordered", [[1, 2]], {"default": False}),
]
CASES += [
    (
        "ordered",
        [[M("[[1]]"), M("[[1]]")], E("Lambda(x, 0)")],
        {"default": False, "warn": True},
    ),
]
CASES += [
    ("_nodes", [value], {})
    for value in (
        E("x+y"),
        E("Float('1.2')"),
        E("Derivative(sin(x),x,x)"),
        [E("x"), E("Float('1.2')")],
        {T("x"): E("x+y")},
        T("abc"),
    )
]
