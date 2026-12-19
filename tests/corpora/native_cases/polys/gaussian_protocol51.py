"""Gaussian protocols exercise real integral and rational coordinates."""

from _native_case_types import X

CASES = []
for domain in ("ZZ_I", "QQ_I"):
    for expression in ("0", "1", "I", "2 - 3*I", "-2 + 3*I"):
        for method in ("__pos__", "__bool__", "__hash__"):
            CASES.append(("GaussianElement." + method, [X(domain, expression)], {}))
for method in ("__pos__", "__bool__", "__hash__"):
    CASES.append(("GaussianElement." + method, [X("QQ_I", "1/2 - I/3")], {}))
