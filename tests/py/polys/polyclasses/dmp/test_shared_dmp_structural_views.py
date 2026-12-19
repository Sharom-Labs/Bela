"""Raw coefficient policy of permutations, slices and homogenization."""

import importlib

import pytest
from compat_imports import import_compat

CASES = [
    (0, [True, False, 2, False], "permute", ([0],)),
    (0, (True, False, 2), "permute", ([0],)),
    (1, [[True, False, 2], [], [3, False]], "permute", ([1, 0],)),
    (2, [[[True, False], [2]], [[3]]], "permute", ([1, 2, 0],)),
    (0, [True, False, 2, False], "slice", (0, 4)),
    (0, [True, False, 2, False], "slice", (1, 3)),
    (0, (True, False, 2), "slice", (0, 3)),
    (1, [[True, False, 2], [], [3, False]], "slice", (0, 2, 0)),
    (1, [[True, False, 2], [], [3, False]], "slice", (1, 3, 1)),
    (0, [True, False, 2, False], "homogenize", (0,)),
    (0, [True, False, 2, False], "homogenize", (1,)),
    (1, [[True, False, 2], [], [3, False]], "homogenize", (0,)),
    (1, [[True, False, 2], [], [3, False]], "homogenize", (1,)),
    (1, [[True, False, 2], [], [3, False]], "homogenize", (2,)),
    (1, [[]], "homogenize", (2,)),
]


def freeze(value):
    if type(value) in (list, tuple):
        return type(value).__name__, tuple(freeze(item) for item in value)
    if type(value) in (int, bool):
        return type(value).__name__, str(value)
    return "domain", str(value)


def observed(library, case, domain):
    level, rep, method, args = case
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    f = cls.new(rep, getattr(s, domain), level)
    try:
        g = getattr(f, method)(*args)
    except Exception as error:  # noqa: BLE001 - the exception is the observation
        # SymPy's `dup_slice` cannot pad a tuple representation: the same
        # exception is the contract, and the receiver stays unchanged.
        return type(error).__name__, str(error), freeze(f.to_list())
    return g.lev, str(g.dom), freeze(g.to_list()), freeze(f.to_list())


@pytest.mark.parametrize("domain", ["ZZ", "QQ", "ZZ_I", "QQ_I", "RR", "CC"])
@pytest.mark.parametrize("case", CASES)
def test_structural_coefficient_views(case, domain):
    assert observed("sympy_bela", case, domain) == observed("sympy", case, domain)
