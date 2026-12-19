"""The six deferred master domain parameters are not 1.14 API requirements."""

import inspect

import pytest
from sympy.polys import densebasic as reference
from sympy_bela.sympy.polys import densebasic as native


@pytest.mark.parametrize(
    "name",
    [
        "dup_reverse",
        "dmp_ground",
        "dmp_grounds",
        "dup_strip",
        "dmp_strip",
        "dmp_zero",
    ],
)
def test_densebasic_signatures_match_current_114_target(name):
    assert inspect.signature(getattr(native, name)) == inspect.signature(
        getattr(reference, name)
    )
