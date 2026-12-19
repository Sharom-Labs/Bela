"""Shared random matrix construction, including deterministic sparsity."""

CASES = [
    ("randMatrix", [3], {"seed": 0}),
    ("randMatrix", [2, 3], {"min": -4, "max": 8, "seed": 100}),
    ("randMatrix", [4], {"seed": 0, "symmetric": True}),
    ("randMatrix", [4], {"seed": 123, "symmetric": True, "percent": 25}),
    ("randMatrix", [4], {"seed": 123, "percent": 12.5}),
    ("randMatrix", [2], {"seed": 0, "percent": 0}),
    ("randMatrix", [0], {"seed": 0}),
    ("randMatrix", [-2, -2], {"seed": 0, "symmetric": True}),
    ("randMatrix", [2, 3], {"seed": 0, "symmetric": True}),
    ("randMatrix", [2], {"seed": 0, "min": 10, "max": 2}),
    ("randMatrix", [2], {"seed": 0, "percent": 101}),
    ("randMatrix", [2], {"seed": 0, "max": 2.0}),
    ("randMatrix", [True, 2], {"seed": 0}),
]
