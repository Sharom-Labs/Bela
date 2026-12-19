from _native_case_types import ST, E, K, P


def tower(f="exp(x)"):
    return ST("_diffext_build", E(f), E("x"))


def constant(n):
    return ST("Poly.__new__", K("Poly"), E(str(n)), E("t0"))


GROUPS = {
    "risch.derivation": [
        ([P("t0**3 + 2*t0**2"), tower()], {}),
        ([E("t0**3 + x"), tower()], {"basic": True}),
        ([P("t0**2 + 1"), tower("log(x)")], {"coefficientD": True}),
    ],
    "risch.splitfactor": [
        ([P("t0*(t0-1)**2"), tower()], {}),
        ([P("t0**2 + 1"), tower()], {"coefficientD": True}),
        ([P("t0**2 + 1"), tower("log(x)")], {"z": E("z")}),
    ],
    "risch.splitfactor_sqf": [
        ([P("t0*(t0-1)**2"), tower()], {}),
        ([P("t0**2 + 1"), tower()], {"coefficientD": True, "basic": True}),
        ([P("t0**2 + 1"), tower("log(x)")], {"z": E("z")}),
    ],
    "risch.canonical_representation": [
        ([P("t0 + 1"), P("t0*(t0-1)**2"), tower()], {}),
        ([P("t0**2 + 1"), P("t0 + 1"), tower("log(x)")], {}),
    ],
    "risch.hermite_reduce": [
        ([constant(1), P("(t0-1)**2"), tower()], {}),
        ([P("t0"), P("t0**2 + 1"), tower("log(x)")], {}),
    ],
    "risch.polynomial_reduce": [
        ([P("t0**3 + 2*t0**2"), tower()], {}),
        ([constant(0), tower()], {}),
    ],
    "risch.recognize_derivative": [
        ([P("t0"), P("t0 + 1"), tower()], {}),
        ([constant(1), P("t0 + 1"), tower("log(x)")], {"z": E("z")}),
    ],
    "risch.recognize_log_derivative": [
        ([P("t0"), P("t0 + 1"), tower()], {}),
        ([constant(1), P("t0 + 1"), tower("log(x)")], {"z": E("z")}),
    ],
}

CASES = [
    (name, args, kwargs) for name, cases in GROUPS.items() for args, kwargs in cases
]
