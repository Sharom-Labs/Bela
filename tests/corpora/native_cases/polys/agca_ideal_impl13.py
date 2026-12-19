"""General-object Ideal and mathematical sequence prerequisites."""

from _native_case_types import AD, AE, AM, OB, D, E, X  # noqa: F401

CASES = [
    (
        "ModuleImplementedIdeal.__init__",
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
            AD("QQ", "x", order="grevlex", ideal=None),
            AM(
                AD("QQ", "x", order="grevlex", ideal=None),
                1,
                "sub",
                (("x**2",),),
                killed=(),
            ),
        ],
        {},
    ),
    (
        "ModuleImplementedIdeal._contains_elem",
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
            X(AD("QQ", "x", order="grevlex", ideal=None), "x**2"),
        ],
        {},
    ),
    (
        "ModuleImplementedIdeal._contains_ideal",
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
        "ModuleImplementedIdeal._intersect",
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
        "ModuleImplementedIdeal._quotient",
        [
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
        ],
        {},
    ),
    (
        "ModuleImplementedIdeal._union",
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
        "ModuleImplementedIdeal._product",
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
