"""Real native coefficient heads; numeric values, symbolic errors and hints."""

from _native_case_types import ST, E

CASES = []
for cls, args in [
    ("CG", [1, 0, 1, 0, 0, 0]),
    ("Wigner3j", [1, 0, 1, 0, 0, 0]),
    ("Wigner6j", [1, 1, 1, 1, 1, 1]),
]:
    receiver = ST("quantum." + cls, *args)
    CASES.append((cls + ".doit", [receiver], {}))
    CASES.append((cls + ".doit", [receiver], {"deep": False}))
    CASES.append((cls + ".doit", [ST("quantum." + cls, E("x"), *args[1:])], {}))
