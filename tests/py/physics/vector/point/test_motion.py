"""Point motion retains virtual calls and live runtime providers."""

import importlib
import inspect
import warnings

import pytest


@pytest.mark.parametrize("engine", ["sympy", "sympy_bela"])
def test_velocity_search_catches_runtime_value_error_subclasses(engine):
    vector = importlib.import_module(f"{engine}.physics.vector")
    frame, point, neighbor = (
        vector.ReferenceFrame("A"),
        vector.Point("P"),
        vector.Point("Q"),
    )

    class CannotExpress(ValueError):
        pass

    class Edge:
        def express(self, reference):
            raise CannotExpress("unconnected")

    point._pos_dict[neighbor] = Edge()
    neighbor.set_vel(frame, 0)
    with pytest.raises(ValueError, match="Velocity of point P"):
        point.vel(frame)


@pytest.mark.parametrize("engine", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("unbound", [False, True])
def test_velocity_warning_retains_source_method_location(engine, unbound):
    vector = importlib.import_module(f"{engine}.physics.vector")
    frame = vector.ReferenceFrame("A")
    p, q, r = (vector.Point(name) for name in ("P", "Q", "R"))
    p.set_pos(q, frame.x)
    q.set_pos(r, frame.x)
    r.set_pos(p, frame.x)
    q.set_vel(frame, 0)
    r.set_vel(frame, 0)
    with warnings.catch_warnings(record=True) as recorded:
        warnings.simplefilter("always")
        if unbound:
            vector.Point.vel(p, frame)
        else:
            p.vel(frame)
    assert recorded
    module = importlib.import_module(f"{engine}.physics.vector.point")
    assert all(
        warning.filename == inspect.getsourcefile(module) for warning in recorded
    )
