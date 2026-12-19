"""HEP gamma-matrix helpers match SymPy."""

import importlib

import sympy
import sympy_bela.sympy as sympy_bela


def test_component_reflected_equality_is_genuine_userdata():
    def run(lib):
        h = importlib.import_module(lib.__name__ + ".physics.hep.gamma_matrices")
        t = importlib.import_module(lib.__name__ + ".tensor.tensor")
        i = t.TensorIndex("i", h.LorentzIndex)
        expr = h.GammaMatrix(i)

        class Component:
            def __eq__(self, other):
                return True

        return str(h.extract_type_tens(expr, Component()))

    assert run(sympy_bela) == run(sympy)
