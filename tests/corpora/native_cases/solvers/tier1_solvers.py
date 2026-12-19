"""Polynomial generator metadata and existing differential-equation kernels."""

from _native_case_types import E, P, T

CASES = []
for eq in ("x-2", "x+y-3", "x**2+y**2-5", "x**2-y**2-1", "x**2+y**2+z**2-1", "x*y-6"):
    for as_dict in (True, False):
        CASES.append(("classify_diop", [E(eq)], {"_dict": as_dict}))
for eq in (
    "Derivative(f(x,y),x)+Derivative(f(x,y),y)",
    "Derivative(f(x,y),x)-f(x,y)",
    "x*Derivative(f(x,y),x)+y*Derivative(f(x,y),y)",
    "Derivative(f(x,y),x)+Derivative(f(x,y),y)-1",
):
    # Raw reference cases exercise the hint tuple. Focused tests separately
    # compare dict=True's normalized coefficient metadata and C transport.
    for dictionary in (False,):
        for prep in (False, True):
            CASES.append(
                (
                    "classify_pde",
                    [E(eq), E("f(x,y)")],
                    {"dict": dictionary, "prep": prep},
                )
            )
for f, g in (
    ("x**2+y**2-1", "x-y"),
    ("x**2-1", "y**2-4"),
    ("x*y-1", "x+y-3"),
    ("x+y", "x+y-1"),
):
    # The reference reads only opt.gens; a Poly exposes that same public
    # metadata without requiring an opaque Python Options instance in C.
    options = P("x+y")
    CASES.append(("solve_biquadratic", [P(f), P(g), options], {}))
for eq in (
    "Derivative(f(x),x)-f(x)",
    "Derivative(f(x),x)-x",
    "Derivative(f(x),x)-x*f(x)",
):
    for func in (None, E("f(x)")):
        CASES.append(("infinitesimals", [E(eq), func], {"hint": T("abaco1_simple")}))
