"""`dom` of the isolating intervals, against SymPy's `polys/rootisolation.py`."""

import pytest
import sympy as sympy_reference
from sympy_bela import sympy as bela


def interval_of(library, coefficients, index, domain):
    variable = library.Symbol("t")
    polynomial = library.Poly(coefficients, variable, domain=domain)
    return library.CRootOf(polynomial, index)._get_interval()


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("coefficients", [[2, 0, -7, 3, 5, 1], [1, 0, 0, 0, 11]])
def test_domain_of_every_root_agrees_with_sympy(coefficients, domain):
    for index in range(len(coefficients) - 1):
        expected = interval_of(sympy_reference, coefficients, index, domain)
        actual = interval_of(bela, coefficients, index, domain)
        assert str(actual.dom) == str(expected.dom)
        assert actual.dom is getattr(bela, str(expected.dom))


def test_domain_survives_refinement_and_conjugation():
    real = interval_of(bela, [1, 0, -4, -9], 0, "ZZ")
    rectangle = interval_of(bela, [1, 0, -4, -9], 1, "ZZ")
    assert {i.dom for i in (real, real.refine(), real.refine_step(3))} == {bela.ZZ}
    assert {
        i.dom
        for i in (
            rectangle,
            rectangle.refine(),
            rectangle.refine_step(3),
            rectangle.conjugate(),
        )
    } == {bela.QQ}
