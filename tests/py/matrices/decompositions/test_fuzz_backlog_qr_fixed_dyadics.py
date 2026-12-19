"""QR must not rationalize astronomical Float exponents to decide rank."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "matrix_class",
    ["Matrix", "ImmutableMatrix", "SparseMatrix", "ImmutableSparseMatrix"],
)
@pytest.mark.parametrize("power_column", [False, True])
@pytest.mark.parametrize(
    "assumptions", [{"real": True}, {"positive": True}, {"negative": True}]
)
def test_qr_fixed_dyadic_nonzero_certificate(matrix_class, power_column, assumptions):
    def build(module):
        tiny = module.Float("1e-20", 30) ** module.Float("2.0e+10", 30)
        assert tiny.is_positive is True
        assert tiny.is_zero is False
        x = module.Symbol("x")
        r = module.Symbol("r", **assumptions)
        right = 4**r if power_column else module.Integer(4)
        return getattr(module, matrix_class)([[tiny, right], [x**2, r / 4]])

    original = build(sympy)
    native = build(sympy_bela)
    assert sympy_bela.srepr(native) == sympy.srepr(original)
    expected = tuple(sympy.srepr(m) for m in original.QRdecomposition())
    actual = tuple(sympy_bela.srepr(m) for m in native.QRdecomposition())
    assert actual == expected
    assert all("_qr_fixed_dyadic" not in text for text in actual)
