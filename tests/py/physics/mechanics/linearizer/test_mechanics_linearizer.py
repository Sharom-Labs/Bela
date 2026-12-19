"""Direct linearizer descriptor/constraint blocks, independent of Kane's port."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


@pytest.mark.parametrize(
    "model",
    [
        "unconstrained",
        "constrained",
        "q_only",
        "u_only",
        pytest.param(
            "empty",
            marks=pytest.mark.xfail(
                strict=True,
                reason="Empty source Linearizer builds deprecated Matrix([[None, None]]); non-Expr matrix storage is not ported.",
            ),
        ),
    ],
)
@pytest.mark.parametrize("explicit", [False, True])
@pytest.mark.parametrize("op_kind", ["none", "dict", "list"])
def test_direct_linearizer(model, explicit, op_kind):
    def run(M):
        mech = importlib.import_module(M.__name__ + ".physics.mechanics")
        q1, q2, u1, u2, f = mech.dynamicsymbols("q1 q2 u1 u2 f")
        t = mech.dynamicsymbols._t
        m, k = M.symbols("m k", positive=True)
        if model == "unconstrained":
            data = (
                [q1.diff(t), q2.diff(t)],
                [-u1, -u2],
                [m * u1.diff(t), m * u2.diff(t)],
                [k * q1 - f, k * q2],
                [0, 0],
                [],
                [],
                [],
                [q1, q2],
                [u1, u2],
            )
            parts = {"q_i": [q1, q2], "u_i": [u1, u2], "r": [f]}
        elif model == "constrained":
            data = (
                [q1.diff(t), q2.diff(t)],
                [-u1, -u2],
                [m * u1.diff(t) + 2 * q1 * m * u2.diff(t)],
                [k * q1 + 2 * k * q1 * q2 - f],
                [0],
                [q2 - q1**2],
                [u2 - 2 * q1 * u1],
                [u2.diff(t) - 2 * u1**2 - 2 * q1 * u1.diff(t)],
                [q1, q2],
                [u1, u2],
            )
            parts = {"q_i": [q1], "q_d": [q2], "u_i": [u1], "u_d": [u2], "r": [f]}
        elif model == "q_only":
            data = ([q1.diff(t)], [q1], [], [], [], [], [], [], [q1], [])
            parts = {"q_i": [q1]}
        elif model == "u_only":
            data = ([], [], [m * u1.diff(t)], [k * u1], [0], [], [], [], [], [u1])
            parts = {"u_i": [u1]}
        else:
            data = ([],) * 10
            parts = {}
        lin = mech.Linearizer(*data, **parts)
        op = (
            {q1: 0, q2: 0, u1: 0, u2: 0}
            if op_kind == "dict"
            else [{q1: 0, q2: 0}, {u1: 0, u2: 0}]
            if op_kind == "list"
            else None
        )
        try:
            result = lin.linearize(op_point=op, A_and_B=explicit, simplify=True)
        except (
            TypeError,
            ValueError,
            AttributeError,
            NameError,
            NotImplementedError,
        ) as error:
            return type(error).__name__, str(error).replace("sympy_bela.", "sympy.")

        def snap(value):
            return M.srepr(value), str(value)

        return tuple(snap(v) for v in result), snap(lin.perm_mat)

    assert run(sympy_bela) == run(sympy)


def test_custom_linear_solver():
    def run(M):
        mech = importlib.import_module(M.__name__ + ".physics.mechanics")
        q, u = mech.dynamicsymbols("q u")
        t = mech.dynamicsymbols._t

        def solve(A, b):
            return A.LUsolve(b)

        lin = mech.Linearizer(
            [q.diff(t)],
            [-u],
            [u.diff(t)],
            [q],
            [0],
            [],
            [],
            [],
            [q],
            [u],
            q_i=[q],
            u_i=[u],
            linear_solver=solve,
        )
        out = lin.linearize(A_and_B=True)
        return [M.srepr(v) for v in out], lin.linear_solver is solve

    assert run(sympy_bela) == run(sympy)


def oscillator(lib):
    root = import_compat(lib)
    mechanics = importlib.import_module(f"{lib}.physics.mechanics")
    module = importlib.import_module(f"{lib}.physics.mechanics.linearize")
    q, u, r = mechanics.dynamicsymbols("q u r")
    t = mechanics.dynamicsymbols._t
    mass, stiffness = root.symbols("mass stiffness", nonzero=True)
    M = root.Matrix
    linearizer = module.Linearizer(
        M([q.diff(t)]),
        M([-u]),
        M([mass * u.diff(t)]),
        M([stiffness * q - r]),
        M([0]),
        M(),
        M(),
        M(),
        M([q]),
        M([u]),
        q_i=M([q]),
        u_i=M([u]),
        r=M([r]),
    )
    return root, linearizer, mass, stiffness


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("explicit", [False, True])
@pytest.mark.parametrize("simplify", [False, True])
def test_oscillator_answers(lib, explicit, simplify):
    root, linearizer, mass, stiffness = oscillator(lib)
    actual = linearizer.linearize(A_and_B=explicit, simplify=simplify)
    M = root.Matrix
    expected = (
        (M([[0, 1], [-stiffness / mass, 0]]), M([0, 1 / mass]))
        if explicit
        else (M([[1, 0], [0, mass]]), M([[0, 1], [-stiffness, 0]]), M([0, 1]))
    )
    assert actual == expected


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("point_kind", ["dict", "iterable", "ignored"])
def test_oscillator_operating_points(lib, point_kind):
    root, lin, mass, stiffness = oscillator(lib)
    if point_kind == "dict":
        point = {mass: 2, stiffness: 3}
    elif point_kind == "iterable":
        point = [{mass: 2}, {stiffness: 3}]
    else:
        point = 19
    actual = lin.linearize(point, A_and_B=True)
    if point_kind != "ignored":
        assert actual == (
            root.Matrix([[0, 1], [-root.Rational(3, 2), 0]]),
            root.Matrix([0, root.Rational(1, 2)]),
        )


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_constrained_oscillator_with_multiplier(lib):
    root = import_compat(lib)
    mechanics = importlib.import_module(f"{lib}.physics.mechanics")
    module = importlib.import_module(f"{lib}.physics.mechanics.linearize")
    q1, q2, u1, u2, forcing, lam = mechanics.dynamicsymbols("q1 q2 u1 u2 forcing lam")
    t = mechanics.dynamicsymbols._t
    M = root.Matrix
    mass, stiffness = root.symbols("mass stiffness", nonzero=True)
    lin = module.Linearizer(
        M([q1.diff(t), q2.diff(t)]),
        -M([u1, u2]),
        M([mass * u1.diff(t), mass * u2.diff(t)]),
        M([stiffness * q1 - forcing, 0]),
        M([0, -lam]),
        M([q2]),
        M([u2]),
        M([u2.diff(t)]),
        M([q1, q2]),
        M([u1, u2]),
        q_i=M([q1]),
        q_d=M([q2]),
        u_i=M([u1]),
        u_d=M([u2]),
        r=M([forcing]),
        lams=M([lam]),
    )
    implicit = lin.linearize()
    assert [value.shape for value in implicit] == [(5, 5), (5, 2), (5, 1)]
    assert lin.linearize(A_and_B=True) == (
        M([[0, 1], [-stiffness / mass, 0]]),
        M([0, 1 / mass]),
    )
