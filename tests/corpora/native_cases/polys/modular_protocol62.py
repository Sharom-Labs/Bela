"""Modular scalar protocols, including arbitrary-precision residues."""

from _native_case_types import X

CASES = [
    ("ModularInteger." + method, [X(domain, value)], {})
    for domain in ("GF(2)", "GF(7)", "GF(8)", "GF(2305843009213693951)")
    for value in ("0", "-2", "12345678901234567890123456789")
    for method in ("__hash__", "__str__", "__int__", "__pos__", "__bool__")
]
