"""Risch residue and integration cases over automatic and formal towers."""

from _native_case_types import ST, E

from _native_cases_data.integrals.rde_algorithms.rde_algorithms import de, p


def automatic(f="exp(x)"):
    return ST("_diffext_build", E(f), E("x"))


CASES = [
    (
        "risch.laurent_series",
        [p("36"), p("(t-2)*(t**2-1)**2"), p("t**2-1"), 2, de("1")],
        {},
    ),
    ("risch.residue_reduce", [p("t"), p("t+1"), de()], {"z": E("z")}),
    ("risch.residue_reduce", [p("t"), p("t+1"), de()], {"z": E("z"), "invert": False}),
    (
        "risch.residue_reduce_to_basic",
        [[(p("z-1", "z"), p("t0+1", "t0"))], automatic(), E("z")],
        {},
    ),
    (
        "risch.residue_reduce_derivation",
        [[(p("z-1", "z"), p("t+1"))], de(), E("z")],
        {},
    ),
    (
        "risch.integrate_primitive_polynomial",
        [p("t0**2", "t0"), automatic("log(x)")],
        {},
    ),
    (
        "risch.integrate_primitive",
        [p("t0", "t0"), p("1", "t0"), automatic("log(x)")],
        {},
    ),
    (
        "risch.integrate_hyperexponential_polynomial",
        [p("t0", "t0"), automatic(), E("z")],
        {},
    ),
    (
        "risch.integrate_hyperexponential",
        [p("t0", "t0"), p("1", "t0"), automatic()],
        {"z": E("z")},
    ),
    ("risch.integrate_hypertangent_polynomial", [p("t**2+x*t+1"), de("1+t**2")], {}),
    ("risch.integrate_nonlinear_no_specials", [p("t"), p("1"), de("-t**2-t/x-1")], {}),
    ("risch.risch_integrate", [E("exp(x)"), E("x")], {}),
    ("risch.risch_integrate", [E("exp(x**2)"), E("x")], {"separate_integral": True}),
    ("risch.risch_integrate", [E("log(x)"), E("x")], {}),
    ("risch.frac_in", [E("(t**2+1)/(t-1)"), E("t")], {}),
    (
        "risch.frac_in",
        [(p("t**2-1"), p("t-1")), E("t")],
        {"cancel": True, "field": True},
    ),
]
