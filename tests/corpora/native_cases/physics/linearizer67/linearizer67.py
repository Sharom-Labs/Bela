"""Linearizer binding and the mass and state matrices of a loaded oscillator."""

from _native_case_types import OB, E

oscillator = OB(
    "sympy.physics.mechanics.linearize.Linearizer",
    [E("Derivative(q(t), t)")],
    [E("-u(t)")],
    [E("m*Derivative(u(t), t)")],
    [E("k*q(t) - f(t)")],
    [0],
    [],
    [],
    [],
    [E("q(t)")],
    [E("u(t)")],
    [E("q(t)")],
    [],
    [E("u(t)")],
    [],
    [E("f(t)")],
)

CASES = [
    ("Linearizer.linearize", args, kwargs)
    for args, kwargs in (
        ([], {}),
        ([None], {}),
        ([None, None], {}),
        ([None, None, True, False], {}),
        ([None, None, True, False, None], {}),
        ([None], {"unknown": True}),
    )
] + [
    ("Linearizer.linearize", [oscillator], {}),
    (
        "Linearizer.linearize",
        [oscillator],
        {"op_point": {E("m"): 2, E("k"): 3}, "A_and_B": True},
    ),
]
