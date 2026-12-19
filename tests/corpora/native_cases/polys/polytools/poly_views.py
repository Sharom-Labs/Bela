"""Identity and equality views of typed polynomial handles."""

from _native_case_types import ST, D, E, K, P

CASES = [
    ("Poly.eq", [P("x+1"), P("x+1")], {}),
    ("Poly.eq", [P("x+1"), P("x+2")], {}),
    ("Poly.eq", [P("x+1"), E("x+1")], {}),
    ("Poly.eq", [P("x+1"), E("x+1")], {"strict": True}),
    ("Poly.eq", [P("x+1"), P("x+1")], {"strict": True}),
    ("Poly.as_poly", [P("x+1")], {}),
    ("Poly.as_poly", [P("x+1"), E("x")], {"domain": D("QQ")}),
    ("Poly.as_poly", [P("x+1"), E("y")], {}),
]

CASES += [
    ("Poly.ne", [P("x+1"), P("x+2")], {}),
    ("Poly.ne", [P("x+1"), E("x+1")], {"strict": True}),
    ("Poly.rat_clear_denoms", [P("x/2+1"), P("x/3+2")], {}),
    ("Poly.rat_clear_denoms", [P("x+1"), P("y+2")], {}),
    ("Poly.rat_clear_denoms", [P("x/2+1"), 2], {}),
]

CASES += [
    (
        "Poly.rat_clear_denoms",
        [
            ST("Poly.__new__", K(cls), E(f), E("x")),
            ST("Poly.__new__", K(cls), E(g), E("x")),
        ],
        {},
    )
    for cls in ["Poly", "PurePoly"]
    for f, g in [
        ("x**2/y+1", "x**3+y"),
        ("0", "x/3+1"),
        ("x/2+1", "0"),
        ("x+1", "x+2"),
        ("x/(y+1)", "x/(y+2)"),
    ]
]
