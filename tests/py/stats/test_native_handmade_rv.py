"""Named defaults retain their set class and handmade density structure."""

import importlib
import inspect

import pytest
from compat_imports import import_compat
from relational_display import assert_relational_display


@pytest.mark.parametrize(
    "name,module", [("ContinuousRV", "crv_types"), ("DiscreteRV", "drv_types")]
)
def test_handmade_defaults_and_pspaces(name, module):
    results = []
    for library in ("sympy", "sympy_bela"):
        lib = import_compat(library)
        function = getattr(importlib.import_module(f"{library}.stats.{module}"), name)
        default = inspect.signature(function).parameters["set"].default
        x = lib.Symbol("x")
        rv = function(x, lib.exp(-(x**2)) if name == "ContinuousRV" else 2 ** (-x))
        results.append(
            (
                repr(default),
                type(default).__name__,
                type(rv).__name__,
                str(rv.pspace),
                str(rv.pspace.distribution),
            )
        )
    assert_relational_display(results[1], results[0])


def test_continuous_user_set_protocol_and_check_truth_order():
    def run(library):
        lib = import_compat(library)
        function = importlib.import_module(f"{library}.stats.crv_types").ContinuousRV
        events = []

        class Domain:
            def as_relational(self, symbol):
                events.append("relation")
                return lib.S.true

            def _sympy_(self):
                events.append("sympify")
                return lib.Interval(0, 1)

        class Check:
            def __bool__(self):
                events.append("check")
                return False

        rv = function(lib.Symbol("x"), lib.S.One, Domain(), check=Check())
        return str(rv.pspace), events

    assert run("sympy_bela") == run("sympy")
