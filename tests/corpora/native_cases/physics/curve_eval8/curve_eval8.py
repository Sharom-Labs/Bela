"""Concrete no-evaluation hooks return None without inspecting operands."""

from _native_case_types import C, E, T

SPECS = [
    ("FiberForceLengthActiveDeGroote2016", 13),
    ("FiberForceLengthPassiveDeGroote2016", 3),
    ("FiberForceLengthPassiveInverseDeGroote2016", 3),
    ("FiberForceVelocityDeGroote2016", 5),
    ("FiberForceVelocityInverseDeGroote2016", 5),
    ("TendonForceLengthDeGroote2016", 5),
    ("TendonForceLengthInverseDeGroote2016", 5),
]
CASES = [(name + ".eval", [C(name), *([E("x")] * arity)], {}) for name, arity in SPECS]
CASES += [
    (name + ".eval", [C(name), *([T("not sympifiable")] * arity)], {})
    for name, arity in SPECS
]
