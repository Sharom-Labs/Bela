"""Mathematical dense transports must retain their source ring receiver."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("domain", [s.ZZ, s.QQ])
@pytest.mark.parametrize("number", [1, 2, 3])
def test_dense_fixture_results_retain_parent(domain, number):
    ring, _, _ = s.ring("x,y", domain)
    values = getattr(ring, f"fateman_poly_F_{number}")()
    assert all(value.ring is ring for value in values)


@pytest.mark.parametrize("domain", [s.ZZ, s.QQ])
def test_dense_truncation_retains_parent(domain):
    ring, x, y = s.ring("x,y", domain)
    _, z = s.ring("y", domain)
    result = ring.dmp_trunc(x**3*y + 5*x + y**2, z + 1)
    assert result.ring is ring
