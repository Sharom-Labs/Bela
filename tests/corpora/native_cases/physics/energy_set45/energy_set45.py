"""Binding and receiver errors for deprecated energy setters."""

CASES = [
    (name, args, kw)
    for name in ("Particle.set_potential_energy", "RigidBody.set_potential_energy")
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, 1], {}),
        ([None, 1, 2], {}),
        ([None], {"bad": 1}),
    )
]
