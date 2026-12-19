"""Exhaustive interval and general-solution obligations, including adversaries."""

import sys
from pathlib import Path

import sympy_bela.sympy as m

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))

from just.fuzzing._fuzz_result_check import check

x = m.Symbol("x")


def kind(op, args, value):
    return check(m, [("python", op, args, {}, value)])["kind"]


def test_interval_primitive_checks_late_cells_jumps_and_point_values():
    source = m.Piecewise((2 * x, x < 50), (2 * x + 1, True))
    correct = x**2 + m.Piecewise((0, x < 50), (x - 50, True))
    assert kind("integrate", [source, x], correct) == "proven-by-exact-check"
    assert kind("integrate", [source, x], x**2) == "refuted"
    jumped = correct + m.Piecewise((0, x < 50), (1, True))
    assert kind("integrate", [source, x], jumped) == "refuted"
    at_cut = m.Piecewise((0, x < 50), (1, x <= 50), (x - 50, True))
    assert kind("integrate", [source, x], x**2 + at_cut) == "refuted"


def test_interval_roots_include_boundary_but_not_inactive_roots():
    source = m.Piecewise((x - 4, x < 2), (x - 2, x <= 2), (x - 3, True))
    assert (
        kind("solve", [source, x], [m.Integer(2), m.Integer(3)])
        == "proven-by-exact-check"
    )
    assert kind("solve", [source, x], [m.Integer(3)]) == "refuted"


def test_linear_ode_completeness_not_a_single_residual():
    f = m.Function("f")(x)
    a, b = m.symbols("C1 C2")
    eq = f.diff(x, 2) - 6 * x
    assert kind("dsolve", [eq, f], m.Eq(f, x**3 + a + b * x)) == "proven-by-exact-check"
    assert kind("dsolve", [eq, f], m.Eq(f, x**3 + a)) == "unknown"
    assert kind("dsolve", [eq, f], m.Eq(f, x**3 + a + b)) == "unknown"
    eq = f.diff(x) - 2 * f
    assert kind("dsolve", [eq, f], m.Eq(f, a * m.exp(2 * x))) == "proven-by-exact-check"
    assert kind("dsolve", [eq, f], m.Eq(f, m.exp(2 * x))) == "unknown"
