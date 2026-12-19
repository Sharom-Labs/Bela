"""Both polynomial and transcendental FPS construction without Python heads."""

from _native_case_types import C, E

CASES = [
    (name, [E(f), E("x")], kwargs)
    for name in ["fps", "compute_fps"]
    for f, kwargs in [
        ("x**2+2*x+1", {}),
        ("exp(x)", {}),
        ("sin(x)", {}),
        ("log(1+x)", {}),
        ("1/(1-x)", {}),
        ("exp(x)", {"hyper": False}),
        ("exp(x)", {"x0": 1}),
        ("x**2", {"dir": -1}),
    ]
] + [
    ("Coeff.eval", [C("Coeff"), E("x**2+2*x+1"), E("x"), E(n)], {})
    for n in ["0", "1", "2", "k"]
]
