"""A number is no generator, so that iterating over a domain by index ends."""

import pytest
from sympy_bela.sympy import GF, QQ, ZZ, GeneratorsError, symbols

x, y = symbols("x y")


@pytest.mark.parametrize("domain", [ZZ, QQ, GF(7), ZZ[x], ZZ.frac_field(x)])
def test_number_is_no_generator(domain):
    with pytest.raises(GeneratorsError):
        domain[0]
    with pytest.raises(GeneratorsError):
        next(iter(domain))


def test_number_among_generators():
    with pytest.raises(GeneratorsError):
        ZZ[x, 0]
    with pytest.raises(GeneratorsError):
        ZZ.frac_field(0)


def test_generators_still_work():
    assert ZZ[x, y] == ZZ[[x, y]] == ZZ.poly_ring(x, y)
    assert ZZ["x"] == ZZ[x]
