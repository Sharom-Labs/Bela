"""Geometry uses the caller's real stdlib stream, including cached gaussians."""

import importlib
import random

import pytest


@pytest.mark.parametrize("kind", ["Line", "Ellipse", "Plane"])
@pytest.mark.parametrize("cached_gaussian", [False, True])
def test_global_stream_matches_sympy(kind, cached_gaussian):
    saved = random.getstate()
    results = []
    try:
        for library in ("sympy", "sympy_bela"):
            g = importlib.import_module(library + ".geometry")
            entity = {
                "Line": lambda g=g: g.Line((0, 0), (2, 1)),
                "Ellipse": lambda g=g: g.Ellipse((0, 0), 2, 1),
                "Plane": lambda g=g: g.Plane((0, 0, 0), normal_vector=(0, 0, 1)),
            }[kind]()
            random.seed(124)
            if cached_gaussian:
                random.gauss(0, 1)
            result = entity.random_point()
            results.append((str(result), random.getstate()))
        assert results[0] == results[1]
    finally:
        random.setstate(saved)
