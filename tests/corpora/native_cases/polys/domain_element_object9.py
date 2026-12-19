"""The base trait is deliberately abstract; state-free construction is real."""

from _native_case_types import OB

BASE = OB("sympy.polys.domains.domainelement.DomainElement")
CASES = [
    ("DomainElement.parent", [BASE], {}),
]
