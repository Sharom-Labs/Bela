"""Re-land tiny operations under the round-seven speed rule."""

from _native_case_types import AD, AM, ST, D, E, K, T


def scalar(expr):
    return ST("DomainScalar.from_sympy", K("DomainScalar"), E(expr))


CASES = []
for expr in ("0", "1", "1/2", "x+1", "sqrt(2)"):
    value = scalar(expr)
    for name in ("is_zero", "is_one", "to_sympy"):
        CASES.append(("DomainScalar." + name, [value], {}))
    for domain in ("QQ", "EX"):
        for name in ("to_domain", "convert_to"):
            CASES.append(("DomainScalar." + name, [value, D(domain)], {}))
for left, right in (("1", "1/2"), ("x", "1/2"), ("0", "1")):
    CASES.append(("DomainScalar.unify", [scalar(left), scalar(right)], {}))
for element in (0, 1):
    CASES.append(("DomainScalar.new", [K("DomainScalar"), element, D("ZZ")], {}))
for rank in (0, 2):
    CASES.append(("FreeModule.is_zero", [AM(AD("QQ", "x"), rank)], {}))
for degree in (0, 3, -1):
    for domain in ("ZZ", "QQ", "GF(2)"):
        CASES.append(("dup_random", [degree, -1, 1, D(domain)], {}))
CASES.append(("dup_random", [3, 10**25, 10**25 + 5, D("ZZ")], {}))
for function in ("exp(x)", "log(x)"):
    for extension in (T("exp"), T("log"), None):
        CASES.append(
            (
                "DifferentialExtension.indices",
                [ST("_diffext_build", E(function), E("x")), extension],
                {},
            )
        )
    CASES.append(
        (
            "DifferentialExtension.decrement_level",
            [ST("_diffext_build", E(function), E("x"))],
            {},
        )
    )
    CASES.append(
        (
            "DifferentialExtension.increment_level",
            [ST("_diffext_build", E(function), E("x"), T("log"), False, None, -2)],
            {},
        )
    )
