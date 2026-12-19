"""Shared Fourier descriptors, lazy truncation and exact public signatures."""

import importlib
import inspect
import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "name",
    [
        "fourier_series",
        "finite_check",
        "fourier_cos_seq",
        "fourier_sin_seq",
        "FourierSeries.truncate",
        "FourierSeries.sigma_approximation",
        "FourierSeries.shift",
        "FourierSeries.shiftx",
        "FourierSeries.scale",
        "FourierSeries.scalex",
        "FiniteFourierSeries.shiftx",
        "FiniteFourierSeries.scale",
        "FiniteFourierSeries.scalex",
    ],
)
def test_signature(name):
    def signature(package):
        obj = importlib.import_module(package + ".series.fourier")
        for component in name.split("."):
            obj = getattr(obj, component)
        return [
            (p.name, p.kind, p.default)
            for p in inspect.signature(obj).parameters.values()
        ]

    assert signature("sympy_bela") == signature("sympy")


def test_lazy_truncate_owns_series():
    def run(lib):
        x = lib.Symbol("x")
        series = lib.fourier_series(x, (x, -lib.pi, lib.pi))
        iterator = series.truncate(None)
        del series
        return [str(t) for t in itertools.islice(iterator, 5)]

    assert run(sympy_bela) == run(sympy)
