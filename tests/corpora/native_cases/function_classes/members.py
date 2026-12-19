"""Reviewed shared-API cases: function classes, ``members``."""

from _native_case_types import (
    E,
    K,
)

CASES = [
    ("meijerg.integrand", [E("meijerg(((n,), (m,)), ((k,), (y,)), x)"), E("s")], {}),
    ("meijerg.integrand", [E("meijerg(((1,), ()), ((), ()), x)"), E("s")], {}),
    ("meijerg.get_period", [E("meijerg(((1,), ()), ((), ()), x)")], {}),
    ("meijerg.get_period", [E("meijerg(((n,), (m,)), ((k,), (y,)), x)")], {}),
    ("meijerg.get_period", [E("meijerg(((1/2,), ()), ((1/3,), ()), x)")], {}),
    ("DiracDelta.is_simple", [E("DiracDelta(x)"), E("x")], {}),
    ("DiracDelta.is_simple", [E("DiracDelta(x**2 - 1)"), E("x")], {}),
    ("DiracDelta.is_simple", [E("DiracDelta(3*x + y)"), E("x")], {}),
    ("DiracDelta.is_simple", [E("DiracDelta(x, 1)"), E("y")], {}),
    ("LeviCivita.doit", [E("LeviCivita(x, y, n)")], {}),
    ("LeviCivita.doit", [E("LeviCivita(x, y, 3)")], {}),
    ("LeviCivita.doit", [E("LeviCivita(x, y, z, n)")], {}),
    ("Piecewise.as_expr_set_pairs", [E("Piecewise((x, x > 0), (1, True))")], {}),
    (
        "Piecewise.as_expr_set_pairs",
        [E("Piecewise((x, x > 0), (1, True))"), E("Interval(-1, 3)")],
        {},
    ),
    (
        "Piecewise.as_expr_set_pairs",
        [E("Piecewise((x, x < 2), (x**2, x < 5), (0, True))"), E("Interval(0, 10)")],
        {},
    ),
    ("motzkin.is_motzkin", [K("motzkin"), 9], {}),
    ("motzkin.is_motzkin", [K("motzkin"), 10], {}),
    ("motzkin.is_motzkin", [K("motzkin"), 127], {}),
    ("motzkin.is_motzkin", [K("motzkin"), -1], {}),
    ("motzkin.is_motzkin", [K("motzkin"), E("x")], {}),
    ("motzkin.find_motzkin_numbers_in_range", [K("motzkin"), 2, 300], {}),
    ("motzkin.find_motzkin_numbers_in_range", [K("motzkin"), 0, 5], {}),
    ("motzkin.find_motzkin_numbers_in_range", [K("motzkin"), 10, 20], {}),
    ("motzkin.find_motzkin_numbers_in_range", [K("motzkin"), 5, 2], {}),
    ("motzkin.find_first_n_motzkins", [K("motzkin"), 5], {}),
    ("motzkin.find_first_n_motzkins", [K("motzkin"), 0], {}),
    ("motzkin.find_first_n_motzkins", [K("motzkin"), 1], {}),
    ("motzkin.find_first_n_motzkins", [K("motzkin"), 12], {}),
    ("motzkin.find_first_n_motzkins", [K("motzkin"), -1], {}),
]
