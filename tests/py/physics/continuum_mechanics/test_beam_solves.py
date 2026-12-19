"""Staged native Beam solvers preserve callbacks and partial writes."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_variable_rigidity_deflection_on_entire_span():
    from sympy_bela.sympy.physics.continuum_mechanics.beam import Beam

    x, E, R, M = sympy_bela.symbols("x E R M")
    beam = Beam(4, E, 2 * (4 - x))
    beam.apply_load(20, 4, -1)
    beam.apply_load(R, 0, -1)
    beam.apply_load(M, 0, -2)
    beam.bc_deflection = [(0, 0)]
    beam.bc_slope = [(0, 0)]
    beam.solve_for_reaction_loads(R, M)
    value = beam.deflection()

    # M(x)=20*(4-x) on the open span; M/(EI) is 10/E. The fixed-end
    # conditions give 5*x**2/E, with continuous deflection at both ends.
    expected = 5 * x**2 / E
    span = sympy_bela.Interval.open(0, 4)
    piecewise = sympy_bela.piecewise_fold(value.rewrite(sympy_bela.Piecewise))
    pieces = (
        piecewise.as_expr_set_pairs(domain=span)
        if isinstance(piecewise, sympy_bela.Piecewise)
        else [(piecewise, span)]
    )
    assert sympy_bela.Union(*(domain for _, domain in pieces)) == span
    assert all(sympy_bela.expand(part - expected) == 0 for part, _ in pieces)
    for endpoint in (0, 4):
        assert sympy_bela.expand((value - expected).subs(x, endpoint)) == 0


def empty_solve(root):
    Beam = importlib.import_module(
        root.__name__ + ".physics.continuum_mechanics.beam"
    ).Beam
    beam = Beam(5, 2, 3)
    old = beam.reaction_loads
    try:
        beam.solve_for_reaction_loads()
    except AttributeError as error:
        return (
            type(error).__name__,
            str(error),
            beam.reaction_loads is old,
            str(beam.reaction_loads),
            str(beam.rotation_jumps),
            str(beam.deflection_jumps),
        )
    raise AssertionError("empty int load must fail after installing dictionaries")


def test_empty_solve_installs_dictionaries_before_load_substitution_error():
    assert empty_solve(sympy_bela) == empty_solve(sympy)


def nonlinear_reaction_error(root):
    Beam = importlib.import_module(
        root.__name__ + ".physics.continuum_mechanics.beam"
    ).Beam
    beam = Beam(5, 2, 3)
    reaction = root.Symbol("R")
    beam.apply_load(reaction**2, 0, -1)
    try:
        beam.solve_for_reaction_loads(reaction)
    except ValueError as exc:
        return type(exc).__name__, str(exc), str(beam.reaction_loads)
    raise AssertionError("nonlinear reaction must fail")


def test_nonlinear_reaction_exception_matches_source():
    assert nonlinear_reaction_error(sympy_bela) == nonlinear_reaction_error(sympy)


def solve_state(root, boundary, tuple_bounds):
    Beam = importlib.import_module(
        root.__name__ + ".physics.continuum_mechanics.beam"
    ).Beam
    beam = Beam(5, 2, 3)
    r0, r5 = root.symbols("R0 R5")
    beam.apply_load(r0, 0, -1)
    beam.apply_load(r5, 5, -1)
    beam.apply_load(-3, 2, -1)
    beam.bc_deflection = ((0, 0), (5, 0)) if tuple_bounds else [(0, 0), (5, 0)]
    if boundary:
        beam.bc_shear_force = [(0, -r0)]
        beam.bc_bending_moment = [(0, 0)]
    beam.solve_for_reaction_loads(r0, r5)
    return str(beam.reaction_loads), str(beam.load)


@pytest.mark.parametrize("boundary", [False, True])
@pytest.mark.parametrize("tuple_bounds", [False, True])
def test_reaction_loads(boundary, tuple_bounds):
    assert solve_state(sympy_bela, boundary, tuple_bounds) == solve_state(
        sympy, boundary, tuple_bounds
    )
