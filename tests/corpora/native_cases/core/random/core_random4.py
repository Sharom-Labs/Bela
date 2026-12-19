"""Degenerate intervals have deterministic values but still draw twice.

Nondegenerate seeded values and continuation are checked by the standalone
core_random C client and caller-protocol tests.
"""

CASES = [
    ("random_complex_number", [2, -1, 2, -1], {}),
    ("random_complex_number", [2, -1, 2, -1], {"rational": True}),
    ("random_complex_number", [0, 0, 0, 0], {}),
    ("random_complex_number", [1, 3, 1, 3], {"rational": True, "tolerance": 0.001}),
]
