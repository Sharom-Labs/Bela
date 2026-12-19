"""1D quantum harmonic oscillator energies and wavefunctions match SymPy."""

import importlib

import pytest
from compat_imports import import_compat
from sympy_bela.sympy import S, Symbol
from sympy_bela.sympy.physics.qho_1d import E_n
from sympy_bela.sympy.physics.quantum.constants import hbar


def test_energy_hbar_metadata():
    n, omega = Symbol("n"), Symbol("omega")
    actual = E_n(n, omega)
    assert actual == hbar * omega * (n + S.Half)
    assert actual.has(hbar)


@pytest.mark.parametrize(
    "n,omega", [(True, 2), (1, True), (None, 2), ("bad", 2), (1, "bad")]
)
def test_numeric_types_and_errors(n, omega):
    reference = importlib.import_module("sympy.physics.qho_1d")
    try:
        expected = reference.E_n(n, omega)
    except TypeError as error:
        with pytest.raises(Exception) as raised:
            E_n(n, omega)
        assert type(raised.value).__name__ == type(error).__name__
        assert str(raised.value) == str(error)
    else:
        assert str(E_n(n, omega)) == str(expected)


@pytest.mark.parametrize("index", [0, 1, 2])
@pytest.mark.parametrize("kind", ["ordinary", "positive", "negative", "imaginary"])
def test_wavefunction_roots_match_source(index, kind):
    def evaluate(package):
        module = import_compat(package)
        qho = importlib.import_module(package + ".physics.qho_1d")
        x = module.Symbol("x")
        mass = (
            module.Symbol("m", positive=True)
            if kind == "positive"
            else module.Symbol("m")
        )
        omega = module.Symbol("omega")
        if kind == "negative":
            mass = -mass
        elif kind == "imaginary":
            mass = module.I
        result = qho.psi_n(index, x, mass, omega)
        return str(result), module.srepr(result)

    assert evaluate("sympy_bela") == evaluate("sympy")
