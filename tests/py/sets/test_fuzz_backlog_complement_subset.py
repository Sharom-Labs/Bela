"""Positive interval disjointness must prove containment in a difference."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    # Actual fuzzer shrinker result (original record 1794880131:235).
    ((-1, 0, False, False), (0, 2, True, False)),
    ((-2, -1, False, False), (1, 2, False, False)),
    ((2, 3, False, False), (-2, -1, False, False)),
    ((0, 1, False, False), (1, 2, True, False)),
    ((0, 1, False, True), (1, 2, False, False)),
    (("-oo", 0, True, True), (0, "oo", False, True)),
    (("-oo", 0, True, False), (0, "oo", True, True)),
]


def interval(module, data):
    start, end, left_open, right_open = data
    start = -module.oo if start == "-oo" else start
    end = module.oo if end == "oo" else end
    return module.Interval(start, end, left_open, right_open)


def build(module, universe, left, removed):
    a = interval(module, left)
    b = module.Complement(getattr(module.S, universe), interval(module, removed))
    return a, b


@pytest.mark.parametrize("universe", ["Reals", "Complexes"])
@pytest.mark.parametrize("left,removed", CASES)
def test_interval_is_inside_universe_minus_disjoint_interval(universe, left, removed):
    a, b = build(sympy, universe, left, removed)
    na, nb = build(sympy_bela, universe, left, removed)
    assert a.is_subset(b) is True
    assert na.is_subset(nb) is True
    assert sympy_bela.srepr(sympy_bela.Complement(na, nb)) == sympy.srepr(sympy.Complement(a, b))


def test_shared_closed_endpoint_is_not_disjoint():
    for module in (sympy, sympy_bela):
        a = module.Interval(0, 1)
        b = module.Complement(module.S.Complexes, module.Interval(1, 2))
        assert a.is_subset(b) is not True
        assert module.Complement(a, b).contains(1) is module.S.true


def test_unordered_endpoints_still_have_unknown_containment():
    x = sympy_bela.Symbol("x", real=True)
    a = sympy_bela.Interval(0, 1)
    b = sympy_bela.Complement(sympy_bela.S.Complexes, sympy_bela.Interval(x, x + 1))
    assert a.is_subset(b) is None
