"""Parametric RDE reference cases (formal tower and nominal matrix transport)."""

from _native_case_types import ST, E

from _native_cases_data.integrals.rde_algorithms.rde_algorithms import base, de, p


def pm(rows, cols, items):
    return ST("_polymatrix_build", rows, cols, items)


def automatic(f):
    return ST("_diffext_build", E(f), E("x"))


CASES = [
    (
        "prde.prde_normal_denom",
        [
            p("1"),
            p("x"),
            [(p("t"), p("1+t**2")), (p("1"), p("x+x*t**2"))],
            de("1+t**2"),
        ],
        {},
    ),
    (
        "prde.prde_special_denom",
        [p("t+1"), p("t**2"), p("1"), [(p("t"), p("1")), (p("t**2"), p("1"))], de()],
        {},
    ),
    (
        "prde.prde_linear_constraints",
        [p("t+1"), p("t**2"), [(p("t"), p("1")), (p("t**2"), p("1"))], de()],
        {},
    ),
    ("prde.poly_linear_constraints", [[p("t**2+t"), p("t**2+1")], p("t+1")], {}),
    (
        "prde.constant_system",
        [
            pm(2, 2, [p("1"), p("x"), p("0"), p("1")]),
            pm(2, 1, [p("1"), p("0")]),
            base(),
        ],
        {},
    ),
    ("prde.prde_spde", [p("t"), p("-1/x"), [p("x"), p("-x*t")], E("n"), de("1/x")], {}),
    (
        "prde.prde_no_cancel_b_large",
        [p("1", "x"), [p("x**2", "x"), p("1", "x")], 2, base()],
        {},
    ),
    (
        "prde.prde_no_cancel_b_small",
        [
            p("x*t"),
            [p("t**6"), p("x*t**5"), p("t**3"), p("x*t**2"), p("1+x")],
            4,
            de("t**3+1"),
        ],
        {},
    ),
    ("prde.prde_cancel_liouvillian", [p("0"), [p("1")], 0, de("-t")], {}),
    (
        "prde.param_poly_rischDE",
        [p("x**2-x", "x"), p("1", "x"), [p("x", "x"), p("x**2", "x")], 3, base()],
        {},
    ),
    (
        "prde.param_rischDE",
        [
            p("-1", "x"),
            p("x**2", "x"),
            [
                (p("1", "x"), p("x", "x")),
                (p("1", "x"), p("1", "x")),
                (p("x", "x"), p("1", "x")),
            ],
            base(),
        ],
        {},
    ),
    (
        "prde.limited_integrate_reduce",
        [p("x"), p("t**2"), [(p("x"), p("t"))], de("1/x")],
        {},
    ),
    (
        "prde.limited_integrate",
        [p("5*x**2", "x"), p("3", "x"), [(p("1", "x"), p("x", "x"))], base()],
        {},
    ),
    (
        "prde.parametric_log_deriv_heu",
        [p("5*t**2+t-6"), p("2*x*t**2"), p("-1"), p("x*t**2"), de("1/x")],
        {},
    ),
    (
        "prde.parametric_log_deriv",
        [p("5*t**2+t-6"), p("2*x*t**2"), p("-1"), p("x*t**2"), de("1/x")],
        {},
    ),
    ("prde.is_deriv_k", [p("x", "t0"), p("1", "t0"), automatic("log(x)")], {}),
    (
        "prde.is_log_deriv_k_t_radical",
        [p("x", "t0"), p("1", "t0"), automatic("exp(x)")],
        {},
    ),
    ("prde.is_log_deriv_k_t_radical_in_field", [p("5*t+1"), p("2*t*x"), de("1/x")], {}),
]


CASES.append(
    (
        "prde.constant_system",
        [
            pm(
                3,
                3,
                [
                    p("-(x+3)/(x-1)"),
                    p("(x+1)/(x-1)"),
                    p("1"),
                    p("-x-3"),
                    p("x+1"),
                    p("x-1"),
                    p("2*(x+3)/(x-1)"),
                    p("0"),
                    p("0"),
                ],
            ),
            pm(3, 1, [p("(x+1)/(x-1)"), p("x+1"), p("0")]),
            base(),
        ],
        {},
    )
)
