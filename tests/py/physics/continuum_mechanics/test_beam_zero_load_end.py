"""A distributed load ending at coordinate zero is not an unbounded load."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.physics.continuum_mechanics.beam import Beam


@pytest.mark.parametrize("order", [0, 1, 2, 3])
@pytest.mark.parametrize("start,end", [(10, 0), (-3, 0), (6, 2), (0, 0)])
def test_distributed_load_endpoint_and_removal(order, start, end):
    x, E, I = s.symbols("x E I")
    beam = Beam(10, E, I)
    beam.apply_load(5, start, order, end=end)
    # Taylor's identity for the translated load polynomial gives every end
    # correction coefficient, independent of the ordering of start and end.
    expected = 5 * s.SingularityFunction(x, start, order) - sum(
        5
        * s.binomial(order, i)
        * (end - start) ** (order - i)
        * s.SingularityFunction(x, end, i)
        for i in range(order + 1)
    )
    assert s.expand(beam.load - expected) == 0
    assert beam._original_load == beam.load
    beam.remove_load(5, start, order, end=end)
    assert beam.load == 0
    assert beam._original_load == 0
    assert beam.applied_loads == []


@pytest.mark.parametrize("order", [-1, -2])
def test_zero_endpoint_rejects_point_load_and_moment(order):
    E, I = s.symbols("E I")
    beam = Beam(10, E, I)
    with pytest.raises(ValueError, match="only valid for distributed loads"):
        beam.apply_load(5, 10, order, end=0)


def test_omitted_endpoint_keeps_unbounded_load():
    x, E, I = s.symbols("x E I")
    beam = Beam(10, E, I)
    beam.apply_load(5, 10, 1)
    assert beam.load == 5 * s.SingularityFunction(x, 10, 1)
    beam.remove_load(5, 10, 1)
    assert beam.load == 0
