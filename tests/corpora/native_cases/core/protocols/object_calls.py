"""General native call probes, including unordered-result observations."""

from _native_case_types import OB, T

from _native_cases_data.assumptions.encoded_cnf import SET_CHECK_CASES

CASES = [
    (
        "_obj_call",
        [
            OB("sympy.polys.numberfields.modules.InnerEndomorphism", None, 2),
            T("mapping"),
            3,
        ],
        {},
    ),
    *SET_CHECK_CASES,
]
