"""Placeholder initializers accept any receiver/input and do nothing."""

from _native_case_types import OB, E

CASES = []
for name in ("_GMPYInteger", "_GMPYRational"):
    receiver = OB("sympy.polys.domains.groundtypes." + name, None, retained=[1, 2])
    CASES += [
        (name + ".__init__", [receiver, None], {}),
        (name + ".__init__", [receiver, E("x + 1")], {}),
        (name + ".__init__", [receiver, {"x": [1, 2]}], {}),
        (name + ".__init__", [None, []], {}),
    ]
