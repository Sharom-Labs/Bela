"""Retain raw oracles; certify scalar math rather than normalize actual output."""

import ast

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import load_adoptions

ADOPTIONS = load_adoptions("shared_kernel_alias_adoptions.json")


@pytest.mark.parametrize("source", ADOPTIONS)
def test_raw_native_value_matches_the_immutable_pinned_math(source):
    item = ADOPTIONS[source]
    native = ast.literal_eval(item["raw_native"])
    pin = ast.literal_eval(item["raw_pin"])
    assert native[0] == pin[0] == "ok"
    if native != pin:
        # Independent exact scalar constructors only: no numerical probes,
        # simplified oracle assertions, or normalization of a live result.
        assert eval(native[1], vars(sympy)) == eval(pin[1], vars(sympy))
    if "full_pin" in item:
        assert item["expected"].split(" | ")[0] == native[1]
        assert item["full_pin"].split(" | ")[0] == pin[1]


def test_quartic_alias_roots_are_distinct_complete_and_exact():
    item = ADOPTIONS["roots(legendre(4, x), x)"]
    roots = eval(ast.literal_eval(item["raw_native"])[1], vars(sympy))
    x = sympy.Symbol("x")
    polynomial = sympy.legendre(4, x)
    assert len(roots) == sum(roots.values()) == sympy.degree(polynomial, x) == 4
    for root, multiplicity in roots.items():
        assert multiplicity == 1 and root.is_real is True
        assert sympy.expand(polynomial.subs(x, root)) == 0


@pytest.mark.parametrize("module", [sympy, sympy_bela])
def test_removed_pretty_set_union_term_is_provably_empty(module):
    x = module.Symbol("x")
    point = module.FiniteSet(x)
    members = module.FiniteSet(x, module.Float("0.1"))
    union = members | module.Interval(x, 0)
    assert point.is_subset(members) is True
    assert point.is_subset(union) is True
    assert module.Complement(point, union) == module.S.EmptySet
