"""Container-only finite-field selectors keep caller coefficient objects."""

from _native_case_types import D, E, T

CASES = []
for f in ([], (), [2, 3], [0, 2**100], T("abc"), [E("x"), E("y")]):
    CASES.append(("gf_degree", [f], {}))
    for domain in ("ZZ", "QQ"):
        for name in ("gf_LC", "gf_TC"):
            CASES.append((name, [f, D(domain)], {}))
for f in (None, 1):
    CASES.append(("gf_degree", [f], {}))
for name in ("gf_LC", "gf_TC"):
    CASES.append((name, [[], 17], {}))
