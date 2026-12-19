"""Argument quantifiers: nonempty, atomic and unsympified fact shapes."""

from _native_case_types import E

CASES = [
    (name, [E("x"), E("x>0"), E("x*y")], {})
    for name in ("allargs", "anyarg", "exactlyonearg")
]
CASES += [
    (name, [E("x"), E("Q.positive(x)"), E("x*y")], {})
    for name in ("allargs", "anyarg", "exactlyonearg")
]
CASES += [
    (name, [E("x"), E("x>0"), E("y")], {})
    for name in ("allargs", "anyarg", "exactlyonearg")
]
CASES += [
    (name, [E("x"), True, E("x*y")], {})
    for name in ("allargs", "anyarg", "exactlyonearg")
]
