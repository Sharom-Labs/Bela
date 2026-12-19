"""SymbolicSystem keeps the caller's output equations, bodies, loads and
algebraic constraints."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("form", [1, 2, 3])
def test_symbolic_system_references(form):
    def run(M):
        mech = importlib.import_module(M.__name__ + ".physics.mechanics")
        q, u = mech.dynamicsymbols("q u")
        rhs = M.Matrix([u])
        mass = M.eye(1)
        kd = M.Matrix([u])
        outputs = {q: u}
        alg = [0]
        bodies = ()
        loads = ()
        options = {
            "output_eqns": outputs,
            "alg_con": alg,
            "bodies": bodies,
            "loads": loads,
        }
        if form > 1:
            options["mass_matrix"] = mass
        if form == 3:
            options["coordinate_derivatives"] = kd
        s = mech.SymbolicSystem([q], rhs, **options)
        a = mech.SymbolicSystem([q], rhs)
        b = mech.SymbolicSystem([q], rhs)
        return (
            s.output_eqns is outputs,
            s.bodies is bodies,
            s.loads is loads,
            s.alg_con is alg,
            a.output_eqns is b.output_eqns,
        )

    assert run(sympy_bela) == run(sympy)
