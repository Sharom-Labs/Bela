"""A finite complex coefficient must not poison a symbolic Gram matrix."""

import sympy_bela.sympy as s


def test_gram_characteristic_polynomial_with_finite_conjugate():
    x = s.Symbol("x")
    w = s.LambertW(-1)
    assert s.conjugate(w).is_finite is True
    assert (1 + w * s.conjugate(w)).is_finite is True
    a = s.Matrix([[1, w], [x, 1]])
    assert (a.H * a).charpoly().all_coeffs()[0] == 1
    values = a.singular_values()
    assert len(values) == 2
    assert all(not v.has(s.nan) for v in values)
