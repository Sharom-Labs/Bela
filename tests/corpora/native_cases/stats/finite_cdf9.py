"""Finite sorting-key calls using actual native finite probability spaces."""

from _native_case_types import ST, R

D = R("Die('CDF9', 6)")
CASES = [
    ("FinitePSpace.sorted_cdf", [ST("pspace", D), D], {}),
    ("FinitePSpace.sorted_cdf", [ST("pspace", D), D, True], {}),
    ("FinitePSpace.sorted_cdf", [ST("pspace", D), R("2*Die('CDF9', 6)")], {}),
]
