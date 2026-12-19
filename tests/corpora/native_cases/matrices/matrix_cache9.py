"""Shared cache operations; positive native retrieval is in native_matrix_cache9.c."""

from _native_case_types import ST, M, T

KEY = T("sympy.physics.quantum.matrixcache.MatrixCache")


def cache():
    return ST("_obj_construct", KEY)


CASES = [
    ("MatrixCache.__init__", [ST("_obj_new", KEY)], {}),
    ("MatrixCache.__init__", [ST("_obj_new", KEY), None], {}),
    ("MatrixCache._store_matrix", [cache(), "a", "sympy", 7], {}),
    ("MatrixCache._sympy_matrix", [cache(), "a", M(((1, 2), (3, 4)))], {}),
    ("MatrixCache._numpy_matrix", [cache(), "a", None], {}),
    ("MatrixCache._scipy_sparse_matrix", [cache(), "a", None], {}),
    ("MatrixCache.cache_matrix", [cache(), "a", M(((1, 2), (3, 4)))], {}),
    ("MatrixCache.cache_matrix", [cache(), "a", None], {}),
    ("MatrixCache.get_matrix", [cache(), "missing", "sympy"], {}),
    ("MatrixCache.get_matrix", [cache(), "X", "sympy"], {}),
]
