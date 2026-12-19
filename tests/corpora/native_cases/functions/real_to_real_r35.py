"""Real and complex expression paths through the shared splitting helper."""

from _native_case_types import E

CASES = []
for name in ("erf", "erfc", "Ci"):
    for argument in ("1", "x", "1 + I"):
        for deep in (False, True):
            CASES.append(
                ("real_to_real_as_real_imag", [E(f"{name}({argument})"), deep], {})
            )
for value in (None, 1, E("1")):
    CASES.append(("real_to_real_as_real_imag", [value], {}))
