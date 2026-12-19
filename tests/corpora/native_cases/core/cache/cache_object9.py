"""Cache registry lists, constructed through the shared instance protocol."""

from _native_case_types import ST, T

KEY = T("sympy.core.cache._cache")
CASES = [
    ("_cache.clear_cache", [ST("_obj_construct", KEY)], {}),
    ("_cache.clear_cache", [ST("_obj_construct", KEY, [1, None, "x"])], {}),
    ("_cache.print_cache", [ST("_obj_construct", KEY)], {}),
    ("_cache.print_cache", [ST("_obj_construct", KEY, [1])], {}),
]
