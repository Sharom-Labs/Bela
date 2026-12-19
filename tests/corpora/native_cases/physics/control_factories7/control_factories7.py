"""Native transfer-function factories with real model returns."""

from _native_case_types import C, E

CASES = [
    (
        "TransferFunction.from_coeff_lists",
        [C("TransferFunction"), [1, 0, 2], [3, 2, 2, 1], E("s")],
        {},
    ),
    (
        "TransferFunction.from_coeff_lists",
        [C("TransferFunction"), [E("p"), 1], [2, 0, 4], E("s")],
        {},
    ),
    ("TransferFunction.from_zpk", [C("TransferFunction"), [0], [1, -1], 2, E("s")], {}),
    ("TransferFunction.from_zpk", [C("TransferFunction"), [], [], 3, E("s")], {}),
    (
        "TransferFunction.from_rational_expression",
        [C("TransferFunction"), E("(s+1)/(s**2+s+1)")],
        {},
    ),
    (
        "TransferFunction.from_rational_expression",
        [C("TransferFunction"), 10],
        {"var": E("s")},
    ),
]
