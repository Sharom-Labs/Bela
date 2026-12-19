"""Raw evalf zero predicates, including scaled-zero sentinels."""

from _native_case_types import E, T

CASES = [
    *[
        ("pure_complex", [E(e)], {"or_real": real})
        for e in [
            "I",
            "2+3*I",
            "-5*I",
            "3",
            "sqrt(2)",
            "x",
            "I*x",
            "oo",
            "nan",
            "true",
            "Tuple(1,2)",
            "FiniteSet(1,2)",
        ]
        for real in [False, True]
    ],
    ("iszero", [(0, 0, 0, 0)], {}),
    ("iszero", [(0, 1, 0, 1)], {}),
    ("iszero", [None], {}),
    ("iszero", [([1], 1, 2, 1)], {"scaled": True}),
    ("iszero", [(0, 1, 0, 1)], {"scaled": True}),
    ("iszero", [None], {"scaled": True}),
    ("iszero", [[]], {"scaled": True}),
]

CASES += [
    ("evalf_subs", [20, {E("x"): E("Float('1.23456789')"), T("raw"): 2}], {}),
    ("evalf_subs", [80, {E("x"): E("Rational(1,3)"), E("y"): 3.5}], {}),
    ("evalf_subs", [None, {}], {}),
]

CASES += [
    ("mpf_norm", [(0, 1234567, -20, 21), 12], {}),
    ("mpf_norm", [(0, 0, 0, 0), 10], {}),
    ("mpf_norm", [(0, 0, -456, -2), 10], {}),
    ("Infinity.evalf", [E("oo")], {}),
    ("Infinity.evalf", [E("oo"), 30], {"chop": True}),
    ("NegativeInfinity.evalf", [E("-oo")], {}),
    ("NegativeInfinity.evalf", [E("-oo"), 30], {"maxn": 1}),
    ("ImaginaryUnit.as_base_exp", [E("I")], {}),
]

CASES += [
    ("mpf_norm", [(0, 15, 0, 4), 2], {}),
    ("mpf_norm", [(1, 15, 0, 4), 2], {}),
]
