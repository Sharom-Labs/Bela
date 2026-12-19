"""Common truth policy and genuine is_zero runtime replacements."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize(
    "level,rep",
    [
        (0, []),
        (0, ()),
        (0, [False]),
        (0, [True, 2]),
        (1, [[]]),
        (1, ((),)),
        (1, [[False]]),
        (1, []),
        (2, [[[]]]),
        (2, [[[1]]]),
    ],
)
def test_shared_boolean_representation_policy(domain, level, rep):
    def observed(library):
        s = import_compat(library)
        cls = importlib.import_module(library + ".polys.polyclasses").DMP
        f = cls.new(rep, getattr(s, domain), level)
        result = bool(f)
        assert type(result) is bool
        return result

    assert observed("sympy_bela") is observed("sympy")
