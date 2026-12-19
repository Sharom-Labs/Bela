"""Inverse curve classes use native class heads, not callable stand-ins."""

from _native_case_types import ST

CASES = [
    (
        "TendonForceLengthDeGroote2016.inverse",
        [ST("biomechanics.TendonForceLengthDeGroote2016", 1, 2, 3, 4, 5)],
        {},
    ),
    (
        "TendonForceLengthInverseDeGroote2016.inverse",
        [ST("biomechanics.TendonForceLengthInverseDeGroote2016", 1, 2, 3, 4, 5)],
        {},
    ),
    (
        "FiberForceLengthPassiveDeGroote2016.inverse",
        [ST("biomechanics.FiberForceLengthPassiveDeGroote2016", 1, 2, 3)],
        {},
    ),
    (
        "FiberForceLengthPassiveInverseDeGroote2016.inverse",
        [ST("biomechanics.FiberForceLengthPassiveInverseDeGroote2016", 1, 2, 3)],
        {},
    ),
    (
        "FiberForceVelocityDeGroote2016.inverse",
        [ST("biomechanics.FiberForceVelocityDeGroote2016", 1, 2, 3, 4, 5)],
        {},
    ),
    (
        "FiberForceVelocityInverseDeGroote2016.inverse",
        [ST("biomechanics.FiberForceVelocityInverseDeGroote2016", 1, 2, 3, 4, 5)],
        {},
    ),
]
