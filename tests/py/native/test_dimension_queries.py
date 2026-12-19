"""Dimension queries preserve typed exponents and genuine dependency overrides."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def objects(lib):
    m = importlib.import_module(lib.__name__ + ".physics.units.dimensions")
    length = m.Dimension("length", "L")
    time = m.Dimension("time", "T")
    velocity = m.Dimension("velocity")
    system = m.DimensionSystem(
        [length, time], [velocity], {velocity: {length: 1, time: -1}}
    )
    return m, length, time, velocity, system


def test_default_queries():
    m, length, time, velocity, system = objects(sympy_bela)
    assert system.get_dimensional_dependencies(velocity) == {length: 1, time: -1}
    assert system.equivalent_dims(length, length) is True
    assert system.is_dimensionless(m.Dimension(1)) is True
    assert velocity.has_integer_powers(system) is True


def test_dimension_vectors_match_sympy():
    def run(lib):
        _m, _length, _time, velocity, system = objects(lib)
        return [
            str(getattr(system, method)(velocity))
            for method in ["dim_can_vector", "dim_vector", "print_dim_base"]
        ]

    assert run(sympy_bela) == run(sympy)


def test_primitive_and_symbolic_integer_power_provenance():
    def run(lib):
        m, _length, _time, _velocity, system = objects(lib)
        values = system.get_dimensional_dependencies(m.Dimension("unregistered"))
        with pytest.raises(AttributeError, match="is_Integer"):
            m.Dimension("unregistered").has_integer_powers(system)
        return [
            (type(k).__name__, type(v).__name__, str(k), str(v))
            for k, v in values.items()
        ]

    assert run(sympy_bela) == run(sympy)
