"""Oscillator energies use the real reduced-Planck constant class."""

from _native_case_types import E

CASES = [
    ("E_n", [0, E("omega")], {}),
    ("E_n", [3, E("omega")], {}),
    ("E_n", [E("n"), E("omega")], {}),
    ("E_n", [-1, 2], {}),
]
CASES.extend(
    [
        ("E_n", [True, 2], {}),
        ("E_n", [1, True], {}),
    ]
)
CASES.extend(
    [
        ("psi_n", [0, E("x"), E("m"), E("omega")], {}),
        ("psi_n", [1, E("x"), E("m"), E("omega")], {}),
        ("psi_n", [2, E("x"), E("m"), E("omega")], {}),
        ("psi_n", [E("n"), E("x"), E("m"), E("omega")], {}),
        ("psi_n", [1, 1, 2, 3], {}),
    ]
)
