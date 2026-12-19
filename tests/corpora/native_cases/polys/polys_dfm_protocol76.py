"""Python-ground-types DFM is an intentionally unavailable backend."""

from _native_case_types import D, K

CASES = [
    ("DFM_dummy._supports_domain", [K("DFM"), D("ZZ")], {}),
    ("DFM_dummy._supports_domain", [K("DFM"), D("QQ")], {}),
    ("DFM_dummy._get_flint_func", [K("DFM"), D("ZZ")], {}),
    ("DFM_dummy.__init__", [None], {}),
    ("DFM_dummy.__init__", [None, 1], {"unused": 2}),
]
