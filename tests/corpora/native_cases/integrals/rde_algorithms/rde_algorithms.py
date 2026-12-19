"""RDE reductions, including nonlinear/primitive formal towers from SymPy tests."""

from _native_case_types import ST, E, K


def p(expression, variable="t"):
    return ST("Poly.__new__", K("Poly"), E(expression), E(variable))


def de(derivative="t"):
    return ST("_diffext_given", [p("1", "x"), p(derivative)])


def base():
    return ST("_diffext_given", [p("1", "x")])


CASES = [
    ("rde.weak_normalizer", [p("1+t**2"), p("t**2-1"), de()], {"z": E("z")}),
    ("rde.weak_normalizer", [p("1+t**2"), p("t"), de("1+t**2")], {}),
    ("rde.normal_denom", [p("t**2+1"), p("1"), p("1"), p("t**2"), de("1+t**2")], {}),
    ("rde.special_denom", [p("1"), p("t**2"), p("1"), p("t**2-1"), p("t"), de()], {}),
    ("rde.bound_degree", [p("1", "x"), p("-2*x", "x"), p("1", "x"), base()], {}),
    ("rde.bound_degree", [p("t"), p("(t-1)*(t**2+1)"), p("1"), de("1+t**2")], {}),
    (
        "rde.spde",
        [p("x**2-x", "x"), p("1", "x"), p("9*x**4-10*x**3+2*x**2", "x"), 4, base()],
        {},
    ),
    (
        "rde.no_cancel_b_large",
        [p("t**2+1"), p("t**3+2*t**2+t+2"), E("oo"), de("1+t**2")],
        {},
    ),
    ("rde.no_cancel_b_small", [p("2"), p("t**2+2*t+3"), 1, de("1+t**2")], {}),
    (
        "rde.no_cancel_equal",
        [p("1-t"), p("t**3+t**2-2*x*t-2*x"), E("oo"), de("1+t**2")],
        {},
    ),
    ("rde.cancel_primitive", [p("1"), p("t+1/x"), 2, de("1/x")], {}),
    ("rde.cancel_exp", [p("2*x"), p("(1+2*x)*t"), 1, de()], {}),
    ("rde.solve_poly_rde", [p("2"), p("t**2+2*t+3"), 1, de("1+t**2")], {}),
    (
        "rde.rischDE",
        [p("-2*x", "x"), p("1", "x"), p("1-2*x-2*x**2", "x"), p("1", "x"), base()],
        {},
    ),
]
