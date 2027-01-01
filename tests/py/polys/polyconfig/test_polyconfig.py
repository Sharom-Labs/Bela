"""A failed operation must not leak a temporary polynomial setting."""

import pytest
from sympy_bela.sympy.polys.polyconfig import query, setup, using


def test_temporary_polyconfig_is_reset_on_exception():
    key = "USE_SIMPLIFY_GCD"
    previous = query(key)
    try:
        setup(key)
        default = query(key)
        with (
            pytest.raises(ValueError, match="failed polynomial operation"),
            using(USE_SIMPLIFY_GCD=not default),
        ):
            assert query(key) is not default
            raise ValueError("failed polynomial operation")
        assert query(key) is default
    finally:
        setup(key, previous)


def test_nested_polyconfig_restores_an_override_and_removes_a_new_key():
    new_key = "TEST_POLYCONFIG_TEMPORARY"
    with using(USE_SIMPLIFY_GCD="outer"):
        assert query(new_key) is None
        with (
            pytest.raises(ValueError, match="inner operation"),
            using(USE_SIMPLIFY_GCD="inner", TEST_POLYCONFIG_TEMPORARY=True),
        ):
            assert query("USE_SIMPLIFY_GCD") == "inner"
            assert query(new_key) is True
            raise ValueError("inner operation")
        assert query("USE_SIMPLIFY_GCD") == "outer"
        assert query(new_key) is None
