"""Composite unification validates the resulting ring's ground generators."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("base", ["ZZ", "QQ"])
@pytest.mark.parametrize("overlap", [False, True])
@pytest.mark.parametrize("reverse", [False, True])
def test_composite_domain_generator_overlap(base, overlap, reverse):
    def run(M):
        x, y, z = M.symbols("x y z")
        ground = getattr(M, base)
        a = ground.frac_field(x).poly_ring(y)
        b = ground.frac_field(x, z) if overlap else ground.frac_field(z)
        if reverse:
            a, b = b, a
        try:
            return "ok", str(a.unify(b))
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
