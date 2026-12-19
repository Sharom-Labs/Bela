"""The abstract bodies accept arbitrary unbound receiver/argument values."""

CASES = []
for method, arity in [
    ("angular_momentum", 3),
    ("kinetic_energy", 2),
    ("linear_momentum", 2),
    ("parallel_axis", 3),
]:
    op = "BodyBase." + method
    for receiver in [None, 42, "body", [], {}, (1, 2)]:
        CASES.append((op, [receiver] + [None] * (arity - 1), {}))
    keywords = {"frame": []}
    if arity == 3:
        keywords["point"] = {}
    CASES.extend([(op, [None], keywords), (op, [None] * arity, {"unexpected": 1})])
