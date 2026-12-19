"""PH5 public constructor and Particle method binding/state frontiers."""

from _native_case_types import T

CASES = [
    (name, args, kwargs)
    for name in (
        "BodyBase.__init__",
        "Particle.__init__",
        "Particle.angular_momentum",
        "Particle.kinetic_energy",
        "Particle.parallel_axis",
    )
    for args, kwargs in (
        ([], {}),
        ([None], {}),
        ([None, 1], {}),
        ([None, T("P")], {}),
        ([None, 1, 2], {}),
        ([None], {"unexpected": 1}),
    )
]
