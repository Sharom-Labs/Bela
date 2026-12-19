"""Binding and missing-state errors, checked against the original methods."""

CASES = [
    (name, args, kw)
    for name in (
        "Particle.linear_momentum",
        "RigidBody.linear_momentum",
        "RigidBody.angular_momentum",
        "RigidBody.__repr__",
    )
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, 1], {}),
        ([None, 1, 2], {}),
        ([42, 1, 2], {}),
        ([None], {"unexpected": 1}),
    )
]
