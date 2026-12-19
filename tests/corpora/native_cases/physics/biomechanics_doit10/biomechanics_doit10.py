"""Seven previously uncovered curve evaluations: native heads, flags and errors."""

from _native_case_types import ST, E

CURVES = {
    "FiberForceLengthActiveDeGroote2016": 12,
    "FiberForceLengthPassiveDeGroote2016": 2,
    "FiberForceLengthPassiveInverseDeGroote2016": 2,
    "FiberForceVelocityDeGroote2016": 4,
    "FiberForceVelocityInverseDeGroote2016": 4,
    "TendonForceLengthDeGroote2016": 4,
    "TendonForceLengthInverseDeGroote2016": 4,
}
CASES = []
for name, n in CURVES.items():
    for x in [E("x"), E("Derivative(x**2,x)")]:
        receiver = ST("biomechanics." + name, x, *range(1, n + 1))
        for deep, evaluate in [
            (True, True),
            (False, True),
            (True, False),
            (False, False),
        ]:
            CASES.append(
                (name + ".doit", [receiver], {"deep": deep, "evaluate": evaluate})
            )
    CASES.append((name + ".doit", [receiver, True, True, 1], {}))
