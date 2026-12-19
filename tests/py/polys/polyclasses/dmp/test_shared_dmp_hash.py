"""Equal DMPs hash equal, across domains and levels."""

import importlib

import pytest
from compat_imports import import_compat


def domain(s, name):
    return s.GF(5) if name == "GF5" else getattr(s, name)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("name", ["ZZ", "QQ", "RR", "CC", "ZZ_I", "QQ_I", "GF5"])
@pytest.mark.parametrize(
    "level,rep", [(0, [True, 2]), (0, ()), (1, ((True, 2), (3,))), (2, [[[1]], [[2]]])]
)
def test_equal_dmps_hash_equal(library, name, level, rep):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    f = cls.new(rep, domain(s, name), level)
    assert hash(f) == hash(cls.new(f.to_list(), f.dom, f.lev))
