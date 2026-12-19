"""Unary interval functions: numbers, interval domains/validity and bad types."""

from _capi_native_tests.model import RO, E, T

CLASS = "sympy.plotting.intervalmath.interval_arithmetic.interval"
NAMES = (
    "Abs",
    "acos",
    "asin",
    "atan",
    "ceil",
    "exp",
    "floor",
    "log",
    "log10",
    "sinh",
    "sin",
    "sqrt",
    "acosh",
    "atanh",
    "cosh",
)
CASES = []
for name in NAMES:
    op = "intervalmath." + name
    for number in (-2, -1, -0.5, 0, 0.5, 1, 2, True, False):
        CASES.append((op, [number], {}))
    for start, end in ((-2, -1), (-1, 0.5), (0, 2), (-1, 1), (1, 3), (0.5, 0.5)):
        for valid in (True, False, None):
            CASES.append((op, [RO(CLASS, start=start, end=end, is_valid=valid)], {}))
    for bad in (T("x"), None, E("x"), [], {}, E("1")):
        CASES.append((op, [bad], {}))
    CASES.extend(
        [
            (op, [], {}),
            (op, [1, 2], {}),
            (op, [], {"x": 1}),
            (op, [1], {"unknown": True}),
        ]
    )


CASES += [
    ("intervalmath.sin", [RO(CLASS, start=start, end=end, is_valid=valid)], {})
    for start, end in [
        (-10.0, 10.0),
        (1.0, 2.0),
        (4.0, 5.0),
        (0.0, 7.0),
        (-float("inf"), float("inf")),
        (float("nan"), float("nan")),
    ]
    for valid in [True, False, None]
]

CASES += [
    ("intervalmath.cos", args, kwargs)
    for op, args, kwargs in list(CASES)
    if op == "intervalmath.sin"
]
