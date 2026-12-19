"""Public shallow list conversion must not normalize arithmetic storage."""

import importlib

import pytest
from compat_imports import import_compat

CASES = [
    (0, (True, 2)),
    (0, ()),
    (1, ((True, 2), (3,))),
    (1, ([True, 2], [3])),
    (1, [(True, 2), (3,)]),
    (2, (([True, 2],), ([3],))),
]


def freeze(value):
    if type(value) in (list, tuple):
        return type(value).__name__, tuple(freeze(c) for c in value)
    if type(value) is dict:
        return "dict", tuple(sorted((freeze(k), freeze(v)) for k, v in value.items()))
    return type(value).__name__, str(value)


def observed(library, level, rep, method):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    f = cls.new(rep, s.ZZ, level)
    return freeze(getattr(f, method)())


@pytest.mark.parametrize("case", CASES)
@pytest.mark.parametrize("method", ["to_list", "to_tuple", "LC", "TC", "to_dict"])
def test_trusted_container_views(case, method):
    level, rep = case
    assert observed("sympy_bela", level, rep, method) == observed(
        "sympy", level, rep, method
    )


@pytest.mark.parametrize("rep", [(True, 2), ()])
@pytest.mark.parametrize("method", ["all_coeffs", "all_terms", "all_monoms"])
def test_univariate_tuple_dense_views(rep, method):
    assert observed("sympy_bela", 0, rep, method) == observed("sympy", 0, rep, method)
