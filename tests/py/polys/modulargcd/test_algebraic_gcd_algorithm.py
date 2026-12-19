"""Adaptive algebraic gcd keeps the PRS normalization and both cofactors."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("degree", [2, 4, 8, 12])
@pytest.mark.parametrize("power", [3, 8])
def test_adaptive_algebraic_gcd_matches_source(degree, power):
    outputs = []
    for lib in (sympy, sympy_bela):
        from importlib import import_module

        ring = import_module(f"{lib.__name__}.polys.rings").ring
        k = lib.QQ.algebraic_field(2 ** lib.Rational(1, degree))
        r, x = ring("x", k)
        a = k.unit
        h = x * x + x.mul_ground(a) + 1
        u = 3 * (x**power + x.mul_ground(a) + 3)
        v = 5 * (x ** (power - 1) + x.mul_ground(a + k.one) + 2)
        f, g = h * u, h * v
        assert f.gcd(g) == h
        results = []
        for operation in (r.dup_inner_gcd, r.dmp_inner_gcd):
            result = operation(f, g)
            assert result == (h, u, v)
            assert result[0] * result[1] == f
            assert result[0] * result[2] == g
            results.append(str(result))
        outputs.append(results)
    assert outputs[0] == outputs[1]
