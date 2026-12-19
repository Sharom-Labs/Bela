"""Angular momentum (``physics.quantum.spin``) and ``represent`` match
SymPy: operators, states, rotations, Wigner D-functions, representations,
rewriting between bases and ``qapply``, with their printed forms."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


def _s(m):
    return importlib.import_module(m.__name__ + ".physics.quantum.spin")


def _q(m):
    return importlib.import_module(m.__name__ + ".physics.quantum")


def _forms(m, e):
    return (
        type(e).__name__,
        str(e),
        m.srepr(e),
        m.latex(e),
        m.pretty(e, use_unicode=False),
        m.pretty(e, use_unicode=True),
    )


CASES = {
    "ops": lambda m, s, q, x: s.Jx + 2 * s.Jy * s.Jz + s.Jplus * s.Jminus + s.J2,
    "ket": lambda m, s, q, x: s.JzKet(1, -1) + s.JxBra(x, m.S.Half),
    "rotation": lambda m, s, q, x: s.Rotation(x, 2, 3),
    "rotation_inverse": lambda m, s, q, x: s.Rotation(x, 2, 3).inverse(),
    "wigner_d": lambda m, s, q, x: (
        s.WignerD(1, 1, 0, x, 2, 3) + s.Rotation.d(2, 1, 0, x)
    ),
    "wigner_d_eval": lambda m, s, q, x: s.Rotation.D(1, 1, 0, m.pi, m.pi / 2, 0).doit(),
    "wigner_d_beta": lambda m, s, q, x: s.Rotation.d(1, 1, 1, x).doit(),
    "commutator": lambda m, s, q, x: (
        q.Commutator(s.Jz, s.Jplus).doit() + q.Commutator(s.Jplus, s.Jminus).doit()
    ),
    "commutator_i": lambda m, s, q, x: q.Commutator(s.Jy, s.Jx).doit(),
    "coupled_ket": lambda m, s, q, x: (
        s.JzKetCoupled(1, 1, (1, 1, 1), ((1, 3, 1), (1, 2, 1)))
        + s.JxBraCoupled(x, 0, (x, 2))
    ),
    "coupled_space": lambda m, s, q, x: (
        s.JzKetCoupled(1, 0, (m.S.Half, m.S.Half)).hilbert_space
    ),
    "coupled_attrs": lambda m, s, q, x: str(
        [
            (k.jn, k.coupling, k.coupled_jn, k.coupled_n)
            for k in [
                s.JzKetCoupled(2, 1, (1, 1, 1, 1), ((1, 3, 2), (2, 4, 1), (1, 2, 2)))
            ]
        ]
    ),
    "represent_coupled": lambda m, s, q, x: (
        q.represent(s.JyKetCoupled(1, 1, (m.S.Half, m.S.Half)), basis=s.Jx),
        q.represent(s.JzKetCoupled(m.S(3) / 2, m.S.Half, (1, m.S.Half))),
    ),
    "rewrite_coupled": lambda m, s, q, x: (
        s.JzKetCoupled(1, 1, (m.S.Half, m.S.Half)).rewrite("Jx")
        + s.JxBraCoupled(1, 0, (1, 1)).rewrite("Jy")
    ),
    "rewrite_coupled_uncouple": lambda m, s, q, x: s.JzKetCoupled(
        1, 1, (m.S.Half, m.S.Half)
    ).rewrite("Jx", coupled=False),
    "rewrite_coupled_symbolic": lambda m, s, q, x: str(
        s.JzKetCoupled(x, 1, (1, 2)).rewrite("Jy")
    ),
    "qapply_coupled": lambda m, s, q, x: q.qapply(
        (s.Jx + s.Jplus + s.J2) * s.JzKetCoupled(1, 0, (1, 1))
        + s.Jz * s.JxKetCoupled(1, 1, (m.S.Half, m.S.Half))
        + s.Rotation(0, m.pi / 2, 0) * s.JzKetCoupled(1, 1, (1, 1))
    ),
    "couple": lambda m, s, q, x: s.couple(
        q.TensorProduct(s.JzKet(1, 1), s.JzKet(1, 1), s.JzKet(1, 0)), ((1, 3), (1, 2))
    ),
    "couple_symbolic": lambda m, s, q, x: s.couple(
        q.TensorProduct(
            *[s.JzKet(m.Symbol(f"j{i}"), m.Symbol(f"m{i}")) for i in (1, 2, 3)]
        )
    ),
    "uncouple": lambda m, s, q, x: (
        s.uncouple(s.JzKetCoupled(1, 1, (1, 1, 1), ((1, 3, 1), (1, 2, 1))))
        + s.uncouple(s.JxBra(1, 0), (m.S.Half, m.S.Half))
    ),
    "uncouple_symbolic": lambda m, s, q, x: s.uncouple(
        s.JzKetCoupled(x, 1, (1, 2, 3), ((1, 3, 2), (1, 2, x)))
    ),
    "latex_constants": lambda m, s, q, x: (
        m.latex(m.I * q.hbar),
        m.latex(q.Ket(m.pi)),
        m.latex(m.E * m.pi * q.Operator("A") + m.oo * q.Bra(m.EulerGamma)),
    ),
    "qapply_jz": lambda m, s, q, x: q.qapply(s.Jx * s.JzKet(1, 0)),
    "qapply_jx_on_jz": lambda m, s, q, x: q.qapply(s.Jz * s.JxKet(1, 1)),
    "qapply_rotation": lambda m, s, q, x: q.qapply(
        s.Rotation(0, m.pi / 2, 0) * s.JzKet(1, 1)
    ),
    "qapply_rotation_symbolic": lambda m, s, q, x: str(
        q.qapply(s.Rotation(1, 2, 3) * s.JzKet(x, 0), dummy=False)
    ),
    "rewrite": lambda m, s, q, x: (
        s.JxKet(1, 1).rewrite("Jz") + s.JyBra(1, 0).rewrite("Jx")
    ),
    "rewrite_symbolic": lambda m, s, q, x: str(s.JzKet(x, 1).rewrite("Jx")),
    "inner": lambda m, s, q, x: (s.JzBra(1, 1) * s.JxKet(1, 0)).doit(),
    "represent_op": lambda m, s, q, x: q.represent(s.Jplus, j=1),
    "represent_jy": lambda m, s, q, x: str(q.represent(s.Jy, j=1)),
    "represent_state": lambda m, s, q, x: q.represent(s.JyBra(1, 1), basis=s.Jx),
    "represent_tp": lambda m, s, q, x: q.represent(
        q.TensorProduct(s.JzKet(m.S.Half, m.S.Half), s.JzKet(m.S.Half, -m.S.Half))
    ),
    "represent_rotation": lambda m, s, q, x: q.represent(
        s.Rotation(0, x, 0), doit=True
    ),
}


@pytest.mark.parametrize("case", sorted(CASES))
def test_spin_matches_sympy(case):
    def run(m):
        e = CASES[case](m, _s(m), _q(m), m.Symbol("x"))
        return e if isinstance(e, str) else _forms(m, e)

    assert run(sympy_bela) == run(sympy)


def test_spin_errors():
    def run(m):
        s = _s(m)
        out = []
        for f in (
            lambda: s.JzKet(m.Rational(2, 3), 0),
            lambda: s.JzKet(1, 2),
            lambda: s.JzKet(1, m.S.Half),
            lambda: s.JzKet(-1, 0),
            lambda: s.Rotation(1, 2),
            lambda: s.JzKetCoupled(1, 1, 1),
            lambda: s.JzKetCoupled(1, 1, (1,), 1),
            lambda: s.JzKetCoupled(1, 1, (1, 1), (1,)),
            lambda: s.JzKetCoupled(1, 1, (1, 1, 1), (1, 2, 1), (1, 3, 1)),
            lambda: s.JzKetCoupled(1, 1, (1,), ((1, 2, 1),)),
            lambda: s.JzKetCoupled(1, 1, (1, 1), ((1, 2),)),
            lambda: s.JzKetCoupled(1, 1, (m.Rational(1, 3), m.Rational(2, 3))),
            lambda: s.JzKetCoupled(1, 1, (1, 1), ((m.S.Half, 1, 2),)),
            lambda: s.JzKetCoupled(1, 1, (1, 1), ((0, 2, 1),)),
            lambda: s.JzKetCoupled(1, 1, (1, 1, 1), ((1, 2, m.S(1) / 3), (1, 3, 1))),
            lambda: s.JzKetCoupled(1, 1, (1, 5)),
            lambda: s.JzKetCoupled(5, 1, (1, 1)),
            lambda: s.JzKetCoupled(m.S(3) / 2, m.S.Half, (m.S(5) / 2, 1)),
            lambda: s.JzKetCoupled(1, 1, (1, 1), ((1, 2, 2),)),
            lambda: s.uncouple(s.JzKet(1, 0)),
            lambda: s.couple(
                s.JzKet(1, 0) * 0 + _q(m).TensorProduct(s.JzKet(1, 0), s.JxKet(1, 0))
            ),
        ):
            try:
                f()
                out.append(None)
            except (TypeError, ValueError) as e:
                out.append((type(e).__name__, str(e)))
        return out

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_rotation_matrix_element(lib):
    root = import_compat(lib)
    module = importlib.import_module(f"{lib}.physics.quantum.spin")
    alpha, beta, gamma, j, m, jp, mp = root.symbols("alpha beta gamma j m jp mp")
    rotation = module.Rotation(alpha, beta, gamma)
    assert rotation.matrix_element(j, m, jp, mp) == module.Rotation.D(
        jp, m, mp, alpha, beta, gamma
    ) * root.KroneckerDelta(j, jp)
    assert rotation.matrix_element(1, 0, 2, 0) == 0
