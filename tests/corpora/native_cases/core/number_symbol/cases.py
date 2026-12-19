"""The named empty base method accepts arbitrary unused objects."""

from _native_case_types import E, T

CASES = [
    ("NumberSymbol.approximation", [receiver, kind], {})
    for receiver in [E("pi"), E("E"), None, [], T("opaque")]
    for kind in [None, [], T("ignored")]
]
CASES += [("NumberSymbol.approximation", [E("pi")], {"number_cls": {}})]
