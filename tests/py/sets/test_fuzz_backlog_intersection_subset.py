"""An intersection cannot retain members outside one of its operands."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("domain", ["Complexes", "Reals", "Integers"])
@pytest.mark.parametrize("target", ["domain", "finite"])
def test_intersection_subset_of_operand(domain, target):
    def observe(lib):
        x = lib.Symbol("x")
        base = getattr(lib.S, domain)
        finite = lib.FiniteSet(x)
        intersection = lib.Intersection(base, finite)
        superset = base if target == "domain" else finite
        return (
            intersection.is_subset(superset),
            lib.srepr(lib.Complement(intersection, superset)),
        )

    expected = observe(sympy)
    assert expected == (True, "EmptySet")
    assert observe(sympy_bela) == expected


def test_intersection_subset_does_not_turn_unknown_into_false():
    def observe(lib):
        x, y = lib.symbols("x y")
        intersection = lib.Intersection(lib.S.Complexes, lib.FiniteSet(x))
        return intersection.is_subset(lib.FiniteSet(y))

    assert observe(sympy) is None
    assert observe(sympy_bela) is None
