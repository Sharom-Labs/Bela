"""Reachable source paths of the empty NumPy matrix factory."""

from _native_case_types import ST, T

KEY = T("sympy.stats.matrix_distributions.SampleMatrixNumpy")
BARE = ST("_obj_new", KEY)
CLS = ST("_obj_class", BARE)
CASES = [
    ("SampleMatrixNumpy.__new__", [CLS, None, ()], {}),
    ("SampleMatrixNumpy.__new__", [CLS, 7, [2, 3], None], {}),
    ("SampleMatrixNumpy.__new__", [CLS, [], None, {"seed": 1}], {}),
    ("SampleMatrixNumpy._sample_numpy", [CLS, None, (), None], {}),
    ("SampleMatrixNumpy._sample_numpy", [CLS, [1, 2], 3, 42], {}),
    ("SampleMatrixNumpy._sample_numpy", [CLS, BARE, [], None], {}),
]
