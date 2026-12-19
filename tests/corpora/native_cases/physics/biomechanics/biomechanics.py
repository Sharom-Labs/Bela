"""Native biomechanics function classes, with genuine typed C heads."""

from _native_case_types import ST, C, E

CASES = [
    (
        "FiberForceLengthActiveDeGroote2016.with_defaults",
        [C("FiberForceLengthActiveDeGroote2016"), E("x")],
        {},
    ),
    (
        "FiberForceLengthActiveDeGroote2016.fdiff",
        [
            ST(
                "biomechanics.FiberForceLengthActiveDeGroote2016",
                E("x"),
                1,
                2,
                3,
                4,
                5,
                6,
                7,
                8,
                9,
                10,
                11,
                12,
            ),
            1,
        ],
        {},
    ),
    (
        "FiberForceLengthActiveDeGroote2016.fdiff",
        [
            ST(
                "biomechanics.FiberForceLengthActiveDeGroote2016",
                E("x"),
                1,
                2,
                3,
                4,
                5,
                6,
                7,
                8,
                9,
                10,
                11,
                12,
            ),
            13,
        ],
        {},
    ),
    (
        "FiberForceLengthActiveDeGroote2016.fdiff",
        [
            ST(
                "biomechanics.FiberForceLengthActiveDeGroote2016",
                E("x"),
                1,
                2,
                3,
                4,
                5,
                6,
                7,
                8,
                9,
                10,
                11,
                12,
            ),
            0,
        ],
        {},
    ),
    (
        "FiberForceLengthPassiveDeGroote2016.with_defaults",
        [C("FiberForceLengthPassiveDeGroote2016"), E("x")],
        {},
    ),
    (
        "FiberForceLengthPassiveDeGroote2016.fdiff",
        [ST("biomechanics.FiberForceLengthPassiveDeGroote2016", E("x"), 1, 2), 1],
        {},
    ),
    (
        "FiberForceLengthPassiveDeGroote2016.fdiff",
        [ST("biomechanics.FiberForceLengthPassiveDeGroote2016", E("x"), 1, 2), 3],
        {},
    ),
    (
        "FiberForceLengthPassiveDeGroote2016.fdiff",
        [ST("biomechanics.FiberForceLengthPassiveDeGroote2016", E("x"), 1, 2), 0],
        {},
    ),
    (
        "FiberForceLengthPassiveInverseDeGroote2016.with_defaults",
        [C("FiberForceLengthPassiveInverseDeGroote2016"), E("x")],
        {},
    ),
    (
        "FiberForceLengthPassiveInverseDeGroote2016.fdiff",
        [
            ST("biomechanics.FiberForceLengthPassiveInverseDeGroote2016", E("x"), 1, 2),
            1,
        ],
        {},
    ),
    (
        "FiberForceLengthPassiveInverseDeGroote2016.fdiff",
        [
            ST("biomechanics.FiberForceLengthPassiveInverseDeGroote2016", E("x"), 1, 2),
            3,
        ],
        {},
    ),
    (
        "FiberForceLengthPassiveInverseDeGroote2016.fdiff",
        [
            ST("biomechanics.FiberForceLengthPassiveInverseDeGroote2016", E("x"), 1, 2),
            0,
        ],
        {},
    ),
    (
        "FiberForceVelocityDeGroote2016.with_defaults",
        [C("FiberForceVelocityDeGroote2016"), E("x")],
        {},
    ),
    (
        "FiberForceVelocityDeGroote2016.fdiff",
        [ST("biomechanics.FiberForceVelocityDeGroote2016", E("x"), 1, 2, 3, 4), 1],
        {},
    ),
    (
        "FiberForceVelocityDeGroote2016.fdiff",
        [ST("biomechanics.FiberForceVelocityDeGroote2016", E("x"), 1, 2, 3, 4), 5],
        {},
    ),
    (
        "FiberForceVelocityDeGroote2016.fdiff",
        [ST("biomechanics.FiberForceVelocityDeGroote2016", E("x"), 1, 2, 3, 4), 0],
        {},
    ),
    (
        "FiberForceVelocityInverseDeGroote2016.with_defaults",
        [C("FiberForceVelocityInverseDeGroote2016"), E("x")],
        {},
    ),
    (
        "FiberForceVelocityInverseDeGroote2016.fdiff",
        [
            ST(
                "biomechanics.FiberForceVelocityInverseDeGroote2016", E("x"), 1, 2, 3, 4
            ),
            1,
        ],
        {},
    ),
    (
        "FiberForceVelocityInverseDeGroote2016.fdiff",
        [
            ST(
                "biomechanics.FiberForceVelocityInverseDeGroote2016", E("x"), 1, 2, 3, 4
            ),
            5,
        ],
        {},
    ),
    (
        "FiberForceVelocityInverseDeGroote2016.fdiff",
        [
            ST(
                "biomechanics.FiberForceVelocityInverseDeGroote2016", E("x"), 1, 2, 3, 4
            ),
            0,
        ],
        {},
    ),
    (
        "TendonForceLengthDeGroote2016.with_defaults",
        [C("TendonForceLengthDeGroote2016"), E("x")],
        {},
    ),
    (
        "TendonForceLengthDeGroote2016.fdiff",
        [ST("biomechanics.TendonForceLengthDeGroote2016", E("x"), 1, 2, 3, 4), 1],
        {},
    ),
    (
        "TendonForceLengthDeGroote2016.fdiff",
        [ST("biomechanics.TendonForceLengthDeGroote2016", E("x"), 1, 2, 3, 4), 5],
        {},
    ),
    (
        "TendonForceLengthDeGroote2016.fdiff",
        [ST("biomechanics.TendonForceLengthDeGroote2016", E("x"), 1, 2, 3, 4), 0],
        {},
    ),
    (
        "TendonForceLengthInverseDeGroote2016.with_defaults",
        [C("TendonForceLengthInverseDeGroote2016"), E("x")],
        {},
    ),
    (
        "TendonForceLengthInverseDeGroote2016.fdiff",
        [
            ST("biomechanics.TendonForceLengthInverseDeGroote2016", E("x"), 1, 2, 3, 4),
            1,
        ],
        {},
    ),
    (
        "TendonForceLengthInverseDeGroote2016.fdiff",
        [
            ST("biomechanics.TendonForceLengthInverseDeGroote2016", E("x"), 1, 2, 3, 4),
            5,
        ],
        {},
    ),
    (
        "TendonForceLengthInverseDeGroote2016.fdiff",
        [
            ST("biomechanics.TendonForceLengthInverseDeGroote2016", E("x"), 1, 2, 3, 4),
            0,
        ],
        {},
    ),
]
