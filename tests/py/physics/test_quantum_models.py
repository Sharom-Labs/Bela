"""Closed-form quantum models (hydrogen, oscillators, ring) match SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _mod(m, name):
    return importlib.import_module(m.__name__ + ".physics." + name)


CASES = {
    "hydrogen_R_nl": lambda m: _mod(m, "hydrogen").R_nl(
        3, 1, m.Symbol("r"), m.Symbol("Z")
    ),
    "hydrogen_R_nl_symbolic": lambda m: _mod(m, "hydrogen").R_nl(
        m.Symbol("n"), m.Symbol("l"), m.Symbol("r")
    ),
    "hydrogen_Psi_nlm": lambda m: _mod(m, "hydrogen").Psi_nlm(
        3, 2, -1, m.Symbol("r"), m.Symbol("phi"), m.Symbol("theta"), 2
    ),
    "hydrogen_E_nl": lambda m: _mod(m, "hydrogen").E_nl(m.Symbol("n"), 3),
    "hydrogen_E_nl_dirac": lambda m: _mod(m, "hydrogen").E_nl_dirac(3, 1, False),
    "hydrogen_E_nl_dirac_c": lambda m: _mod(m, "hydrogen").E_nl_dirac(
        2, 1, Z=m.Symbol("Z"), c=1
    ),
    "sho_R_nl": lambda m: _mod(m, "sho").R_nl(1, 2, m.Symbol("nu"), m.Symbol("r")),
    "sho_E_nl": lambda m: _mod(m, "sho").E_nl(1, 2, m.Symbol("hw")),
    "qho_psi_n": lambda m: _mod(m, "qho_1d").psi_n(2, m.Symbol("x"), m.Symbol("m"), 3),
    "qho_E_n": lambda m: _mod(m, "qho_1d").E_n(2, m.Symbol("w")),
    "qho_coherent": lambda m: _mod(m, "qho_1d").coherent_state(3, m.Symbol("a")),
    "pring_wavefunction": lambda m: _mod(m, "pring").wavefunction(-2, m.Symbol("x")),
    "pring_energy": lambda m: _mod(m, "pring").energy(3, m.Symbol("m"), m.Symbol("r")),
}


@pytest.mark.parametrize("case", sorted(CASES))
def test_models_match_sympy(case):
    def run(m):
        e = CASES[case](m)
        return m.srepr(e), str(e)

    assert run(sympy_bela) == run(sympy)


def test_hbar_forms():
    def run(m):
        hbar = _mod(m, "quantum.constants").hbar
        e = hbar**2 / m.Symbol("m")
        return str(e), m.srepr(e), m.latex(e), hbar.is_positive, hbar.is_irrational

    assert run(sympy_bela) == run(sympy)


ERRORS = [
    lambda h, m: h.E_nl(0),
    lambda h, m: h.Psi_nlm(2, 2, 0, 1, 1, 1),
    lambda h, m: h.Psi_nlm(3, 1, 2, 1, 1, 1),
    lambda h, m: h.E_nl_dirac(2, 0, False),
    lambda h, m: h.E_nl_dirac(2, 3),
    lambda h, m: h.E_nl_dirac(m.Symbol("n"), 1),
]


@pytest.mark.parametrize("index", range(len(ERRORS)))
def test_hydrogen_errors(index):
    def run(m):
        try:
            ERRORS[index](_mod(m, "hydrogen"), m)
        except (ValueError, TypeError) as e:
            return type(e).__name__
        return None

    assert run(sympy_bela) == run(sympy)
