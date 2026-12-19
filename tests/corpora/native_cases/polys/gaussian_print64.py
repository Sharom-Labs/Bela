"""Gaussian source printing through immutable leaves and their live parents."""

from _native_case_types import X

CASES = [
    ("GaussianElement." + method, [X(domain, value)], {})
    for domain in ("ZZ_I", "QQ_I")
    for value in (
        "0",
        "1",
        "-2",
        "I",
        "-I",
        "2+3*I",
        "-2-3*I",
        "123456789012345678901+I",
    )
    for method in ("__repr__", "__str__")
]
