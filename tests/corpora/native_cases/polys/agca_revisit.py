"""AGCA predicates and set operations revisited against SymPy, not old bela."""

from _native_case_types import AD, AI, AM

CASES = []
for order in ("grevlex", "ilex"):
    ring = AD("QQ", "x", order=order)
    free = AM(ring, 2)
    sub = AM(ring, 2, "sub", (("x", "0"), ("0", "x")))
    full = AM(ring, 2, "sub", (("1", "0"), ("0", "1")))
    zero = AM(ring, 2, "sub")
    quotient = AM(ring, 2, "quotient", (("x", "0"),))
    subquot = AM(ring, 2, "subquotient", (("1", "0"), ("0", "1")), killed=(("x", "0"),))
    for owner, receiver in [
        ("FreeModule", free),
        ("SubModule", sub),
        ("QuotientModule", quotient),
    ]:
        for other in [
            free,
            sub,
            full,
            zero,
            quotient,
            subquot,
            AM(AD("QQ", "y"), 2),
            1,
            None,
        ]:
            CASES.append((owner + ".is_submodule", [receiver, other], {}))
    for receiver in [sub, full, zero, subquot]:
        CASES.append(("SubModule.is_zero", [receiver], {}))
    for receiver in [
        quotient,
        AM(ring, 2, "quotient", (("1", "0"), ("0", "1"))),
        AM(ring, 0, "quotient"),
    ]:
        CASES.append(("QuotientModule.is_zero", [receiver], {}))
    for receiver in [sub, full, zero]:
        CASES.append(("SubModule.is_full_module", [receiver], {}))
    CASES.append(("SubQuotientModule.is_full_module", [subquot], {}))
    for other in [sub, full, zero, free, 1, AM(ring, 1, "sub", (("x",),))]:
        CASES.append(("SubModule.union", [sub, other], {}))
    for name in ["union", "product", "intersect"]:
        for other in [
            AI(ring, "x**2"),
            AI(ring),
            AI(ring, "1"),
            AI(AD("QQ", "y"), "y"),
            1,
        ]:
            CASES.append(("Ideal." + name, [AI(ring, "x"), other], {}))
