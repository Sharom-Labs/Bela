"""Quantum indexing uses the actual argument containers and item protocols."""

from _native_case_types import T

from _native_cases_data.physics.quantum6.quantum6 import DENSITY

CASES = [
    ("Density." + method, [DENSITY, index], {})
    for method in ("get_state", "get_prob")
    for index in (0, 1, -1, True, 10**100, 1.5)
]

CASES.extend(
    ("kmp_table", [word], {})
    for word in (
        T(""),
        T("ababcabab"),
        [],
        [1, 2, 1, 2, 1],
        (1, 1, 1, 1),
        tuple(T(ch) for ch in "abcdabd"),
        [T(ch) for ch in "PARTICIPATE IN PARACHUTE"],
        {0: 1, 1: 1, 2: 2, 3: 1},
        {1: 1, 2: 2, 3: 3},
    )
)
