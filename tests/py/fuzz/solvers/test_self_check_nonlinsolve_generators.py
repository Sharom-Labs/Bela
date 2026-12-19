"""Arb seed 325: invalid generators must not enter scalar substitution."""

import pytest
import sympy as S
import sympy_bela.sympy as R


def outcome(module, equations, names):
    x, y = module.symbols("x y")
    A = module.Symbol("A", commutative=False)
    symbols = {"x": x, "y": y, "A": A}
    fs = {
        "quadratic": [x**2 + y, x - y],
        "minimal": [x, y],
        "contradiction": [x - 1, x + 1],
        "nonpoly": [module.sin(x), x - 1],
    }[equations]
    try:
        return "ok", module.srepr(
            module.nonlinsolve(fs, tuple(symbols[n] for n in names))
        )
    except Exception as exc:  # noqa: BLE001 - compare public error classes
        return "err", type(exc).__name__


@pytest.mark.parametrize(
    "equations", ["quadratic", "minimal", "contradiction", "nonpoly"]
)
@pytest.mark.parametrize("names", [("x", "A"), ("A", "x")])
def test_noncommutative_generators_are_not_nonpolynomial_equations(equations, names):
    expected = outcome(S, equations, names)
    assert expected == ("err", "GeneratorsError")
    assert outcome(R, equations, names) == expected


@pytest.mark.parametrize(
    "equations", ["quadratic", "minimal", "contradiction", "nonpoly"]
)
def test_commutative_generator_controls(equations):
    assert outcome(R, equations, ("x", "y")) == outcome(S, equations, ("x", "y"))
