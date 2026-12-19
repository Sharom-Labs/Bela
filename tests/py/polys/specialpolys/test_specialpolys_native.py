"""Shared special polynomial kernels against live SymPy, including failures."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as sr


def outcome(lib, name, n=None, domain=None):
    module = importlib.import_module(f"{lib.__name__}.polys.specialpolys")
    args = [] if n is None else [n]
    if domain is not None:
        args.append(getattr(lib, domain) if domain != "GF5" else lib.GF(5))
    try:
        return "ok", repr(getattr(module, name)(*args))
    except Exception as exc:  # noqa: BLE001 - compare reference errors
        return type(exc).__name__, str(exc)


@pytest.mark.parametrize("name", ["f_polys", "w_polys"])
def test_fixtures(name):
    assert outcome(sr, name) == outcome(sp, name)


@pytest.mark.parametrize("number", [1, 2, 3])
@pytest.mark.parametrize("n", [-2, -1, 0, 1, 2, True, 1.0])
def test_fateman_poly(number, n):
    name = f"fateman_poly_F_{number}"
    assert outcome(sr, name, n) == outcome(sp, name, n)


@pytest.mark.parametrize("number", [1, 2, 3])
@pytest.mark.parametrize("n", [-1, 0, 1, 2, True, 1.0])
@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF5"])
def test_fateman_dense(number, n, domain):
    name = f"dmp_fateman_poly_F_{number}"
    assert outcome(sr, name, n, domain) == outcome(sp, name, n, domain)


def ring_outcome(lib, method, symbols, domain):
    ring, *_ = lib.ring(symbols, getattr(lib, domain))
    try:
        values = getattr(ring, method)()
        assert all(value.ring is ring for value in values)
        return "ok", repr(values)
    except Exception as exc:  # noqa: BLE001 - compare reference errors
        return type(exc).__name__, str(exc)


@pytest.mark.parametrize("number", [1, 2, 3])
@pytest.mark.parametrize("symbols", ["x", "x,y", "x,y,z"])
@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
def test_ring_fateman(number, symbols, domain):
    method = f"fateman_poly_F_{number}"
    assert ring_outcome(sr, method, symbols, domain) == ring_outcome(
        sp, method, symbols, domain
    )


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("f", ["x**3*y + 5*x + y**2", "0", "1"])
@pytest.mark.parametrize("g", ["y + 1", "2*y + 2", "0"])
def test_ring_trunc(domain, f, g):
    def run(lib):
        ring, x, y = lib.ring("x,y", getattr(lib, domain))
        _lower, z = lib.ring("y", getattr(lib, domain))
        ns = {"x": x, "y": y}
        try:
            result = ring.dmp_trunc(eval(f, ns), eval(g, {"y": z}))
            assert result.ring is ring
            return "ok", repr(result)
        except Exception as exc:  # noqa: BLE001 - compare reference errors
            return type(exc).__name__, str(exc)

    assert run(sr) == run(sp)


@pytest.mark.parametrize("name", ["f_polys", "w_polys"])
def test_fixture_templates_do_not_share_mutable_state(name):
    fixtures = importlib.import_module("sympy_bela.sympy.polys.specialpolys")
    first = getattr(fixtures, name)()
    expected = repr(first)
    for value in first:
        value.clear()
        value.ring.caller_marker = object()
    fresh = getattr(fixtures, name)()
    assert repr(fresh) == expected
    assert all(not hasattr(value.ring, "caller_marker") for value in fresh)
