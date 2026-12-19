"""Reviewed shared-API cases: polys/agca."""

from _native_case_types import (
    AD,
    AE,
    AI,
    AM,
    D,
    E,
)

CASES = []

# AGCA: native old-ring, ideal and module handles, including local rings.
for _order in ("grevlex", "lex", "ilex"):
    for _rank in (0, 1, 3):
        CASES.append(
            ("PolynomialRingBase.free_module", [AD("QQ", "x", order=_order), _rank], {})
        )
    CASES.extend(
        [
            ("Ring.ideal", [AD("QQ", "x", "y", order=_order)], {}),
            (
                "Ring.ideal",
                [AD("QQ", "x", "y", order=_order), E("x**2 + y"), E("x*y"), E("0")],
                {},
            ),
            ("Ring.quotient_ring", [AD("QQ", "x", order=_order), [E("x**2")]], {}),
            (
                "Ring.quotient_ring",
                [AD("QQ", "x", order=_order), AI(AD("QQ", "x", order=_order), "x**2")],
                {},
            ),
        ]
    )
for _rank in (0, 1, 3):
    CASES.append(
        ("QuotientRing.free_module", [AD("QQ", "x", ideal=["x**2"]), _rank], {})
    )
CASES.extend(
    [
        ("PolynomialRingBase.free_module", [AD("ZZ", "x"), 2], {}),
        ("Ring.ideal", [D("ZZ"), E("x")], {}),
        ("Ring.ideal", [AD("ZZ", "x"), E("x")], {}),
        ("Ring.ideal", [AD("QQ", "x"), E("1/x")], {}),
        ("Ring.ideal", [AD("QQ", "x"), E("0")], {}),
        ("Ring.ideal", [AD("QQ", "x"), E("1")], {}),
        ("Ring.ideal", [AD("QQ", "x", ideal=["x**2"]), E("x")], {}),
        ("Ring.quotient_ring", [AD("QQ", "x"), []], {}),
        ("Ring.quotient_ring", [AD("QQ", "x"), [E("1")]], {}),
        ("Ring.quotient_ring", [AD("QQ", "x"), AI(AD("QQ", "y"), "y")], {}),
        ("Ring.quotient_ring", [AD("QQ", "x"), 1], {}),
    ]
)

CASES.extend(
    [
        ("PolynomialRingBase.free_module", [1, 2], {}),
        ("PolynomialRingBase.free_module", [D("ZZ"), 2], {}),
        ("QuotientRing.free_module", [1, 2], {}),
        ("QuotientRing.free_module", [AD("QQ", "x"), 2], {}),
        ("Ring.ideal", [1, E("x")], {}),
        ("Ring.quotient_ring", [1, [E("x")]], {}),
        ("Ring.quotient_ring", [1, AI(AD("QQ", "x"), "x")], {}),
    ]
)

for _ground in ("QQ", "GF(5)", "QQ<sqrt(2)>"):
    for _order in ("grevlex", "ilex"):
        for _generators in ((), ("0",), ("1",), ("x", "x**2"), ("x+1", "x-1")):
            for _method in ("__repr__", "is_whole_ring", "is_zero"):
                CASES.append(
                    (
                        f"ModuleImplementedIdeal.{_method}",
                        [AI(AD(_ground, "x", order=_order), *_generators)],
                        {},
                    )
                )
for _method in ("__repr__", "is_whole_ring", "is_zero"):
    CASES.extend(
        [
            (f"ModuleImplementedIdeal.{_method}", [], {}),
            (f"ModuleImplementedIdeal.{_method}", [1], {}),
            (f"ModuleImplementedIdeal.{_method}", [], {"self": AI(AD("QQ", "x"), "x")}),
        ]
    )


# Actual conversion owners. Sub/quotient constructors remain separate APIs;
# those fixtures run live-reference/native-host parity, not fabricated C setup.
for _owner, _kind, _generators in (
    ("FreeModule", "free", ()),
    ("SubModule", "sub", (("x", "0"), ("0", "x"))),
    ("QuotientModule", "quotient", (("x", "0"),)),
):
    _module = AM(AD("QQ", "x"), 2, _kind, _generators)
    for _value in (
        0,
        False,
        0.0,
        E("0"),
        [E("x"), 0],
        [E("x")],
        [E("y"), 0],
        [E("1/x"), 0],
    ):
        CASES.append((f"{_owner}.convert", [_module, _value], {}))
        CASES.append(("Module.contains", [_module, _value], {}))
    CASES.append((f"{_owner}.convert", [_module, AE(_module, 0)], {}))
    _other_element = AE(AM(AD("QQ", "y"), 2), [E("y"), 0])
    CASES.append((f"{_owner}.convert", [_module, _other_element], {}))
    CASES.append(("Module.contains", [_module, _other_element], {}))

for _rank in (0, 2):
    _module = AM(AD("QQ", "x", ideal=["x**2"]), _rank)
    CASES.append(("FreeModule.convert", [_module, 0], {}))
    CASES.append(("Module.convert", [_module, AE(_module, 0)], {}))
    CASES.append(("Module.convert", [_module, [0]], {}))
