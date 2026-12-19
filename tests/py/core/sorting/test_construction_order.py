"""Independent construction must preserve the bytes of a canonical expression."""

import sympy_bela.sympy as s
from sympy_bela.sympy.core.cache import clear_cache
from hypothesis import given
from hypothesis import strategies as st

from just.testing._determinism_probes import build_terms, renderer


@given(st.permutations(tuple(range(6))), st.permutations(tuple(range(6))))
def test_canonical_renderings_survive_reordering_and_cache_clears(creation, insertion):
    fixed = tuple(range(6))
    clear_cache()
    reference = build_terms(s, fixed, fixed)
    expected = renderer(s, reference)
    assert renderer(s, build_terms(s, creation, insertion)) == expected
    clear_cache()
    assert renderer(s, build_terms(s, creation, insertion)) == expected
    assert renderer(s, reference) == expected


@given(st.permutations(tuple(range(5))))
def test_symbolic_sets_and_explicit_dummy_roles_survive_reordering(creation):
    def build(order):
        dummies = {i: s.Dummy("d", dummy_index=85310 + i) for i in order}
        terms = [dummies[i] + s.Integer(i) for i in order]
        values = s.FiniteSet(*terms)
        return renderer(s, s.Add(*terms)), s.srepr(values), [s.srepr(x) for x in values]

    clear_cache()
    fixed = build(range(5))
    clear_cache()
    assert build(creation) == fixed


def test_fresh_dummy_does_not_capture_an_existing_symbol(record_property):
    first, second = s.Dummy(), s.Dummy()
    e = 2 * first + second
    assert e.subs(first, 0) == second
    assert e.subs(second, 0) == 2 * first
    # Publish actual bytes to the optional test-order observer. Pytest's
    # ordinary assertion does not require a fixed process counter.
    record_property("fresh-dummy-str", str(e))
    record_property("fresh-dummy-srepr", s.srepr(e))
