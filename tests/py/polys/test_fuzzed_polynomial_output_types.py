"""Distinguish literal and symbolic integer results from polynomial helpers."""

from sympy_bela.sympy import QQ, Integer, Poly, Symbol, ground_roots
from sympy_bela.sympy.polys.numberfields.basis import round_two
from sympy_bela.sympy.polys.subresultants_qq_zz import res_q


def test_exact_monic_integer_shortcut_returns_literal_scale():
    x = Symbol("x")
    p = Poly(x**2 + 1)
    result, scale = p.make_monic_over_integers_by_scaling_roots()
    assert result == p and type(scale) is int and scale == 1
    _, scale = Poly(x**2 + 1, x, domain=QQ).make_monic_over_integers_by_scaling_roots()
    assert isinstance(scale, Integer) and scale == 1


def test_ground_root_multiplicities_are_literal_integers():
    x = Symbol("x")
    roots = ground_roots(x**3 * (x - 1)**2)
    assert roots == {0: 3, 1: 2}
    assert all(isinstance(root, Integer) for root in roots)
    assert all(type(multiplicity) is int for multiplicity in roots.values())


def test_resultant_literal_zero_is_not_a_symbolic_product_zero():
    x = Symbol("x")
    zero = res_q(x - 1, x - 1, x)
    assert type(zero) is int and zero == 0
    zero = res_q(x - 1, (x - 1)**2, x)
    assert isinstance(zero, Integer) and zero == 0


def test_round_two_returns_symbolic_discriminant():
    x = Symbol("x")
    _, dk = round_two(Poly(x))
    assert isinstance(dk, Integer) and dk == 1
