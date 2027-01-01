"""A failed operation must not leak a temporary polynomial setting."""

import pytest
from sympy_bela.sympy.polys.polyconfig import query, setup, using


def test_temporary_polyconfig_is_reset_on_exception():
    key = "USE_SIMPLIFY_GCD"
    previous = query(key)
    try:
        setup(key)
        default = query(key)
        with pytest.raises(ValueError, match="failed polynomial operation"):
            with using(USE_SIMPLIFY_GCD=not default):
                assert query(key) is not default
                raise ValueError("failed polynomial operation")
        assert query(key) is default
    finally:
        setup(key, previous)
