"""Domain subscriptions construct polynomial rings from source arguments."""

from _native_case_types import D, E, T

CASES = []
for domain in ("ZZ", "QQ", "EX"):
    for symbols in (E("x"), (E("x"), E("y")), [E("x"), E("y")], T("xy")):
        CASES.append(("Domain.__getitem__", [D(domain), symbols], {}))
