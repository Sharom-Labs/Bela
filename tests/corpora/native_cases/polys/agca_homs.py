"""Homomorphisms constructed through public table calls, including C composition."""

from _native_case_types import AD, AM, ST, E

CASES = []
for order in ("grevlex", "ilex"):
    ring = AD("QQ", "x", order=order)
    free = AM(ring, 2)
    sub = AM(ring, 2, "sub", (("x", "0"), ("0", "x")))
    zero = AM(ring, 2, "sub")
    quotient = AM(ring, 2, "quotient", (("x", "0"),))
    subquot = AM(ring, 2, "subquotient", (("1", "0"), ("0", "1")), killed=(("x", "0"),))
    for matrix in [[[1, 0], [0, 1]], [[0, 0], [0, 0]], [[E("x"), 0], [0, 1]]]:
        hom = ST("homomorphism", free, free, matrix)
        CASES.append(("homomorphism", [free, free, matrix], {}))
        for name in [
            "image",
            "kernel",
            "is_injective",
            "is_surjective",
            "is_isomorphism",
            "is_zero",
        ]:
            CASES.append(("ModuleHomomorphism." + name, [hom], {}))
        for name, other in [
            ("restrict_domain", sub),
            ("restrict_codomain", free),
            ("quotient_domain", zero),
            ("quotient_codomain", sub),
        ]:
            CASES.append(("ModuleHomomorphism." + name, [hom, other], {}))
    for owner, method, receiver in [
        ("FreeModule", "identity_hom", free),
        ("SubModule", "identity_hom", sub),
        ("QuotientModule", "identity_hom", quotient),
        ("SubModule", "inclusion_hom", sub),
        ("QuotientModule", "quotient_hom", quotient),
        ("SubQuotientModule", "quotient_hom", subquot),
    ]:
        CASES.append((owner + "." + method, [receiver], {}))
    for domain, codomain, matrix in [
        (sub, free, [[E("x"), 0], [0, E("x")]]),
        (free, quotient, [[1, 0], [0, 1]]),
        (free, free, []),
        (free, AM(AD("QQ", "y"), 2), []),
        (1, free, []),
        (free, 1, []),
    ]:
        CASES.append(("homomorphism", [domain, codomain, matrix], {}))


"""AGCA maps with actual modules and general source-field owners."""
from _native_case_types import AD, AE, AM, OB, E

ring = AD("QQ", "x")
free = AM(ring, 2)
sub = AM(ring, 2, "sub", (("x", "0"), ("0", "x")))
zero = AM(ring, 2, "sub")
hom = OB(
    "sympy.polys.agca.homomorphisms.FreeModuleHomomorphism",
    free,
    free,
    [[1, 0], [E("x"), 0]],
)
base = OB("sympy.polys.agca.homomorphisms.ModuleHomomorphism", free, free)
subhom = OB(
    "sympy.polys.agca.homomorphisms.SubModuleHomomorphism", sub, free, [[1, 0], [0, 1]]
)
for name in (
    "kernel",
    "image",
    "is_injective",
    "is_surjective",
    "is_isomorphism",
    "is_zero",
):
    CASES.append(("ModuleHomomorphism." + name, [hom], {}))
for name in (
    "_kernel",
    "_image",
    "_compose",
    "_mul_scalar",
    "_add",
    "_apply",
    "_restrict_domain",
    "_restrict_codomain",
    "_quotient_domain",
    "_quotient_codomain",
):
    args = (
        [base]
        if name in {"_kernel", "_image"}
        else [base, base if name in {"_compose", "_add"} else free]
    )
    CASES.append(("ModuleHomomorphism." + name, args, {}))
for name, arg in [
    ("__call__", [1, 2]),
    ("__mul__", 2),
    ("__rmul__", 2),
    ("__add__", hom),
    ("__sub__", hom),
    ("__eq__", hom),
    ("__ne__", 1),
    ("_check_hom", hom),
    ("restrict_domain", free),
    ("restrict_codomain", free),
    ("quotient_domain", zero),
    ("quotient_codomain", zero),
]:
    CASES.append(("ModuleHomomorphism." + name, [hom, arg], {}))
CASES += [
    ("ModuleHomomorphism.__init__", [base, free, free], {}),
    ("MatrixHomomorphism.__init__", [hom, free, free, [[1, 0], [0, 1]]], {}),
]
for name in ("_sympy_matrix", "__repr__"):
    CASES.append(("MatrixHomomorphism." + name, [hom], {}))
for name, arg in [
    ("_restrict_domain", sub),
    ("_restrict_codomain", free),
    ("_quotient_domain", zero),
    ("_quotient_codomain", zero),
    ("_add", hom),
    ("_mul_scalar", 2),
    ("_compose", hom),
]:
    CASES.append(("MatrixHomomorphism." + name, [hom, arg], {}))
for name in ("_kernel", "_image"):
    CASES.append(("FreeModuleHomomorphism." + name, [hom], {}))
    CASES.append(("SubModuleHomomorphism." + name, [subhom], {}))
CASES += [
    ("FreeModuleHomomorphism._apply", [hom, AE(free, [1, 2])], {}),
    ("SubModuleHomomorphism._apply", [subhom, AE(sub, [E("x"), 0])], {}),
]

CASES.append(("ModuleHomomorphism.__truediv__", [hom, 2], {}))
