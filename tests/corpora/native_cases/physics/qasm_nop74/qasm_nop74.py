"""Valid unbound Source pass-body calls, without a nominal Qasm stand-in."""

from _native_case_types import E, T

CASES = [
    ("Qasm.nop", [receiver, *args], {})
    for receiver in (None, 3, T("raw"))
    for args in ((), (E("x"), None, T("ignored")))
]
CASES += [("Qasm.nop", [], {}), ("Qasm.nop", [None], {"unexpected": True})]
