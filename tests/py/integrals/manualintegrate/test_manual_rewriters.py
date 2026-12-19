"""manualintegrate rewriters (rewriter, trig_rewriter, rewrites_rule): RewriteRule
results and substeps vs SymPy."""

# ruff: noqa: B023 -- differential callbacks finish in their loop iteration.

import importlib
import inspect

import pytest
from compat_imports import import_compat


def owner(root):
    return importlib.import_module(root + ".integrals.manualintegrate")


def test_rewriter_rule_and_substep():
    observations = []
    for root in ("sympy_bela", "sympy"):
        lib = import_compat(root)
        module = owner(root)
        x = lib.Symbol("x")
        result = module.rewriter(lambda *args: True, lambda *args: x + 1)((x**2, x))
        observations.append(
            (
                type(result).__name__,
                str(result.integrand),
                str(result.rewritten),
                str(result.eval()),
            )
        )
    assert observations[0] == observations[1]


@pytest.mark.parametrize("changed", [False, True])
def test_trig_rewriter_rule_and_substep(changed):
    observations = []
    for root in ("sympy_bela", "sympy"):
        lib = import_compat(root)
        module = owner(root)
        x = lib.Symbol("x")
        integrand = x**2
        rewritten = x + 1 if changed else integrand
        result = module.trig_rewriter(lambda *args: rewritten)(
            (1, 2, 3, 4, integrand, x)
        )
        if changed:
            observations.append(
                (
                    type(result).__name__,
                    str(result.integrand),
                    str(result.rewritten),
                    str(result.eval()),
                )
            )
        else:
            observations.append(result)
    assert observations[0] == observations[1]


def outcome(fn, *args, **kwargs):
    try:
        value = fn(*args, **kwargs)
        return None if value is None else repr(value)
    except Exception as error:  # noqa: BLE001 -- differential public errors
        return type(error).__name__, str(error)


def test_rewrites_rule_signature():
    actual = owner("sympy_bela").rewrites_rule
    assert str(inspect.signature(actual)) == str(
        inspect.signature(owner("sympy").rewrites_rule)
    )


@pytest.mark.parametrize(
    "integrand",
    ["1/cos(x)", "sec(x)", "cos(x)", "sin(x)", "2/cos(x)", "1", "1/cos(2*x)"],
)
@pytest.mark.parametrize("wild", [False, True])
def test_rewrites_rule_results(integrand, wild):
    def run(lib):
        root = import_compat(lib)
        symbol = root.Wild("w") if wild else root.Symbol("x")
        pair = (root.sympify(integrand), symbol)
        return outcome(owner(lib).rewrites_rule, pair)

    assert run("sympy_bela") == run("sympy")
