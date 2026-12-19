"""The rational constructor preserves source integers before reduction."""
from _native_case_types import C, T

CLS = C("external.pythonmpq.PythonMPQ")
CASES = [
    ("PythonMPQ.__new__", [CLS, value], {})
    for value in (True, False, 0, 1, -2, T("1.25e-2"), T("١٢/٣"))
] + [
    ("PythonMPQ.__new__", [CLS, n, d], {})
    for n, d in ((True, True), (False, True), (2, -4), (0, 0), (2, 0))
]
