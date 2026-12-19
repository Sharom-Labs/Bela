"""Actual native free groups; standalone embeddings have no globals to inject."""

from _native_case_types import E, T

CASES = [
    ("vfree_group", [value], {})
    for value in [
        T("d15_a"),
        T("d15_a,d15_b"),
        T("d15_g:3"),
        T(""),
        T("d15_a,d15_a"),
        E("d15_x"),
        [E("d15_x"), E("d15_y")],
        (E("d15_x"), E("d15_y")),
        None,
        False,
        True,
        0,
        1,
        0.5,
        [],
        (),
        {},
        [1],
        [None],
        E("sin(d15_x)"),
    ]
]
CASES += [("vfree_group", args, {}) for args in [[], [1, 2]]]
