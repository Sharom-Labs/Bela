"""Functional AGCA shapes, with owned module/ideal fixtures on both adapters."""

from _native_case_types import AD, AE, AI, AM, E, X

CASES = []
for order in ("grevlex", "ilex"):
    ring = AD("QQ", "x", order=order)
    free = AM(ring, 2)
    sub = AM(ring, 2, "sub", (("x", "0"), ("0", "x")))
    full = AM(ring, 2, "sub", (("1", "0"), ("0", "1")))
    zero = AM(ring, 2, "sub")
    quotient = AM(ring, 2, "quotient", (("x", "0"),))
    subquot = AM(ring, 2, "subquotient", (("1", "0"), ("0", "1")), killed=(("x", "0"),))
    ideal = AI(ring, "x")
    other = AI(ring, "x**2")
    CASES.extend(
        [
            ("FreeModulePolyRing.submodule", [free, [E("x"), E("0")]], {}),
            ("FreeModulePolyRing.submodule", [free], {"order": "lex", "TOP": False}),
            ("QuotientModule.submodule", [quotient, [E("1"), E("0")]], {}),
            ("SubModule.submodule", [sub, [E("x**2"), E("0")]], {}),
            ("SubModule.syzygy_module", [sub], {}),
            ("SubModule.syzygy_module", [full], {"order": "lex"}),
            ("FreeModule.quotient_module", [free, sub], {}),
            ("SubModule.quotient_module", [full, sub], {}),
            ("SubModule.intersect", [sub, full], {}),
            ("SubModule.intersect", [sub, full], {"relations": True}),
            ("SubModule.module_quotient", [full, sub], {}),
            ("SubModule.module_quotient", [full, sub], {"relations": True}),
            ("SubModule.in_terms_of_generators", [sub, [E("x**2"), E("x")]], {}),
            ("FreeModule.basis", [free], {}),
            ("FreeModule.multiply_ideal", [free, ideal], {}),
            ("SubModule.multiply_ideal", [full, ideal], {}),
            ("SubModule.reduce_element", [sub, [E("x+1"), E("0")]], {}),
            (
                "SubModulePolyRing.reduce_element",
                [sub, AE(free, [E("x+1"), E("0")])],
                {},
            ),
            (
                "SubModulePolyRing.reduce_element",
                [sub, [X(ring, "x+1"), X(ring, "0")]],
                {},
            ),
            ("Module.subset", [free, [[E("x"), E("0")], [E("0"), E("1")]]], {}),
            ("Ideal.contains", [ideal, E("x**2")], {}),
            ("Ideal.contains", [ideal, E("1")], {}),
            ("Ideal.subset", [ideal, other], {}),
            ("Ideal.subset", [ideal, [X(ring, "x**2"), X(ring, "x")]], {}),
            ("Ideal.quotient", [other, ideal], {}),
            ("Ideal.quotient", [other, ideal], {"relations": True}),
            ("Ideal.reduce_element", [ideal, E("x+1")], {}),
            (
                "ModuleImplementedIdeal.in_terms_of_generators",
                [ideal, X(ring, "x**2")],
                {},
            ),
            ("ModuleImplementedIdeal.reduce_element", [ideal, X(ring, "x+1")], {}),
        ]
    )
    quotient_ring = AD("QQ", "x", order=order, ideal=["x**2"])
    CASES.append(
        (
            "FreeModuleQuotientRing.submodule",
            [AM(quotient_ring, 2), [E("x"), E("0")]],
            {},
        )
    )
for order in ("grevlex", "ilex"):
    ring = AD("QQ", "x", order=order)
    full = AM(ring, 2, "sub", (("1", "0"), ("0", "1")))
    one = AM(ring, 2, "sub", (("x", "0"),))
    CASES.append(("SubModule.module_quotient", [full, one], {"relations": True}))
