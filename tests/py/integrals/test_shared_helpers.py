"""manualintegrate and quadrature entry points: SymPy signatures, rule helper
results and Lobatto endpoint types."""

import importlib
import inspect

import pytest
import sympy_bela.sympy as s

manual = importlib.import_module("sympy_bela.sympy.integrals.manualintegrate")


def shape(f):
    return [
        (p.name, p.kind, p.default) for p in inspect.signature(f).parameters.values()
    ]


@pytest.mark.parametrize("module", ["manualintegrate", "quadrature"])
def test_shared_entry_argument_signatures(module):
    ours = importlib.import_module(f"sympy_bela.integrals.{module}")
    reference = importlib.import_module(f"sympy.integrals.{module}")
    names = [
        name
        for name, fn in vars(reference).items()
        if not name.startswith("_")
        and inspect.isfunction(fn)
        and inspect.unwrap(fn).__module__ == reference.__name__
    ]
    shared = [name for name in names if hasattr(ours, name)]
    assert shared
    for name in shared:
        assert shape(getattr(ours, name)) == shape(getattr(reference, name)), name


def test_integral_info_is_structural_and_results_are_fresh():
    x = s.Symbol("x")
    info = manual.IntegralInfo(x**2, x)
    rule = manual.power_rule(info)
    assert isinstance(rule, manual.PowerRule)
    assert rule == manual.power_rule(info)
    assert rule.eval() == x**3 / 3
    rule.exp = s.Integer(3)
    assert manual.power_rule(integral=info).exp == 2
    assert manual.trig_rule(manual.IntegralInfo(s.exp(x), x)) is None


def test_rule_helper_optional_degenerate_and_lobatto_endpoint_types():
    x = s.Symbol("x")
    info = manual.IntegralInfo(1 / s.sqrt(1 - x**2), x)
    assert manual.inverse_trig_rule(info, False) == manual.inverse_trig_rule(
        integral=info, degenerate=False
    )
    quad = importlib.import_module("sympy_bela.sympy.integrals.quadrature")
    nodes, weights = quad.gauss_lobatto(n=3, n_digits=10)
    assert type(nodes[0]) is type(nodes[-1]) is int
    assert nodes[0] == -1 and nodes[-1] == 1
    assert len(nodes) == len(weights) == 3
