"""The FPS method descriptors keep lazy None behavior and finite receiver classes."""

import importlib
import inspect
from itertools import islice

from sympy_bela.sympy import Symbol, exp, fps
from sympy_bela.sympy.series.formal import FiniteFormalPowerSeries, FormalPowerSeries


def test_lazy_truncation_and_ownership():
    x = Symbol("x")
    f = fps(exp(x), x)
    iterator = f.truncate(None)
    del f
    assert list(islice(iterator, 4)) == [1, x, x**2 / 2, x**3 / 6]


def test_exact_method_signatures():
    for cls in (FormalPowerSeries, FiniteFormalPowerSeries):
        reference = getattr(
            importlib.import_module("sympy.series.formal"), cls.__name__
        )
        names = (
            ("polynomial", "truncate")
            if cls is FiniteFormalPowerSeries
            else (
                "polynomial",
                "truncate",
                "zero_coeff",
                "coeff_bell",
                "product",
                "compose",
                "inverse",
                "integrate",
            )
        )
        for name in names:
            assert inspect.signature(getattr(cls, name)) == inspect.signature(
                getattr(reference, name)
            )
