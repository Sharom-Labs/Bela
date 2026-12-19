"""Shared domain scalar kernels retain nominal type and domain ownership."""

import importlib

import pytest
import sympy_bela.sympy as s
from compat_imports import import_compat
from sympy_bela.sympy.polys.matrices.domainscalar import DomainScalar


def test_conversion_retains_the_requested_domain():
    domain = s.QQ.poly_ring(s.Symbol("t"))
    scalar = DomainScalar.from_sympy(s.Rational(1, 2))
    result = scalar.to_domain(domain)
    assert type(result) is DomainScalar
    assert result.domain is domain
    assert result.to_sympy() == s.Rational(1, 2)
    assert scalar.domain == s.QQ


def test_unify_shares_one_domain_owner():
    x = s.Symbol("x")
    a = DomainScalar.from_sympy(x + 1)
    b = DomainScalar.from_sympy(s.Rational(1, 2))
    c, d = a.unify(b)
    assert type(c) is type(d) is DomainScalar
    assert c.domain is d.domain
    assert c.domain == s.QQ.poly_ring(x)
    assert c.to_sympy() == x + 1
    assert d.to_sympy() == s.Rational(1, 2)


def test_new_is_an_unchecked_identity_preserving_allocator():
    element = object()
    domain = object()
    scalar = DomainScalar.new(element, domain)
    assert scalar.element is element
    assert scalar.domain is domain


@pytest.mark.parametrize("value", [s.Integer(0), s.Integer(1), s.Rational(1, 2)])
def test_scalar_predicates(value):
    scalar = DomainScalar.from_sympy(value)
    assert scalar.is_zero() is (value == 0)
    assert scalar.is_one() is (value == 1)


def test_constructor_retains_element_and_domain_identity():
    element = s.QQ(2, 3)
    scalar = DomainScalar(element, s.QQ)
    assert scalar.element is element
    assert scalar.domain is s.QQ


def test_constructor_rejects_a_non_domain():
    with pytest.raises(TypeError, match="^domain should be of type Domain$"):
        DomainScalar(s.QQ(1), object())


def test_invalid_element_error_message():
    class Element:
        def __str__(self):
            return "operand"

    with pytest.raises(TypeError) as caught:
        DomainScalar(Element(), s.QQ)
    assert str(caught.value) == "element operand should be in domain QQ"


@pytest.mark.parametrize("library", ["sympy_bela", "sympy"])
def test_passive_scalar_fields_and_unified_parent(library):
    lib = import_compat(library)
    cls = importlib.import_module(library + ".polys.matrices.domainscalar").DomainScalar
    x = lib.Symbol("x")
    a, b = cls.from_sympy(x).unify(cls.from_sympy(lib.Rational(1, 2)))
    assert a.domain == b.domain
    assert a.to_sympy() == x
    assert b.to_sympy() == lib.Rational(1, 2)
    destination = lib.QQ.poly_ring(x)
    assert a.to_domain(destination).domain == destination
