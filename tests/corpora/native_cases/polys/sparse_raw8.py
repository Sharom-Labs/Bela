"""Domain-free transpose retains raw keys and coefficients, including zeros."""

from _native_case_types import E, T

CASES = []
for matrix in (
    {},
    {0: {}},
    {0: {1: 2}},
    {0: {0: 0, 1: False}, 2: {0: None, 1: [2, 3]}},
    {-2: {10**80: E("x"), -1: E("1/3")}, 10**90: {-1: 2.5}},
    {T("row"): {T("column"): T("value")}},
    {(1, 2): {(3, 4): 7}},
):
    CASES.append(("sdm_transpose", [matrix], {}))
