"""Unbound source methods accept structural receivers, including native CNF."""

from _native_case_types import OB, T

VALUES = [
    {},
    {0: [1]},
    [],
    [1, 2],
    None,
    (),
    (1,),
    T(""),
    T("dict"),
    0,
    False,
    set(),
    frozenset(),
]
CASES = [
    (
        "HolonomicFunction.is_singularics",
        [OB("sympy.assumptions.cnf.CNF", y0=value)],
        {},
    )
    for value in VALUES
]
CASES += [
    ("HolonomicFunction.is_singularics", [value], {})
    for value in [None, 1, T("x"), OB("sympy.assumptions.cnf.CNF")]
]
CASES += [
    ("HolonomicFunction.is_singularics", [], {}),
    ("HolonomicFunction.is_singularics", [None, None], {}),
    ("HolonomicFunction.is_singularics", [None], {"extra": 1}),
]
