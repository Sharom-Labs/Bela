"""Shared monomial receiver and constructor cases."""

from _native_case_types import OB, E

M = OB("sympy.polys.monomials.Monomial", (2, 3), (E("x"), E("y")))
PLAIN = OB("sympy.polys.monomials.Monomial", (2, 3))
BIG = OB("sympy.polys.monomials.Monomial", (2**80, -3), (E("x"), E("y")))
CASES = [
    ("Monomial.as_expr", [M], {}),
    (
        "Monomial.as_expr",
        [
            OB(
                "sympy.polys.monomials.Monomial",
                OB("sympy.polys.monomials.Monomial", (2, 3)),
                (E("x"), E("y")),
            )
        ],
        {},
    ),
    ("Monomial.as_expr", [M, E("y"), E("x")], {}),
    ("Monomial.as_expr", [PLAIN], {}),
    ("Monomial.as_expr", [BIG], {}),
    ("Monomial.as_expr", [OB("sympy.polys.monomials.Monomial", E("x*y**2"))], {}),
    ("Monomial.gcd", [M, 17], {}),
    ("Monomial.__eq__", [M, E("Tuple(2,3)")], {}),
    ("Monomial.__mul__", [M, 17], {}),
    ("Monomial.rebuild", [M, (7, 8)], {}),
    ("Monomial.rebuild", [M, (7,), (E("z"),)], {}),
    ("Monomial.rebuild", [M, (7,), ()], {}),
    ("Monomial.gcd", [M, (1, 4)], {}),
    ("Monomial.lcm", [BIG, (2**81, -7)], {}),
    ("Monomial.__mul__", [M, (1, 4)], {}),
    ("Monomial.__truediv__", [M, (1, 2)], {}),
    ("Monomial.__truediv__", [M, (3, 2)], {}),
    ("Monomial.__floordiv__", [M, OB("sympy.polys.monomials.Monomial", (1, 2))], {}),
    ("Monomial.__pow__", [M, 3], {}),
    ("Monomial.__pow__", [M, -1], {}),
    ("Monomial.__eq__", [M, (2, 3)], {}),
    ("Monomial.__ne__", [M, (2, 4)], {}),
    ("Monomial.__eq__", [M, OB("sympy.polys.monomials.Monomial", (2, 3))], {}),
]


# Round 9 general slotted object family.
A = OB("sympy.polys.monomials.Monomial", (3, 2), (E("x"), E("y")))
B = OB("sympy.polys.monomials.Monomial", (1, 1))

ROUND9_CASES = [
    ("Monomial.__init__", [A, (2, 4)], {}),
    ("Monomial.rebuild", [A, (1, 2)], {}),
    ("Monomial.__len__", [A], {}),
    ("Monomial.__iter__", [A], {}),
    ("Monomial.__getitem__", [A, 1], {}),
    ("Monomial.__str__", [A], {}),
    ("Monomial.as_expr", [A], {}),
    ("Monomial.__eq__", [A, B], {}),
    ("Monomial.__ne__", [A, B], {}),
    ("Monomial.__mul__", [A, B], {}),
    ("Monomial.__truediv__", [A, B], {}),
    ("Monomial.__floordiv__", [A, (1, 1)], {}),
    ("Monomial.__pow__", [A, 2], {}),
    ("Monomial.gcd", [A, B], {}),
    ("Monomial.lcm", [A, B], {}),
]
# Public hashes include the class name/string hashes and are process-local.
# They need a relational C assertion, not an integer copied from another run.


ROUND9_CASES.extend(
    [
        ("monomial_mul", [(3, 4, 1), (1, 2, 0)], {}),
        ("monomial_mul", [(3, 4, 1), (1,)], {}),
        ("monomial_ldiv", [(3, 4, 1), (1, 2, 2)], {}),
        ("monomial_ldiv", [(), (1,)], {}),
        ("monomial_div", [(3, 4, 1), (1, 2, 0)], {}),
        ("monomial_div", [(3, 4, 1), (1, 2, 2)], {}),
        ("monomial_pow", [(3, 4, 1), 3], {}),
        ("monomial_pow", [(3, 4, 1), -2], {}),
        ("monomial_gcd", [(1, 4, 1), (3, 2, 0)], {}),
        ("monomial_gcd", [(1, 4, 1), ()], {}),
        ("monomial_lcm", [(1, 4, 1), (3, 2, 0)], {}),
        ("monomial_lcm", [(1, 4, 1), (3,)], {}),
    ]
)

ROUND9_CASES.extend(
    [
        (
            "Monomial.as_expr",
            [OB("sympy.polys.monomials.Monomial", (1, 2)), E("x"), E("y")],
            {},
        ),
        ("Monomial.as_expr", [OB("sympy.polys.monomials.Monomial", (1, 2))], {}),
        ("Monomial.__truediv__", [B, (2, 3)], {}),
        ("Monomial.__floordiv__", [B, (2, 3)], {}),
        ("Monomial.__eq__", [B, (1, 1)], {}),
        ("Monomial.__eq__", [B, [1, 1]], {}),
        ("Monomial.rebuild", [A, (2, 1), ()], {}),
        ("Monomial.__len__", [OB("sympy.polys.monomials.Monomial", "x**2*y")], {}),
    ]
)

CASES.extend(ROUND9_CASES)

CASES.extend(
    [
        ("monomial_deg", [()], {}),
        ("monomial_deg", [(2**80, -3, 4)], {}),
        ("monomial_deg", [(True, False, 4)], {}),
        ("monomial_deg", [(1.5, 2.5)], {}),
        ("monomial_deg", [(E("x"), 2)], {}),
    ]
)
