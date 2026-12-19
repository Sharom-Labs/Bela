"""Owned dense values retain domains/levels and compose through both adapters."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    "level, representation", [(0, [1, 2]), (0, []), (0, [0, 1]), (1, [[1, 2], [3]])]
)
def test_trusted_constructor_preserves_representation_and_reconstruction(
    library, level, representation
):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    f = cls.new(representation, s.ZZ, level)
    assert f.lev == level
    assert f.dom == s.ZZ
    assert f.to_list() == representation
    rebuilt = cls.new(f.to_list(), f.dom, f.lev)
    assert rebuilt == f


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_unchanged_conversion_preserves_original_identity(library):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    polynomial = cls.new([1, 2], s.ZZ, 0)
    assert polynomial.convert(s.ZZ) is polynomial


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_trusted_coefficients_keep_types_and_compose(library):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    f = cls.new([1, True, 2], s.QQ, 0)
    assert [type(c) for c in f.to_list()] == [int, bool, int]
    assert [type(c) for c in f.all_coeffs()] == [int, bool, int]
    assert type(f.LC()) is int
    assert type(f.TC()) is int
    assert type(f.to_dict()[(1,)]) is bool
    assert f.to_tuple() == (1, True, 2)
    assert f.neg().to_list() == [-1, -1, -2]
    assert all(type(c) is int for c in f.neg().to_list())
    assert type(f.l1_norm()) is int
    assert type(f.max_norm()) is int
    assert type(f.l2_norm_squared()) is type(s.QQ(0))
    ground = f.ground_new(coeff=2)
    assert type(ground.to_list()[0]) is int
    assert ground.add(f).to_list() == [1, True, 4]
    assert ground.convert(s.ZZ).to_list() == [2]


def test_zero_subtraction_keeps_existing_correct_native_policy():
    import sympy_bela.sympy as s
    from sympy_bela.sympy.polys.polyclasses import DMP

    f = DMP.new([1, 2], s.ZZ, 0)
    assert f.sub_ground(0).to_list() == [1, 2]


def test_composed_arithmetic_and_domain_conversion():
    import sympy_bela.sympy as s
    from sympy_bela.sympy.polys.polyclasses import DMP

    def call(name, *args):
        if name == "new":
            return DMP.new(*args[1:])
        return getattr(args[0], name)(*args[1:])

    first = call("new", DMP, [1, 2], s.ZZ, 0)
    second = call("new", DMP, [2, 1], s.ZZ, 0)
    result = call("mul", call("add", first, second), first)
    del first, second
    assert result.to_list() == [3, 9, 6]
    rational = call("convert", result, s.QQ)
    assert rational.dom == s.QQ and rational.lev == 0
    assert rational.to_list() == [s.QQ(3), s.QQ(9), s.QQ(6)]
    assert call("neg", rational).to_list() == [-s.QQ(3), -s.QQ(9), -s.QQ(6)]
