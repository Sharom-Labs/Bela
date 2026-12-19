"""Reviewed shared-API cases: the dense coefficient lists of the orthogonal
polynomials and the Appell sequences."""

from _native_case_types import D, X


def _h():
    return X("QQ", "1/2")


CASES = [
    ("dup_chebyshevt", [5, D("ZZ")], {}),
    ("dup_chebyshevt", [0, D("ZZ")], {}),
    ("dup_chebyshevt", [4, D("QQ")], {}),
    ("dup_chebyshevu", [5, D("ZZ")], {}),
    ("dup_chebyshevu", [1, D("QQ")], {}),
    ("dup_hermite", [4, D("ZZ")], {}),
    ("dup_hermite", [3, D("QQ")], {}),
    ("dup_hermite_prob", [5, D("ZZ")], {}),
    ("dup_hermite_prob", [2, D("QQ")], {}),
    ("dup_legendre", [4, D("QQ")], {}),
    ("dup_legendre", [1, D("QQ")], {}),
    ("dup_laguerre", [3, X("QQ", "0"), D("QQ")], {}),
    ("dup_laguerre", [2, _h(), D("QQ")], {}),
    ("dup_jacobi", [3, _h(), X("QQ", "2"), D("QQ")], {}),
    ("dup_jacobi", [1, X("QQ", "1"), X("QQ", "1"), D("QQ")], {}),
    ("dup_gegenbauer", [3, _h(), D("QQ")], {}),
    ("dup_gegenbauer", [2, X("QQ", "3"), D("QQ")], {}),
    ("dup_spherical_bessel_fn", [3, D("ZZ")], {}),
    ("dup_spherical_bessel_fn", [1, D("ZZ")], {}),
    ("dup_spherical_bessel_fn_minus", [3, D("ZZ")], {}),
    ("dup_spherical_bessel_fn_minus", [1, D("ZZ")], {}),
    ("dup_bernoulli", [4, D("QQ")], {}),
    ("dup_bernoulli", [1, D("QQ")], {}),
    ("dup_bernoulli_c", [4, D("QQ")], {}),
    ("dup_bernoulli_c", [3, D("QQ")], {}),
    ("dup_genocchi", [4, D("ZZ")], {}),
    ("dup_genocchi", [5, D("ZZ")], {}),
    ("dup_euler", [4, D("QQ")], {}),
    ("dup_euler", [3, D("QQ")], {}),
    ("dup_andre", [5, D("ZZ")], {}),
    ("dup_andre", [4, D("QQ")], {}),
]
