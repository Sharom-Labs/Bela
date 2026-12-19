"""Generic polynomial elimination with genuine Poly generator metadata."""

from _native_case_types import E, P

CASES = [
    ("solve_generic", [system, P("x+y")], {"strict": strict})
    for system in [
        [P("x**2-1"), P("y**2-4")],
        [P("x+y-3"), P("x-y-1")],
        [P("x+y"), P("x+y-1")],
        [P("x*y-1")],
        [E("x**2-1"), E("y-x")],
        [],
        [P("x**5-x+1"), P("y-x")],
    ]
    for strict in [False, True]
]
CASES += [("solve_generic", [[P("x**2-1")], P("x")], {})]
CASES += [("solve_generic", [[P("x**2-1"), P("y**2-4")], P("y+x")], {})]
