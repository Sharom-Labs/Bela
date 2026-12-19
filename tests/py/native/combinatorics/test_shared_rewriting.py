"""Shared rewriting state and live rules, rather than receiver snapshots."""

import importlib

import sympy
import sympy_bela.sympy as sympy_bela


def system(lib=sympy_bela):
    fg = importlib.import_module(f"{lib.__name__}.combinatorics.free_groups")
    fp = importlib.import_module(f"{lib.__name__}.combinatorics.fp_groups")
    cls = importlib.import_module(
        f"{lib.__name__}.combinatorics.rewritingsystem"
    ).RewritingSystem
    group, x, y = fg.free_group("x,y")
    return cls(fp.FpGroup(group, [x**2, y**3, (x * y) ** 2])), x, y


def reference_completion(reference, **kwargs):
    def refresh():
        value, _, _ = system(sympy)
        view = value.rules
        result = value.make_confluent(**kwargs)
        return [result, repr(value.rules if kwargs else view), value._is_confluent]

    return reference(
        "RewritingSystem.make_confluent: return value, live rules repr, confluent state",
        {
            "generators": "x,y",
            "relators": ["x**2", "y**3", "(x*y)**2"],
            "kwargs": kwargs,
        },
        refresh,
    )


def test_completion_updates_receiver_aliases_and_live_rule_views(
    stored_sympy_reference,
):
    value, _, _ = system()
    view = value.rules
    before = dict(view)
    result = value.make_confluent()
    expected, rules, confluent = reference_completion(stored_sympy_reference)
    assert result == expected
    assert view is value.rules
    assert dict(view) != before
    assert repr(dict(view)) == rules
    assert value._is_confluent is confluent


def test_truthy_check_argument_is_not_narrowed_to_pyo3_bool_extraction(
    stored_sympy_reference,
):
    value, _, _ = system()
    result = value.make_confluent(check=1)
    expected, rules, _ = reference_completion(stored_sympy_reference, check=1)
    assert result == expected
    assert repr(dict(value.rules)) == rules
