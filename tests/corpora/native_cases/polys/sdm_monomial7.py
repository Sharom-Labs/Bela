"""Raw module monomials: arbitrary components, ragged zip and scalar slots."""

from _native_case_types import E, T

CASES = []
for m in (
    (),
    (0,),
    [E("label"), 1, 2],
    (True, -4, 2**100),
    (E("x"), 1.25, False),
    [[], E("a"), E("b")],
):
    for x in ((), (2, 3), [1], [True, 2**120], [E("x"), E("y")]):
        CASES.append(("sdm_monomial_mul", [m, x], {}))
        CASES.append(("sdm_monomial_lcm", [m, x], {}))

for x in (E("2"), E("0"), E("1/2"), E("1.5")):
    for a, b in ((True, x), (x, False)):
        CASES.append(("sdm_monomial_mul", [(0, b), (a,)], {}))

for m in ([T("label"), T("a"), T("b")], [T("label"), 1, 2]):
    for x in ((T("z"), T("c")), (2, 3)):
        for name in ("sdm_monomial_mul", "sdm_monomial_lcm"):
            CASES.append((name, [m, x], {}))
