"""Native control kernels and actual retained TransferFunction constructors."""

from _native_case_types import ST, E

CASES = [
    ("phase_margin", [ST("control.TransferFunction", E(num), E(den), E("s"))], {})
    for num, den in [
        ("2", "s+1"),
        ("1", "s+1"),
        ("10", "s*(s+1)"),
        ("1", "2*s+1"),
        ("10", "s**2+2*s+1"),
        ("a", "s+1"),
        ("exp(-s)", "s+1"),
    ]
]
CASES += [("phase_margin", [1], {})]
CASES += [
    ("PIDController.doit", [ST("control.PIDController", *map(E, args))], {})
    for args in [
        ("1", "2", "3"),
        ("0", "0", "0"),
        ("k", "0", "0"),
        ("2", "3", "4", "1/5", "p"),
    ]
]
