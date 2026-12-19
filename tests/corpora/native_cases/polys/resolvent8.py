"""Shared resolvent lookup: exact, inexact, symbolic and finite ground domains."""

from _native_case_types import ST, D, E, T

CASES = []
for degree, number in ((4, 0), (4, 1), (5, 1), (6, 1), (6, 2)):
    for tail in (
        "2*x**3 - 3*x**2 + 5*x + 7",
        "x/3 + 2/5",
        "0.1*x**2 + 0.2*x + 0.3",
        "a*x + 1",
        "sqrt(2)*x + sqrt(3)",
        "0",
    ):
        CASES.append(
            (
                "get_resolvent_by_lookup",
                [E(f"Poly(x**{degree} + {tail}, x)"), number],
                {},
            )
        )
    CASES.append(
        ("get_resolvent_by_lookup", [E(f"Poly(2*x**{degree} + x + 3, x)"), number], {})
    )
for number in (True, False, 1.0, 1.5, -1, 2, E("1"), T("1"), None, []):
    CASES.append(("get_resolvent_by_lookup", [E("Poly(x**4 + x + 1, x)"), number], {}))
for poly in ("Poly(0, x)", "Poly(1, x)", "Poly(x**3 + 1, x)", "Poly(x**7 + 1, x)"):
    CASES.append(("get_resolvent_by_lookup", [E(poly), 0], {}))
for degree, number in ((4, 0), (4, 1), (5, 1), (6, 1), (6, 2)):
    CASES.append(
        (
            "get_resolvent_by_lookup",
            [E(f"Poly(x**{degree} + y*x + 1, x, y)"), number],
            {},
        )
    )
    CASES.append(
        (
            "get_resolvent_by_lookup",
            [
                ST("Poly.set_domain", E(f"Poly(x**{degree} + 3*x + 2, x)"), D("GF(5)")),
                number,
            ],
            {},
        )
    )
    CASES.append(
        (
            "get_resolvent_by_lookup",
            [
                E(
                    f"Poly(x**{degree} + 0.123456789012345678901234567890*x + 0.987654321098765432109876543210, x)"
                ),
                number,
            ],
            {},
        )
    )
for number in (1, 2):
    CASES.append(
        (
            "get_resolvent_by_lookup",
            [E("Poly(x**6 + 2**80*x**4 - 2**70*x**3 + 3*x + 7, x)"), number],
            {},
        )
    )
