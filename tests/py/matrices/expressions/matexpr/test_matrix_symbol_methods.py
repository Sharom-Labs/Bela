"""MatrixSymbol methods that return the symbol itself."""

import sympy_bela.sympy as sympy_bela


class NeverInspect:
    def __bool__(self):
        raise AssertionError("ignored arguments must not be inspected")


def test_as_coeff_mul_ignores_its_argument_and_canonicalize_is_identity():
    matrix = sympy_bela.MatrixSymbol("A", 2, 2)
    coefficient, original = matrix.as_coeff_Mul(NeverInspect())
    assert coefficient is sympy_bela.S.One
    assert original is matrix
    assert matrix.canonicalize() is matrix
