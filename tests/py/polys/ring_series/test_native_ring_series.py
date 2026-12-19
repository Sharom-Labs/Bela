"""Shared ordinary/Puiseux series retain their parents and coefficient domains."""

import importlib
import inspect

import pytest
from sympy_bela.sympy import QQ, ZZ
from sympy_bela.sympy.polys.puiseux import PuiseuxPoly, puiseux_ring
from sympy_bela.sympy.polys.ring_series import (
    rs_cos_sin,
    rs_diff,
    rs_fun,
    rs_integrate,
    rs_square,
)
from sympy_bela.sympy.polys.rings import ring


def test_shared_series_signatures():
    assert str(inspect.signature(rs_square)) == "(p1, x, prec)"
    assert str(inspect.signature(rs_fun)) == "(p, f, *args)"


def test_puiseux_results_keep_parent_and_coefficients():
    r, x = puiseux_ring("x", QQ)
    p = r.from_dict({(QQ(1, 2),): QQ(2), (1,): QQ(3)})
    results = [p.diff(x), rs_diff(p, x), rs_integrate(p, x), rs_square(p, x, 3)]
    results += list(rs_cos_sin(p, x, 3))
    for result in results:
        assert result.ring is r
        assert isinstance(result, PuiseuxPoly)
        assert all(type(c) is type(QQ.one) for _, c in result.terms())
    assert p.diff(x).to_dict() == {(QQ(-1, 2),): QQ.one, (QQ(0),): QQ(3)}
    assert list(p.iterterms()) == p.terms()
    assert list(p.itermonoms()) == p.monoms()


def test_puiseux_integer_coefficient_derivative():
    r, x = puiseux_ring("x", ZZ)
    p = r.from_dict({(QQ(1, 2),): ZZ(2)})
    assert p.diff(x) == x ** QQ(-1, 2)


def test_integral_does_not_silently_discard_integer_terms():
    _, x = ring("x", ZZ)
    from sympy_bela.sympy.polys.polyerrors import CoercionFailed

    with pytest.raises(CoercionFailed):
        rs_integrate(x**3, x)


def test_invalid_variable_does_not_index_out_of_bounds():
    _, x, y = puiseux_ring("x,y", QQ)
    with pytest.raises(ValueError, match="tuple.index"):
        rs_diff(x, x + y)


@pytest.mark.parametrize("puiseux", [False, True])
@pytest.mark.parametrize(
    "name",
    ["rs_sin", "rs_trunc", "rs_square", "rs_mul", "rs_fun", "rs_diff", "rs_integrate"],
)
def test_borrowed_codec_matches_keyword_binder_and_c(puiseux, name):
    from sympy_bela.sympy.polys import ring_series as rs

    if puiseux:
        r, x = puiseux_ring("x", QQ)
        p = r.from_dict({(QQ(1, 2),): QQ(2), (1,): QQ(3)})
    else:
        _, x = ring("x", QQ)
        p = x + x**2
    args = [p, x]
    kw = {"p1" if name in ("rs_trunc", "rs_square", "rs_mul") else "p": p, "x": x}
    if name == "rs_mul":
        args.insert(1, p)
        kw["p2"] = p
    if name == "rs_fun":
        args.insert(1, rs.rs_sin)
        # Its trailing arguments are positional-only through *args. Use
        # rational precision to take the non-codec shared binder instead.
        assert str(rs.rs_fun(p, rs.rs_sin, x, 4)) == str(
            rs.rs_fun(p, rs.rs_sin, x, QQ(4))
        )
        return
    if name not in ("rs_diff", "rs_integrate"):
        args.append(4)
        kw["prec"] = 4
    operation = getattr(rs, name)
    assert str(operation(*args)) == str(operation(**kw))


@pytest.mark.parametrize("operation", ["pow_xin", "mul_xin"])
@pytest.mark.parametrize("puiseux", [False, True])
@pytest.mark.parametrize("source", ["1", "x+x**2"])
@pytest.mark.parametrize("index", [2, 99])
def test_nonzero_series_index_out_of_bounds(operation, puiseux, source, index):
    parent, x, _y = (puiseux_ring if puiseux else ring)("x,y", QQ)
    polynomial = parent.one if source == "1" else x + x**2
    function = getattr(importlib.import_module("sympy_bela.sympy.polys.ring_series"), operation)
    with pytest.raises(IndexError, match="^list index out of range$"):
        function(polynomial, index, -2)


@pytest.mark.parametrize("operation", ["pow_xin", "mul_xin"])
def test_zero_has_no_index_access(operation):
    parent, *_ = ring("x,y", QQ)
    function = getattr(importlib.import_module("sympy_bela.sympy.polys.ring_series"), operation)
    assert function(parent.zero, 99, -2) == parent.zero
