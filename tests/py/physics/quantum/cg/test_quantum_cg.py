"""Clebsch-Gordan coefficients and Wigner symbols (``physics.quantum.cg``)
and ``dot_rot_grad_Ynm`` match SymPy: values, simplifications and printed
forms."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _cg(m):
    return importlib.import_module(m.__name__ + ".physics.quantum.cg")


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
    "cg": lambda m, c, x: c.CG(m.S(3) / 2, m.S(3) / 2, m.S.Half, -m.S.Half, 1, 1),
    "cg_symbolic": lambda m, c, x: x * c.CG(x, 1, 2, x**2, 3, 4),
    "wigner3j": lambda m, c, x: c.Wigner3j(6, 0, 4, 0, 2, x),
    "wigner6j": lambda m, c, x: c.Wigner6j(1, 2, 3, 2, 1, x),
    "wigner9j": lambda m, c, x: c.Wigner9j(1, 1, 1, 1, 1, 1, 1, 1, x),
    "cg_doit": lambda m, c, x: c.CG(
        m.S(3) / 2, m.S(3) / 2, m.S.Half, -m.S.Half, 1, 1
    ).doit(),
    "w3j_doit": lambda m, c, x: c.Wigner3j(6, 0, 4, 0, 2, 0).doit(),
    "w6j_doit": lambda m, c, x: c.Wigner6j(1, 2, 3, 2, 1, 2).doit(),
    "w9j_doit": lambda m, c, x: c.Wigner9j(1, 1, 1, 1, 1, 1, 1, 1, 0).doit(),
    "simp_871_1": lambda m, c, x: c.cg_simp(
        2 * c.CG(1, 1, x, 0, 1, 1) + c.CG(1, 0, x, 0, 1, 0) + c.CG(1, -1, x, 0, 1, -1)
    ),
    "simp_871_2": lambda m, c, x: c.cg_simp(
        c.CG(1, 1, 1, -1, 0, 0) - c.CG(1, 0, 1, 0, 0, 0) + c.CG(1, -1, 1, 1, 0, 0)
    ),
    "simp_872_9": lambda m, c, x: c.cg_simp(
        c.CG(1, 0, 1, 0, 2, 0) ** 2 + c.CG(1, 0, 1, 0, 0, 0) ** 2 + x
    ),
    "simp_sum": lambda m, c, x: c.cg_simp(
        m.Sum(
            c.CG(x, m.Symbol("alpha"), 2, 0, x, m.Symbol("alpha")),
            (m.Symbol("alpha"), -x, x),
        )
    ),
    "dot_rot_grad": lambda m, c, x: (
        _wigner(m).dot_rot_grad_Ynm(3, 2, 3, 2, x, 1).doit().expand()
    ),
}


def _wigner(m):
    return importlib.import_module(m.__name__ + ".physics.wigner")


@pytest.mark.parametrize("case", sorted(CASES))
def test_cg_matches_sympy(case):
    def run(m):
        return _forms(m, CASES[case](m, _cg(m), m.Symbol("x")))

    assert run(sympy_bela) == run(sympy)


def test_symbolic_doit_raises():
    def run(m):
        try:
            _cg(m).CG(m.Symbol("j"), 0, 1, 0, 1, 0).doit()
        except ValueError as e:
            return str(e)

    assert run(sympy_bela) == run(sympy) == "Coefficients must be numerical"
