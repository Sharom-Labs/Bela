"""Reindexing retains surviving raw coefficients, but fills holes with K.zero."""

import importlib

import pytest
from compat_imports import import_compat

CASES = [
    (0, [True, False, 0, False, 2, 0, False]),
    (0, [True, False, 2, False]),
    (0, (True, False, 2, False)),
    (0, (True, False, 2)),
    (0, ()),
    (1, [[True, False], [False, False], [2, False], []]),
    (1, [[True, False, False], [], [], [], [2, False, False]]),
    (1, ((True, False), (2,))),
    (2, [[[True, False, 2]], [[False, False, False]], [[3, False, False]]]),
    (2, [[[True]]]),
    (2, [[[True], [False], [2]]]),
    (3, [[[[True, False, 2]]], [[[3]]]]),
    (1, [[]]),
]


def freeze(value):
    if type(value) in (list, tuple):
        return type(value).__name__, tuple(freeze(item) for item in value)
    if type(value) in (int, bool):
        return type(value).__name__, str(value)
    return "domain", str(value)


def observed(library, level, rep, method, domain):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    f = cls.new(rep, getattr(s, domain), level)
    indices, g = getattr(f, method)()
    return freeze(indices), g.lev, str(g.dom), freeze(g.to_list()), freeze(f.to_list())


@pytest.mark.parametrize("domain", ["ZZ", "QQ", "ZZ_I", "QQ_I", "RR", "CC"])
@pytest.mark.parametrize("method", ["deflate", "terms_gcd", "exclude"])
@pytest.mark.parametrize("case", CASES)
def test_reindexed_coefficient_and_zero_kinds(method, case, domain):
    level, rep = case
    assert observed("sympy_bela", level, rep, method, domain) == observed(
        "sympy", level, rep, method, domain
    )
