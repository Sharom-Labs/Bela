"""Compound arguments remain bound across successive partial derivatives."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("reverse", [False, True])
def test_mixed_partial_binds_both_compound_arguments(reverse):
    x, z = s.symbols("x z", positive=True)
    h = s.Function("h")
    order = (x, z) if reverse else (z, x)
    result = s.diff(h(s.sqrt(z), s.sqrt(x)), *order)
    assert result.free_symbols == {x, z}
    (sub,) = result.atoms(s.Subs)
    assert len(sub.variables) == 2
    assert dict(zip(sub.variables, sub.point, strict=True)) == dict(
        zip(sub.expr.expr.args, (s.sqrt(z), s.sqrt(x)), strict=True)
    )
    assert set(sub.expr.variable_count) == {(v, 1) for v in sub.variables}
    assert result == sub / (4 * s.sqrt(x) * s.sqrt(z))


@pytest.mark.parametrize("shift_x,shift_z", [(0, 0), (1, 2)])
@pytest.mark.parametrize("reverse", [False, True])
def test_mixed_partial_keeps_both_argument_bindings(shift_x, shift_z, reverse):
    x, z, u, v = s.symbols("x z u v", positive=True)
    h = s.Function("h")
    U, V = s.sqrt(z + shift_z), s.sqrt(x + shift_x)
    f = h(U, V)
    variables = (x, z) if reverse else (z, x)
    d = s.diff(f, *variables)
    assert d.free_symbols == {x, z}
    F = s.Lambda((u, v), u**3 * v**5 + s.sin(u * v))
    got = d.subs(h, F).doit()
    expected = (15 * U**2 * V**4 + s.cos(U * V) - U * V * s.sin(U * V)) / (4 * U * V)
    assert s.simplify(got - expected) == 0
