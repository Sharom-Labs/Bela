"""List series keep options and data when using the shared native initializer."""

import importlib

import numpy as np
import pytest


@pytest.mark.parametrize(
    "options",
    [
        {},
        {
            "steps": "pre",
            "point": True,
            "fill": False,
            "show_in_legend": False,
            "rendering_kw": {"linewidth": 2},
            "xscale": "log",
            "line_color": "red",
            "n": 17,
        },
        {"tx": lambda x: 2 * x, "ty": lambda y: y + 1, "exclude": [2, 1]},
    ],
)
def test_list_series_options_match_sympy(options):
    def run(module):
        cls = importlib.import_module(module + ".plotting.series").List2DSeries
        s = cls(np.array([1.0, 2.0, 3.0]), [4, 5, 6], label="points", **options)
        return (
            [np.asarray(a).tolist() for a in s.get_data()],
            s.n,
            s.scales,
            s.steps,
            s.is_point,
            s.is_filled,
            s.show_in_legend,
            s.rendering_kw,
            s.line_color,
            s.exclude,
            s.get_label(),
        )

    assert run("sympy_bela.sympy") == run("sympy")


@pytest.mark.parametrize("interactive", [False, True])
def test_list_series_object_arrays_still_check_symbols(interactive):
    def run(module):
        lib = importlib.import_module(module)
        cls = importlib.import_module(module + ".plotting.series").List2DSeries
        x = lib.Symbol("x")
        options = {"params": {x: 3}} if interactive else {}
        try:
            s = cls(np.array([x, 2 * x], dtype=object), np.array([1, 2]), **options)
        except ValueError as error:
            return type(error).__name__, str(error)
        return [np.asarray(a).tolist() for a in s.get_data()], type(s.list_x).__name__

    assert run("sympy_bela.sympy") == run("sympy")
