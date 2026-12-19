"""General-object Ideal and mathematical sequence prerequisites."""

from _native_case_types import AD, AE, AM, OB, D, E, X  # noqa: F401

CASES = [
    (
        "Ideal._contains_elem",
        [OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),)), 1],
        {},
    ),
    (
        "Ideal._contains_ideal",
        [
            OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),)),
            OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),)),
        ],
        {},
    ),
    (
        "Ideal._quotient",
        [
            OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),)),
            OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),)),
        ],
        {},
    ),
    (
        "Ideal._intersect",
        [
            OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),)),
            OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),)),
        ],
        {},
    ),
    (
        "Ideal.is_whole_ring",
        [OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),))],
        {},
    ),
    ("Ideal.is_zero", [OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),))], {}),
    ("Ideal.is_prime", [OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),))], {}),
    ("Ideal.is_maximal", [OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),))], {}),
    ("Ideal.is_radical", [OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),))], {}),
    ("Ideal.is_primary", [OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),))], {}),
    (
        "Ideal.is_principal",
        [OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),))],
        {},
    ),
    ("Ideal.radical", [OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),))], {}),
    ("Ideal.depth", [OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),))], {}),
    ("Ideal.height", [OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),))], {}),
    (
        "Ideal.saturate",
        [
            OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),)),
            OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),)),
        ],
        {},
    ),
    (
        "Ideal.__init__",
        [OB("sympy.polys.agca.ideals.Ideal", *(D("QQ"),)), D("ZZ")],
        {},
    ),
    (
        "Ideal._check_ideal",
        [
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x",),),
                        killed=(),
                    ),
                ),
            ),
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x**2",),),
                        killed=(),
                    ),
                ),
            ),
        ],
        {},
    ),
    (
        "Ideal._equals",
        [
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x",),),
                        killed=(),
                    ),
                ),
            ),
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x**2",),),
                        killed=(),
                    ),
                ),
            ),
        ],
        {},
    ),
    (
        "Ideal.__add__",
        [
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x",),),
                        killed=(),
                    ),
                ),
            ),
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x**2",),),
                        killed=(),
                    ),
                ),
            ),
        ],
        {},
    ),
    (
        "Ideal.__radd__",
        [
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x",),),
                        killed=(),
                    ),
                ),
            ),
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x**2",),),
                        killed=(),
                    ),
                ),
            ),
        ],
        {},
    ),
    (
        "Ideal.__mul__",
        [
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x",),),
                        killed=(),
                    ),
                ),
            ),
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x**2",),),
                        killed=(),
                    ),
                ),
            ),
        ],
        {},
    ),
    (
        "Ideal.__rmul__",
        [
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x",),),
                        killed=(),
                    ),
                ),
            ),
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x**2",),),
                        killed=(),
                    ),
                ),
            ),
        ],
        {},
    ),
    (
        "Ideal._zeroth_power",
        [
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x",),),
                        killed=(),
                    ),
                ),
            )
        ],
        {},
    ),
    (
        "Ideal._first_power",
        [
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x",),),
                        killed=(),
                    ),
                ),
            )
        ],
        {},
    ),
    (
        "Ideal.__eq__",
        [
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x",),),
                        killed=(),
                    ),
                ),
            ),
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x**2",),),
                        killed=(),
                    ),
                ),
            ),
        ],
        {},
    ),
    (
        "Ideal.__ne__",
        [
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x",),),
                        killed=(),
                    ),
                ),
            ),
            OB(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
                *(
                    AD("QQ", "x", order="grevlex", ideal=None),
                    AM(
                        AD("QQ", "x", order="grevlex", ideal=None),
                        1,
                        "sub",
                        (("x**2",),),
                        killed=(),
                    ),
                ),
            ),
        ],
        {},
    ),
]
