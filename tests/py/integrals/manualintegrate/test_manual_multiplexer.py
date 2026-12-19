"""Ordered predicate dispatch preserves live mappings and iterator ownership."""

# ruff: noqa: B023 -- differential callbacks finish within their loop iteration.

import importlib

import pytest


def owner(root):
    return importlib.import_module(root + ".integrals.manualintegrate")


@pytest.mark.parametrize("matched", [None, 0, 1, 2])
def test_multiplexer_first_match_selection(matched):
    observations = []
    for root in ("sympy_bela", "sympy"):
        events = []
        expr, result = object(), object()

        def predicate(index):
            def pred(value):
                assert value is expr
                events.append(("pred", index))
                return index == matched

            return pred

        def action(index):
            def apply(value):
                assert value is expr
                events.append(("rule", index))
                return result

            return apply

        conditions = {predicate(index): action(index) for index in range(3)}
        actual = owner(root).multiplexer(conditions)(expr)
        assert actual is (None if matched is None else result)
        observations.append(events)
    assert observations[0] == observations[1]
