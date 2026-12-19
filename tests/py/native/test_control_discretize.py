"""Discretization float rationalization matches SymPy."""

import importlib

import sympy
import sympy_bela.sympy as sympy_bela


def test_gbt_float_rationalization_and_removed_defaults():
    def run(lib):
        m = importlib.import_module(lib.__name__ + ".physics.control.lti")
        s = lib.Symbol("s")
        tf = m.TransferFunction(1, s + 1, s)
        return [str(m.gbt(tf, lib.Symbol("T"), 0.3)), str(m.bilinear(tf, 1))]

    assert run(sympy_bela) == run(sympy)
