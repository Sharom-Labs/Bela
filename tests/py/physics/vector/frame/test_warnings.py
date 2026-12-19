"""Orientation loop diagnostics retain the source frame."""

import importlib
import inspect
import warnings

import pytest


@pytest.mark.parametrize("engine", ["sympy", "sympy_bela"])
def test_orientation_loop_warning_source(engine):
    module = importlib.import_module(f"{engine}.physics.vector.frame")
    a, b, c = [module.ReferenceFrame(name) for name in "ABC"]
    b.orient_axis(a, a.z, 0)
    c.orient_axis(b, b.z, 0)
    with warnings.catch_warnings(record=True) as recorded:
        warnings.simplefilter("always")
        a.orient_axis(c, c.z, 0)
    assert recorded
    assert all(
        warning.filename == inspect.getsourcefile(module) for warning in recorded
    )
    assert all("Loops" in str(warning.message) for warning in recorded)
