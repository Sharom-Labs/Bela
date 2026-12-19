"""Domain source representation, inequality and numerical delegation."""

from _native_case_types import D, X

CASES = []
for domain in ("ZZ", "QQ", "EX"):
    CASES.append(("Domain.__repr__", [D(domain)], {}))
    for other in (D("ZZ"), D("QQ"), 1, None):
        CASES.append(("Domain.__ne__", [D(domain), other], {}))
for domain, value in (("ZZ", 3), ("QQ", X("QQ", "1/3"))):
    for precision in (None, 5, 30):
        CASES.append(("Domain.n", [D(domain), value, precision], {}))
